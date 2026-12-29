use super::*;
use std::collections::BTreeMap;
pub const SHAPES: &[(&str, &[&str], &[u32])] = &[
    (
        "copy8",
        &["LD A,(HL+)", "LD (DE),A", "INC DE", "DEC C", "JR NZ,-6"],
        &[0, 1, 2, 3, 4],
    ),
    (
        "copy16",
        &[
            "LD A,(HL+)",
            "LD (DE),A",
            "INC DE",
            "DEC BC",
            "LD A,C",
            "OR B",
            "JR NZ,-8",
        ],
        &[0, 1, 2, 3, 4, 5, 6],
    ),
    (
        "stride",
        &["CP L", "RET Z", "LD (HL),B", "ADD HL,DE", "JR -6"],
        &[0, 1, 2, 3, 4],
    ),
    (
        "poll",
        &["LDH A,($FF00+$44)", "CP L", "JR NZ,-5"],
        &[0, 2, 3],
    ),
];
struct Site<'a> {
    start: usize,
    end: usize,
    bank: &'a str,
    pc: u32,
    op: &'a str,
}
fn tail(src: &str, pos: usize, len: usize) -> &str {
    &src[pos..src.floor_char_boundary((pos + len).min(src.len()))]
}

fn shape(src: &str, sites: &[Site]) -> Option<&'static str> {
    let first = &sites[0];
    for &(name, ops, offsets) in SHAPES {
        let Some(span) = sites.get(..ops.len()) else {
            continue;
        };
        let last = span.last()?;
        let matches =
            span.iter().zip(ops).zip(offsets).all(|((s, op), off)| {
                s.bank == first.bank && s.op == *op && s.pc == first.pc + off
            });
        if !matches || first.pc / 0x4000 != (last.pc + 1) / 0x4000 {
            continue;
        }
        let block = &src[first.end..last.end];
        if block.contains("static void ") || block.contains("extern ") {
            continue;
        }
        let mut branch = tail(src, last.end, 150).trim_start();
        if name != "stride" {
            branch = branch.strip_prefix("if (!ctx->f_z) {")?.trim_start();
        }
        let jump = re!(r"^gbrt_timed_jump\(ctx, (0x[0-9a-f]+), 12\);").captures(branch)?;
        if hex(&jump[1]).ok()? != first.pc {
            return None;
        }
        if name == "poll"
            && src[src.ceil_char_boundary(first.start.saturating_sub(100))..first.start]
                .contains("s3_poll_ly(")
        {
            return None;
        }
        return Some(name);
    }
    None
}

fn backedge<'a>(src: &str, sites: &'a [Site], block: &str) -> Option<&'a Site<'a>> {
    let first = &sites[0];
    let target = re!(r"goto (\w+);").captures(block)?;
    let length = re!(r"ctx->pc=(0x[0-9a-f]+);").captures(block)?;
    let pc = hex(&length[1]).ok()?;
    let last = sites
        .iter()
        .skip(1)
        .take(10)
        .find(|s| s.bank == first.bank && s.pc == pc)?;
    let before = &src[first.end..last.start];
    if !before.trim_end().ends_with(&format!("{}:", &target[1])) || before.contains("extern ") {
        return None;
    }
    if re!(r"ctx->(?:wram|hram)\[[^\]]+\]\s*=").is_match(block) {
        return None;
    }
    Some(last)
}

// Only repeat store-free groups with every active field unchanged.
fn repeat(src: &str, sites: &[Site]) -> Option<(usize, String)> {
    let first = &sites[0];
    let block = &src[first.end..sites.get(1)?.start];
    let regs = block.find("FuseRegs r=")?;
    let reserve = re!(r"if \(!gb_fuse_reserve\(ctx,(\d+)\)\) break;").captures(block)?;
    if reserve.get(0)?.start() < regs {
        return None;
    }
    let last = backedge(src, sites, block)?;
    let cond =
        re!(r"^\s*if \((!?)ctx->(f_[zc])\) \{\s*gbrt_timed_jump\(ctx, (0x[0-9a-f]+), (12|16)\);")
            .captures(tail(src, last.end, 140))?;
    let (_, [neg, flag, target, cycles]) = cond.extract();
    let width = if cycles == "12" { 1 } else { 2 };
    if hex(target).ok()? != first.pc || first.pc / 0x4000 != (last.pc + width) / 0x4000 {
        return None;
    }
    let same = unchanged(block, flag)?;
    let cost = trip_cost(&reserve[1], cycles)?;
    let text = format!(
        "\n        if ({neg}r.{flag} && {same}) {{ extern void gb_loop_repeat(GBContext*,unsigned); gb_loop_repeat(ctx,{cost}); }}"
    );
    Some((first.end + reserve.get(0)?.end(), text))
}
pub fn transform(src: &str, counts: &mut BTreeMap<&'static str, usize>) -> Result<String> {
    ensure!(!src.contains("gb_loop_"), "expected fresh fused sources");
    let mut entries = vec![];
    for m in sites().captures_iter(src) {
        let (_, [op, address]) = m.extract();
        let (bank, pc) = address.rsplit_once(':').unwrap_or(("", address));
        let span = m.get(0).unwrap();
        entries.push(Site {
            op,
            bank,
            pc: hex(pc)?,
            start: span.start(),
            end: span.end(),
        });
    }
    let mut edits = vec![];
    for (i, s) in entries.iter().enumerate() {
        if s.pc >= 0x8000 {
            continue;
        }
        if let Some(name) = shape(src, &entries[i..]) {
            *counts.entry(name).or_default() += 1;
            edits.push((
                s.end,
                format!(
                    " {{ extern void gb_loop_{name}(GBContext*); gb_loop_{name}(ctx); }}\n    "
                ),
            ));
        }
        if let Some(edit) = repeat(src, &entries[i..]) {
            *counts.entry("fixed").or_default() += 1;
            edits.push(edit);
        }
    }
    let mut text = src.to_string();
    for (pos, patch) in edits.into_iter().rev() {
        text.insert_str(pos, &patch)
    }
    Ok(text)
}
pub fn run(root: &Path) -> Result<()> {
    let mut counts = BTreeMap::new();
    rewrite(root, |src| transform(src, &mut counts))?;
    println!("Bounded loops {counts:?}");
    Ok(())
}

fn unchanged(block: &str, flag: &str) -> Option<String> {
    let fields: Vec<_> = re!(r"\.(\w+)=ctx->\w+")
        .captures_iter(block)
        .map(|m| m.extract::<1>().1[0])
        .collect();
    if !fields.contains(&flag) {
        return None;
    }
    let same = fields
        .iter()
        .map(|x| format!("r.{x}==ctx->{x}"))
        .collect::<Vec<_>>()
        .join(" && ");
    Some(same)
}

fn trip_cost(body: &str, jump: &str) -> Option<u32> {
    body.parse::<u32>().ok()?.checked_add(jump.parse().ok()?)
}
