//! Profile counts guide allocation only. Every operation and loop proof is
//! derived from the cartridge, never from register values in a trace.
use super::*;
pub mod discover;
pub mod functions;
mod leaf;
mod registers;
mod trace;
use functions::{Layout, Mode};
use std::collections::BTreeSet;
type Graph = BTreeMap<Site, Instruction>;

pub fn select(rom: &[u8], counts: &str, limit: usize) -> Result<Graph, String> {
    if rom.len() < 32768 || !rom.len().is_multiple_of(16384) {
        return Err("incomplete ROM".into());
    }
    let mut sorted = Vec::new();
    let mut seen = BTreeSet::new();
    for row in counts.lines() {
        let (weight, addr) = row.split_once(' ').ok_or("missing count")?;
        let (b, p) = addr.split_once(':').ok_or("missing bank")?;
        let site = Site {
            bank: u16::from_str_radix(b, 16).map_err(|_| "bad bank")?,
            pc: u16::from_str_radix(p, 16).map_err(|_| "bad address")?,
        };
        if site.pc >= 0x8000 || usize::from(site.bank) >= rom.len() / 16384 || !seen.insert(site) {
            return Err(format!("invalid or duplicate site {addr}"));
        }
        sorted.push((
            std::cmp::Reverse(weight.parse::<u64>().map_err(|_| "bad frequency")?),
            site,
        ));
    }
    sorted.sort_unstable();
    let mut result = Graph::new();
    for (_, site) in sorted.into_iter().take(limit) {
        if let Some(i) = site.decode(rom) {
            result.insert(site, i);
        }
    }
    if result.is_empty() {
        return Err("empty profile".into());
    }
    Ok(result)
}

