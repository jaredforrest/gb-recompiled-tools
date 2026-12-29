use super::*;
use std::{
    collections::{BTreeSet, HashMap},
    process::Command,
};
const PRELUDE: &str = r#"
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
typedef struct { unsigned target, reason, count, bank, addr; } GBContext;
enum { GB_DISPATCH_FALLBACK_BANK_NOT_COMPILED=1,
       GB_DISPATCH_FALLBACK_ADDRESS_NOT_COMPILED=2 };
static void gbrt_execute_dispatch_fallback(GBContext *c, uint16_t bank, uint16_t addr,
                                           unsigned reason, unsigned count) {
    *c=(GBContext){0,reason,count,bank,addr};
}
"#;
const RUNNER: &str = r#"
typedef void (*Dispatch)(GBContext *,uint16_t,uint16_t);
static unsigned long total;
static void check(Dispatch a, Dispatch b, unsigned page) {
    for (unsigned i=0;i<257;i++) {
        unsigned pc=(page<<8)+i;
        for (unsigned j=0;j<514;j++) {
            unsigned bank=j==512?32768:j==513?65535:j;
            GBContext x={0}, y={0};
            a(&x,pc,bank);
            b(&y,pc,bank);
            if (!(x.target || x.reason) || x.target!=y.target || x.reason!=y.reason ||
                x.count!=y.count || x.bank!=y.bank || x.addr!=y.addr) {
                fprintf(stderr,"dispatch mismatch page %x bank %u PC %x\n",page,bank,pc);
                exit(1);
            }
            total++;
        }
    }
}
"#;
type Names = HashMap<String, (PathBuf, String)>;
fn wrappers(original: &Path) -> Result<Names> {
    let mut names = HashMap::new();
    let wrapper = re!(r"void (\w+)\(GBContext\* ctx\) \{\s*(body_\w+)\(ctx\);\s*\}");
    for path in files(original, "cart_funcs_")? {
        for cap in wrapper.captures_iter(&fs::read_to_string(&path)?) {
            names.insert(cap[1].to_string(), (path.clone(), cap[2].to_string()));
        }
    }
    Ok(names)
}
fn program(old: &str, new: &str, names: &Names) -> Result<String> {
    let mut funcs = BTreeSet::new();
    for m in re!(r"\b(\w+)\(ctx\); break;").captures_iter(old) {
        funcs.insert(m[1].to_string());
    }
    for m in re!(r"(?m)^    (\w+),?$").captures_iter(new) {
        if names.contains_key(&m[1]) {
            funcs.insert(m[1].to_string());
        }
    }
    let mut ids = HashMap::new();
    let mut code = PRELUDE.to_string();
    for func in funcs {
        let key = names
            .get(&func)
            .cloned()
            .unwrap_or_else(|| (PathBuf::new(), func.clone()));
        let next = ids.len() + 1;
        let id = ids.entry(key).or_insert(next);
        code += &format!("static void {func}(GBContext *c) {{c->target={id};}}\n");
    }
    code += &old.replace("cart_dispatch_", "old_");
    code += "\n";
    code += new;
    code += RUNNER;
    code += "int main(void) {\n";
    let mut count = 0;
    for m in re!(r"void cart_dispatch_([0-9a-f]{2})\(").captures_iter(old) {
        let p = &m[1];
        ensure!(
            hex(p)? >= 128 || new.contains("compact_targets"),
            "missing compact dispatcher"
        );
        code += &format!("check(old_{p},cart_dispatch_{p},0x{p});\n");
        count += 1;
    }
    ensure!(count > 0, "no dispatch pages");
    code += "printf(\"%lu\",total); }";
    Ok(code.replace(INCLUDE, ""))
}
pub fn run(original: &Path, packed: &Path, cc: &Path) -> Result<()> {
    let names = wrappers(original)?;
    let paths = files(original, "cart_dispatch_chunk_")?;
    let chunks = files(packed, "cart_dispatch_chunk_")?;
    ensure!(
        !paths.is_empty() && paths.len() == chunks.len(),
        "missing dispatch chunks"
    );
    let tmp = tempfile::tempdir()?;
    let src = tmp.path().join("check.c");
    let exe = tmp.path().join("check");
    let mut total = 0u64;
    for (old, new) in paths.iter().zip(chunks) {
        ensure!(old.file_name() == new.file_name(), "dispatch chunks differ");
        fs::write(
            &src,
            program(&fs::read_to_string(old)?, &fs::read_to_string(new)?, &names)?,
        )?;
        ensure!(
            Command::new(cc)
                .args(["-std=c11", "-O1"])
                .arg(&src)
                .arg("-o")
                .arg(&exe)
                .status()?
                .success(),
            "could not compile dispatcher"
        );
        let output = Command::new(&exe)
            .stderr(std::process::Stdio::inherit())
            .output()?;
        ensure!(output.status.success(), "dispatcher mismatch");
        total += std::str::from_utf8(&output.stdout)?.parse::<u64>()?;
    }
    println!("PASS {total} dispatch comparisons");
    Ok(())
}
