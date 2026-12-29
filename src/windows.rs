use super::*;
use regex::Captures;
use std::collections::HashMap;
const HEADER: &str = r"
/* The scheduler sets safe_ticks only inside a guarded dispatch session.
 * Keep the last tick, EI and every exceptional bus path in the runtime. */
static inline __attribute__((always_inline)) int take_ticks(GBContext *c,unsigned n) {
    if(c->safe_ticks<=n || c->ime_pending) return 0;
    c->safe_ticks-=n;
    return 1;
}
static inline __attribute__((always_inline)) void step_ticks(GBContext *c,unsigned n) {
    if(!take_ticks(c,n)) gb_tick(c,n);
}
static inline __attribute__((always_inline)) void step_jump(GBContext *c,unsigned pc,unsigned n) {
    if(take_ticks(c,n)) c->pc=pc;
    else gbrt_timed_jump(c,pc,n);
}
";
pub fn location(addr: &str) -> Option<(&'static str, String)> {
    let cap = re!(r"^GB_(WRAM0|WRAMX|HRAM)_BASE \+ (0x[0-9a-f]+)$").captures(addr)?;
    let off = hex(&cap[2]).ok()?;
    match &cap[1] {
        "WRAM0" if off < 4096 => Some(("", format!("ctx->wram[{off}]"))),
        "WRAMX" if off < 4096 => Some((
            "ctx->wram_bank==1 && ",
            format!("ctx->wram[{}]", off + 4096),
        )),
        "HRAM" if off < 127 => Some(("", format!("ctx->hram[{off}]"))),
        _ => None,
    }
}
fn bus(m: &Captures) -> String {
    let addr = m.get(3).or_else(|| m.get(4)).unwrap().as_str();
    let (guard, loc) = if matches!(addr, "ctx->hl" | "ctx->bc" | "ctx->de") {
        (
            format!("(unsigned){addr}-0xc000u<8192u && ctx->wram_bank==1 && "),
            format!("ctx->wram[{addr}-0xc000]"),
        )
    } else if let Some((guard, loc)) = location(addr) {
        (guard.to_string(), loc)
    } else {
        return m[0].to_string();
    };
    let op = if m.get(3).is_some() {
        format!("{} = {loc}", &m[2][..6])
    } else {
        format!("{loc} = {}", &m[5])
    };
    let ticks = m[1].parse::<u32>().unwrap() + 1;
    format!(
        "if ({guard}take_ticks(ctx,{ticks})) {{\n        {op};\n    }} else {{\n        {}\n    }}",
        &m[0]
    )
}
type Map<'a> = HashMap<&'a str, &'a str>;
fn mapping<'a>(re: &Regex, src: &'a str) -> Map<'a> {
    re.captures_iter(src)
        .map(|m| (m.get(1).unwrap().as_str(), m.get(2).unwrap().as_str()))
        .collect()
}
fn body(m: &Captures, aliases: &Map, fixed: bool, counts: &mut [usize; 3]) -> String {
    let text = &m[0];
    let labels = mapping(re!(r"case (0x[\da-f]+): goto (loc_\w+);"), text);
    let branch =
        re!(r"if \(gb_resolve_rom_bank\(ctx, (0x[\da-f]+)\) == (\d+)\) (func_\w+)\(ctx\);");
    let changed = branch.replace_all(text, |b: &Captures| {
        let (_, [pc, bank, func]) = b.extract();
        let mut test = format!("gb_resolve_rom_bank(ctx, {pc}) == {bank}");
        if fixed && hex(pc).is_ok_and(|x| x < 0x4000) && bank == "0" {
            test.insert_str(0, "ctx->safe_ticks || ");
            counts[0] += 1;
        }
        let end = b.get(0).unwrap().start();
        if let Some(label) = labels.get(pc)
            && aliases.get(func) == Some(&&m[1])
            && text[text.ceil_char_boundary(end.saturating_sub(135))..end]
                .contains(&format!("step_jump(ctx, {pc},"))
        {
            counts[1] += 1;
            return format!(
                "if (ctx->pc=={pc} && ctx->safe_ticks && ({test})) goto {label};\n    {}",
                &b[0]
            );
        }
        format!("if ({test}) {func}(ctx);")
    });
    let cont = re!(
        r"(gbrt_timed_call\(ctx, 0x[0-9a-f]+, (0x[0-9a-f]+)\);\n    if \(gb_stop_or_step\(ctx\)\) return;\n    if [^\n]+ func_\w+\(ctx\);\n)    return;\n    if \(ctx->single_step_mode\) return;\n(loc_\w+):"
    );
    cont.replace_all(&changed,|c:&Captures|{
        let (_, [prefix,pc,label])=c.extract();
        if fixed && labels.get(pc)==Some(&label) && hex(pc).is_ok_and(|x|x<0x4000){
            counts[2]+=1;
            format!("{prefix}    if (ctx->pc=={pc} && ctx->safe_ticks && !ctx->halted && !gb_stop_or_step(ctx)) goto {label};\n    return;\n{label}:")
        }else{c[0].to_string()}
    }).into_owned()
}
pub fn run(root: &Path, fixed: bool) -> Result<()> {
    ensure!(
        fs::read_to_string(root.join("runtime/include/gbrt.h"))?.contains("uint32_t safe_ticks;"),
        "missing safe_ticks scheduler integration"
    );
    let mut counts = [0; 3];
    rewrite(root, |src| {
        ensure!(
            !src.contains("take_ticks(") && src.contains(INCLUDE),
            "expected fresh generated C"
        );
        let code = src
            .replace("if (!gb_fuse_reserve(ctx,", "if (!take_ticks(ctx,")
            .replace("gbrt_timed_jump(ctx,", "step_jump(ctx,");
        let mem = re!(
            r"gb_tick\(ctx, (7|11|15)\);\n    (ctx->[abcdehl] = gb_read8\(ctx, ([^,;]+)\);|gb_write8\(ctx, ([^,;]+), (ctx->[abcdehl]|0x[0-9a-f]+)\);)\n    gb_tick\(ctx, 1\);"
        );
        let code = mem.replace_all(&code, bus);
        let code = re!(r"gb_tick\(ctx, (4|8|12|16)\);").replace_all(&code, "step_ticks(ctx, $1);");
        let code=code.replacen(INCLUDE,&format!("{INCLUDE}\n{HEADER}"),1).replace("if (gbrt_generated_safepoint(ctx)) return;\n        if (ctx->single_step_mode) return;","if (gb_stop_or_step(ctx)) return;");
        let aliases = mapping(
            re!(r#"void (func_\w+)\(GBContext\*\) __attribute__\(\(alias\("(body_\w+)"\)\)\);"#),
            &code,
        );
        Ok(
            re!(r"(?ms)^static void (body_\w+)\(GBContext\* ctx\) \{.*?^\}")
                .replace_all(&code, |m: &Captures| body(m, &aliases, fixed, &mut counts))
                .into_owned(),
        )
    })?;
    println!("ROM bank shortcuts, local branches, call continuations {counts:?}");
    Ok(())
}