fn window(rom: &[u8], site: Site) -> &[u8] {
    let base = usize::from(site.bank) * 16384;
    &rom[base + usize::from(site.pc % 16384)..base + 16384]
}
fn accelerator(bytes: &[u8], pc: u16) -> String {
    if let Some(h) = patterns::hook(bytes, pc) {
        return h;
    }
    match bytes {
        [0x00, 0x00, 0x00, 0x1b, 0x7a, 0xb3, 0x20, 0xf8, ..] => "batch_counter(ctx,0);",
        [0x7a, 0x22, 0x0b, 0x78, 0xb1, 0x20, 0xf9, ..] => "batch_counter(ctx,1);",
        [0xf0, 0x44, 0xbd, 0x20, 0xfb, ..] => "gb_loop_poll(ctx);",
        [0xf0, 0x44, 0xfe, n, 0x20, 0xfa, ..] if *n >= 144 => {
            return format!("gb_poll_constant(ctx,{n});")
        }
        [0xbd, 0xc8, 0x70, 0x19, 0x18, 0xfa, ..] => "gb_loop_stride(ctx);",
        [0x2a, 0x12, 0x13, 0x0d, 0x20, 0xfa, ..] => "gb_loop_copy8(ctx);",
        [0x2a, 0x12, 0x13, 0x0b, 0x79, 0xb0, 0x20, 0xf8, ..] => "gb_loop_copy16(ctx);",
        [0x1a, 0x13, 0x22, 0x0d, 0x20, 0xfa, ..] => "global_transfer(ctx,0,0);",
        [0xaf, 0x22, 0x0b, 0x78, 0xb1, 0x20, 0xf9, ..] => "global_transfer(ctx,1,0);",
        [0x2a, 0xfe, 0xff, 0x28, _, 0xb8, 0x2a, 0x20, 0xf7, ..] => "s3_scan_pairs(ctx);",
        [0x21, lo, hi, 0xaf, 0xb6, 0x23, 0xb6, 0x23, 0x23, 0xb6, 0x20, 0xf4, ..] => {
            let addr = u16::from_le_bytes([*lo, *hi]);
            if (0xc000..=0xdffc).contains(&addr) {
                return format!(
                    "if poll_bytes(ctx,{}){{(*ctx).pc={};pc={};hit=1;continue;}}",
                    addr - 0xc000,
                    pc + 12,
                    pc + 12
                );
            }
            ""
        }
        _ => "",
    }
    .into()
}
fn profile_lower(i: Instruction) -> Option<String> {
    let next = i.next();
    let code = match i.op {
        0x76 => format!("gbrt_execute_halt(ctx,{next},4);return 1;"),
        0xf3 => format!("(*ctx).ime=0;(*ctx).ime_pending=0;(*ctx).pc={next};advance(ctx,4);"),
        0xfb => format!("(*ctx).ime_pending=1;(*ctx).pc={next};gb_tick(ctx,4);"),
        _ => return lower(i),
    };
    Some(code)
}
fn control(i: Instruction) -> bool {
    i.target().is_some()
        || matches!(
            i.op,
            0x76 | 0xf3 | 0xfb | 0xc0 | 0xc8 | 0xc9 | 0xd0 | 0xd8 | 0xd9 | 0xe9
        )
}
mod scalar;
use scalar::{plain, scalar};
mod fusion;
mod run;
mod run_tail;
use run::emit_run;
mod native;
use native::compile;
// Register counters and buffer scans are poor candidates for an 8 KiB
// comparison. Restrict the detector to bounded call-and-poll back edges.
// This selects probes only. The runtime still proves the fixed point.
fn polls_memory(rom: &[u8], i: Instruction) -> bool {
    let Some(target) = i.target() else {
        return false;
    };
    if target >= i.site.pc || target >> 14 != i.site.pc >> 14 || i.site.pc - target > 128 {
        return false;
    }
    let mut s = Site {
        bank: i.site.bank,
        pc: target,
    };
    let (mut calls, mut reads) = (false, false);
    let mut last = 0;
    while s.pc < i.site.pc {
        let Some(ins) = s.decode(rom) else {
            return false;
        };
        last = ins.op;
        calls |= matches!(ins.op, 0xcd | 0xc4 | 0xcc | 0xd4 | 0xdc);
        reads |= matches!(ins.op, 0xf0 | 0xf2 | 0xfa);
        s.pc = ins.next();
    }
    // A comparison against an immediate is typically a bounded counter.
    s.pc == i.site.pc && calls && reads && last != 0xfe
}
/// The runtime checks the active MBC3 mapping before page dispatch.
/// A block may have several entry points. Unknown entries go through the
/// interpreter, including an interrupt return into the middle of a run.
pub fn generate(rom: &[u8], graph: &Graph) -> (String, usize) {
    emit_pages(rom, graph, &BTreeMap::new(), None, None, &mut String::new()).expect("no profile")
}

pub enum Policy {
    All,
    Train,
    Measured(BTreeSet<u32>),
}
impl Policy {
    pub fn measured(report: &str) -> Result<Self, String> {
        let mut keep = BTreeSet::new();
        for row in report.lines() {
            let values = row
                .split_whitespace()
                .map(str::parse::<u64>)
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| "invalid path counts")?;
            let [site, attempts, completed, ticks] = values[..] else {
                return Err("expected four columns".into());
            };
            if completed > attempts || site > u32::MAX.into() {
                return Err("invalid path data".into());
            }
            if completed >= 1000 && ticks / attempts >= 80 {
                keep.insert(site as u32);
            }
        }
        eprintln!("{} paths passed the training gate", keep.len());
        Ok(Self::Measured(keep))
    }
}
pub fn native(
    rom: &[u8],
    graph: &Graph,
    counts: &str,
    policy: &Policy,
) -> Result<(String, usize, String), String> {
    compile(rom, graph, counts, policy, None)
}
// Without a frequency profile, keep the original entry at the start of
// the adjacent page. Equal counts only guide layout. Branch targets,
// native exits and hooks remain independent entries regardless of weight.
// Unexpected arrivals inside a fused run still use normal fallback.
fn keep_boundary(from: Site, to: Site, weights: Option<&BTreeMap<Site, u64>>) -> bool {
    if from.pc >> 9 == to.pc >> 9 {
        return false;
    }
    let Some(w) = weights else { return true };
    !matches!((w.get(&from),w.get(&to)),(Some(a),Some(b)) if a==b && *a!=0)
}

mod emitter;
use emitter::emit_pages;
#[cfg(test)]
mod tests;
