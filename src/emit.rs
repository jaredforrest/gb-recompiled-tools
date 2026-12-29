use super::*;
use crate::lower::Step;
const HEADER: &str = r"
typedef struct {
    uint8_t a, f_z, f_n, f_h, f_c;
    union { struct { uint8_t c,b; }; uint16_t bc; };
    union { struct { uint8_t e,d; }; uint16_t de; };
    union { struct { uint8_t l,h; }; uint16_t hl; };
} FuseRegs;
extern int gb_fuse_reserve(GBContext *, unsigned);
";
pub fn header(root: &Path) -> Result<String> {
    let source = fs::read_to_string(root.join("runtime/src/gbrt.c"))?;
    let mut output = HEADER.to_string();
    for op in lower::ALU.split('|') {
        let pattern = Regex::new(&format!(
            r"(?m)^(?:void|uint8_t) gb_{op}\([^{{}}]+\) \{{[^{{}}]*\}}"
        ))?;
        let definition = pattern
            .find(&source)
            .ok_or_else(|| anyhow::anyhow!("unsupported ALU definition {op}"))?;
        output += "static inline ";
        output += &definition
            .as_str()
            .replace("GBContext", "FuseRegs")
            .replace("gb_", "fr_");
        output += "\n";
    }
    Ok(output)
}
fn fields(body: &str, writes: bool) -> Vec<&'static str> {
    let pattern = if writes {
        re!(r"r\.(\w+)\s*(?:=[^=]|\+\+|--)")
    } else {
        re!(r"r\.(\w+)")
    };
    let mut regs = pattern
        .captures_iter(body)
        .map(|m| m.extract::<1>().1[0])
        .collect::<Vec<_>>();
    if body.contains("fr_") {
        regs.extend(["f_z", "f_n", "f_h", "f_c"])
    }
    if re!(r"fr_(add8|adc8|sub8|sbc8|or8|xor8|and8)").is_match(body)
        || (!writes && body.contains("fr_cp8"))
    {
        regs.push("a");
    }
    if body.contains("fr_add16") {
        regs.push("hl");
    }
    ["a", "bc", "de", "hl", "f_z", "f_n", "f_h", "f_c"]
        .into_iter()
        .filter(|x| {
            regs.contains(x) || (x.len() == 2 && regs.iter().any(|r| r.len() == 1 && x.contains(r)))
        })
        .collect()
}
pub fn block(chain: &[Step], probe: Option<usize>) -> String {
    let cost = chain.iter().map(|s| s.ticks).sum::<u32>();
    let last = chain.last().unwrap();
    let mut body = chain
        .iter()
        .map(|s| s.code.as_str())
        .collect::<Vec<_>>()
        .join("\n        ");
    let load = fields(&body, false)
        .iter()
        .map(|x| format!(".{x}=ctx->{x}"))
        .collect::<Vec<_>>()
        .join(", ");
    // The final store must wait for a successful reservation.
    let store = if last.store {
        body.split_off(body.rfind("ctx->").unwrap())
    } else {
        String::new()
    };
    body = body.replace("break; ", "break;\n        ");
    let save = fields(&body, true)
        .iter()
        .map(|x| format!("ctx->{x}=r.{x};"))
        .collect::<Vec<_>>()
        .join(" ");
    let start =
        "\n    do {\n        if (ctx->wram_bank!=1 || ctx->single_step_mode) break;\n        ";
    let finish = "\n    } while (0);\n    ";
    let local = format!("FuseRegs r={{ {load} }};\n        {body}\n        ");
    if let Some(index) = probe {
        return format!("{start}{local}gb_fuse_hits[{index}]++;{finish}");
    }
    let reserve = format!("if (!gb_fuse_reserve(ctx,{cost})) break;");
    let (early, late) = if body.contains("break;") {
        ("", reserve.as_str())
    } else {
        (reserve.as_str(), "")
    };
    format!(
        "{start}{early}\n        {local}{late}\n        {store}\n        {save}\n        ctx->pc={};\n        goto {};{finish}",
        last.exit, last.label
    )
}

pub fn instrument(data: &mut [(PathBuf, String)], count: usize, header: Option<&str>) {
    let mut offset = 0;
    for (_, s) in data.iter_mut() {
        if let Some(header) = header {
            for chain in lower::runs(s).iter().rev() {
                s.insert_str(chain[0].pos, &block(chain, Some(offset + chain[0].index)));
            }
            offset += sites().find_iter(s).count();
            *s = s.replacen(INCLUDE, &format!("{INCLUDE}\n{header}"), 1);
        } else {
            *s = sites()
                .replace_all(s.as_str(), |m: &regex::Captures| {
                    let hit = format!("{} gb_fuse_hits[{offset}]++; ", &m[0]);
                    offset += 1;
                    hit
                })
                .into_owned()
        }
        s.insert_str(0, &format!("extern unsigned gb_fuse_hits[{count}];\n"));
    }
    data[0].1 += &format!(
        r#"
#include <stdio.h>
#include <stdlib.h>
unsigned gb_fuse_hits[{count}];
__attribute__((destructor)) static void gb_fuse_report(void) {{
    FILE *out=fopen("counts.bin","wb");
    if (!out || fwrite(gb_fuse_hits,4,{count},out)!={count} || fclose(out)) abort();
}}
"#
    );
}
