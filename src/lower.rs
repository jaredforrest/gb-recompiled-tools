use super::*;
use regex::Captures;
const REG: &str = r"(?:a|b|c|d|e|h|l|bc|de|hl)";
pub const ALU: &str = "add8|adc8|sub8|sbc8|and8|or8|xor8|cp8|inc8|dec8|add16";

struct Patterns {
    store: Regex,
    read: Regex,
    scalar: Regex,
}
static PATTERNS: std::sync::LazyLock<Patterns> = std::sync::LazyLock::new(|| {
    let val = format!(r"(?:ctx->{REG}|0x[\da-f]+|GB_\w+(?: \+ 0x[\da-f]+)?)");
    let value = format!("(?:{val}|LOAD)");
    Patterns {
        store:Regex::new(&format!(r"^gb_write8\(ctx, ({val}), ({val})\);$")).unwrap(),
        read:Regex::new(&format!(r"gb_read8\(ctx, ({val})\)")).unwrap(),
        scalar:Regex::new(&format!(r"^(?:ctx->{REG} = (?:{value}|gb_(?:inc8|dec8)\(ctx, {value}\))|gb_(?:{ALU})\(ctx, {value}\));$")).unwrap()
    }
});

pub struct Step {
    pub index: usize,
    pub pos: usize,
    pub entry: String,
    pub exit: String,
    pub label: String,
    pub ticks: u32,
    pub code: String,
    pub store: bool,
}
fn address(addr: &str) -> Option<(String, String)> {
    if matches!(addr, "ctx->bc" | "ctx->de" | "ctx->hl") {
        let a = addr.replace("ctx->", "r.");
        return Some((
            format!("if ((unsigned){a}-0xc000u>=8192u) break;"),
            format!("ctx->wram[{a}-0xc000]"),
        ));
    }
    Some((String::new(), windows::location(addr)?.1))
}
fn operation(body: &str, ticks: &[u32]) -> Option<(u32, String, bool)> {
    let inc = re!(r"^gbrt_timed_(inc|dec)16\(ctx, &ctx->(bc|de|hl)\);$");
    if let Some(m) = inc.captures(body)
        && ticks.is_empty()
    {
        let reg = &m[2];
        let op = if &m[1] == "inc" { "++" } else { "--" };
        return Some((
            8,
            format!("if ((r.{reg}>>8)==0xfe) break; r.{reg}{op};"),
            false,
        ));
    }
    let mut code = body.to_string();
    let (mut guard, mut memory) = (String::new(), String::new());
    let store = PATTERNS.store.captures(body);
    let read = PATTERNS.read.captures(body);
    if let Some(m) = store.as_ref().or(read.as_ref()) {
        if !matches!(ticks, [7 | 11 | 15, 1]) {
            return None;
        }
        (guard, memory) = address(&m[1])?;
        if store.is_some() {
            let val = m[2].replace("ctx->", "r.");
            return Some((
                ticks.iter().sum(),
                format!("{guard} {memory} = {val};"),
                true,
            ));
        }
        code = code.replace(&m[0], "LOAD");
    } else if !matches!(ticks, [4 | 8 | 12]) {
        return None;
    }
    if !PATTERNS.scalar.is_match(&code) {
        return None;
    }
    code = code
        .replace("ctx->", "r.")
        .replace("gb_", "fr_")
        .replace("(ctx,", "(&r,");
    if read.is_some() {
        code = code.replace("LOAD", &memory)
    }
    Some((ticks.iter().sum(), format!("{guard} {code}"), false))
}
fn split_label<'a>(raw: &'a str, next: &'a str) -> Option<(&'a str, &'a str)> {
    if let Some(m) = re!(r"(?m)^(\w+):\n\z").captures(raw) {
        return Some((&raw[..m.get(0)?.start()], m.get(1)?.as_str()));
    }
    Some((raw, re!(r"\n(\w+):\n").captures(next)?.get(1)?.as_str()))
}
fn step(src: &str, index: usize, site: &Captures, next: &Captures) -> Option<Step> {
    let pos = site.get(0)?.end();
    let raw = src[pos..next.get(0)?.start()].trim_end_matches(' ');
    let (raw, label) = split_label(raw, &next[0])?;
    let body = raw.strip_suffix(END)?.trim();
    let pc = re!(r"ctx->pc = (0x[\da-f]+);");
    let mut pcs = pc.captures_iter(body);
    let exit = pcs.next()?[1].to_string();
    let (bank, target) = next[2].rsplit_once(':').unwrap_or(("", &next[2]));
    if pcs.next().is_some()
        || site[2].rsplit_once(':').map_or("", |v| v.0) != bank
        || hex(&exit).ok()? != hex(target).ok()?
    {
        return None;
    }
    let body = pc.replace(body, "");
    let tick = re!(r"gb_tick\(ctx, (\d+)\);");
    let ticks = tick
        .captures_iter(&body)
        .map(|c| c[1].parse().ok())
        .collect::<Option<Vec<_>>>()?;
    let (ticks, code, store) = operation(tick.replace_all(&body, "").trim(), &ticks)?;
    Some(Step {
        index,
        pos,
        entry: site[2].into(),
        exit,
        label: label.into(),
        ticks,
        code,
        store,
    })
}
pub fn runs(src: &str) -> Vec<Vec<Step>> {
    let matches: Vec<_> = sites().captures_iter(src).collect();
    let mut chain = vec![];
    let mut runs = vec![];
    for (index, site) in matches.iter().enumerate() {
        if let Some(item) = matches
            .get(index + 1)
            .and_then(|next| step(src, index, site, next))
        {
            let store = item.store;
            chain.push(item);
            if !store && chain.len() < 10 {
                continue;
            }
        }
        if chain.len() >= 2 {
            runs.push(std::mem::take(&mut chain))
        }
        chain.clear();
    }
    runs
}
