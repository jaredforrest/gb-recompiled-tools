//! Recover short, unobserved branch arms that rejoin the trace in one ROM window.
use super::{PAGE, pc};

#[cfg(test)]
mod tests;

const MAX_ARM_OPS: usize = 8;

pub(super) struct Arm {
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) source: usize,
    pub(super) ops: Vec<usize>,
}

// Classify explicit data accesses only. A BIT (HL) reads without writing,
// and calls and returns are not classified by their implicit stack effects.
pub(super) fn access_kind(opcode: u8, cb: u8) -> &'static str {
    match opcode {
        0xcb if cb & 7 == 6 => {
            if cb >> 6 == 1 {
                "load"
            } else {
                "store"
            }
        }
        0x76 => "other", // HALT, not LD (HL),(HL)
        0x70..=0x77 | 0xc5 | 0xd5 | 0xe5 | 0xf5 => "store",
        0x40..=0xbf if opcode & 7 == 6 => "load",
        0xc1 | 0xd1 | 0xe1 | 0xf1 => "load",
        0x02 | 0x08 | 0x12 | 0x22 | 0x32 | 0x34..=0x36 | 0xe0 | 0xe2 | 0xea => "store",
        0x0a | 0x1a | 0x2a | 0x3a | 0xf0 | 0xf2 | 0xfa => "load",
        _ => "other",
    }
}

// Match the pinned decoder, including its one-byte undefined opcodes.
fn length(opcode: u8) -> usize {
    match opcode {
        0x01
        | 0x08
        | 0x11
        | 0x21
        | 0x31
        | 0xc2..=0xc4
        | 0xca
        | 0xcc
        | 0xcd
        | 0xd2
        | 0xd4
        | 0xda
        | 0xdc
        | 0xea
        | 0xfa => 3,
        0x06 | 0x0e | 0x10 | 0x16 | 0x18 | 0x1e | 0x20 | 0x26 | 0x28 | 0x2e | 0x30 | 0x36
        | 0x38 | 0x3e | 0xc6 | 0xcb | 0xce | 0xd6 | 0xde | 0xe0 | 0xe6 | 0xe8 | 0xee | 0xf0
        | 0xf6 | 0xf8 | 0xfe => 2,
        _ => 1,
    }
}

fn straight_line(opcode: u8) -> bool {
    !matches!(
        opcode,
        0x10 | 0x18 | 0x20 | 0x28 | 0x30 | 0x38 | 0x76
        | 0xc0 | 0xc2..=0xc4 | 0xc7..=0xca | 0xcc | 0xcd | 0xcf
        | 0xd0 | 0xd2 | 0xd4 | 0xd7..=0xda | 0xdc | 0xdf
        | 0xe7 | 0xe9 | 0xef | 0xf3 | 0xf7 | 0xfb | 0xff
    )
}

fn missing_successor(rom: &[u8], trace: &[u8], i: usize) -> Option<usize> {
    let next = i + length(rom[i]);
    if next / PAGE != i / PAGE {
        return None;
    }
    let target = match rom[i] {
        0x20 | 0x28 | 0x30 | 0x38 => (pc(i) + 2).checked_add_signed(rom[i + 1] as i8 as isize)?,
        0xc2 | 0xca | 0xd2 | 0xda => usize::from(u16::from_le_bytes([rom[i + 1], rom[i + 2]])),
        _ => return None,
    };
    if target / PAGE != pc(i) / PAGE {
        return None;
    }
    let dest = i - i % PAGE + target % PAGE;
    match (trace[next] != 0, trace[dest] != 0) {
        (true, false) => Some(dest),
        (false, true) => Some(next),
        _ => None,
    }
}

fn follow(rom: &[u8], busy: &[u8], source: usize, start: usize) -> Arm {
    let limit = (source / PAGE + 1) * PAGE;
    let mut end = start;
    let mut ops = Vec::new();
    while end < limit && ops.len() < MAX_ARM_OPS {
        let opcode = rom[end];
        let next = end + length(opcode);
        if next > limit || !straight_line(opcode) || busy[end..next].contains(&1) {
            break;
        }
        ops.push(end);
        let cb = if opcode == 0xcb { rom[end + 1] } else { 0 };
        end = next;
        // A store may switch banks. Require an immediate rejoin.
        if access_kind(opcode, cb) == "store" {
            break;
        }
    }
    Arm {
        start,
        end,
        source,
        ops,
    }
}

pub(super) fn discover(rom: &[u8], trace: &[u8]) -> (Vec<Arm>, Vec<u8>) {
    let mut busy = vec![0; rom.len()];
    for (i, &mark) in trace.iter().enumerate() {
        if mark != 0 {
            let span = length(rom[i]).min(PAGE - i % PAGE);
            busy[i..i + span].fill(1);
        }
    }

    let mut arms = Vec::new();
    for (i, &mark) in trace.iter().enumerate() {
        if mark == 0 {
            continue;
        }
        let Some(start) = missing_successor(rom, trace, i) else {
            continue;
        };
        let arm = follow(rom, &busy, i, start);
        if arm.end / PAGE == i / PAGE && trace[arm.end] != 0 && !arm.ops.is_empty() {
            arms.push(arm);
        }
    }
    arms.sort_unstable_by_key(|arm| (arm.ops.len(), arm.start, arm.source));
    (arms, busy)
}
