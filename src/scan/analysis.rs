//! Translate physical instruction starts into the scanner's stable CSV format.
use super::{
    PAGE,
    discovery::{access_kind, length},
    engine, output,
};
use anyhow::Result;
use std::{io::Write, path::Path};

// Cycles without a taken conditional branch, by high and low opcode nibble.
// CB-prefixed memory operations have a separate timing below.
#[rustfmt::skip]
const CYCLES: [u8; 256] = [
     4, 12,  8,  8,  4,  4,  8,  4, 20,  8,  8,  8,  4,  4,  8,  4,
     4, 12,  8,  8,  4,  4,  8,  4, 12,  8,  8,  8,  4,  4,  8,  4,
     8, 12,  8,  8,  4,  4,  8,  4,  8,  8,  8,  8,  4,  4,  8,  4,
     8, 12,  8,  8, 12, 12, 12,  4,  8,  8,  8,  8,  4,  4,  8,  4,
     4,  4,  4,  4,  4,  4,  8,  4,  4,  4,  4,  4,  4,  4,  8,  4,
     4,  4,  4,  4,  4,  4,  8,  4,  4,  4,  4,  4,  4,  4,  8,  4,
     4,  4,  4,  4,  4,  4,  8,  4,  4,  4,  4,  4,  4,  4,  8,  4,
     8,  8,  8,  8,  8,  8,  4,  8,  4,  4,  4,  4,  4,  4,  8,  4,
     4,  4,  4,  4,  4,  4,  8,  4,  4,  4,  4,  4,  4,  4,  8,  4,
     4,  4,  4,  4,  4,  4,  8,  4,  4,  4,  4,  4,  4,  4,  8,  4,
     4,  4,  4,  4,  4,  4,  8,  4,  4,  4,  4,  4,  4,  4,  8,  4,
     4,  4,  4,  4,  4,  4,  8,  4,  4,  4,  4,  4,  4,  4,  8,  4,
     8, 12, 12, 16, 12, 16,  8, 16,  8, 16, 12,  8, 12, 24,  8, 16,
     8, 12, 12,  4, 12, 16,  8, 16,  8, 16, 12,  4, 12,  4,  8, 16,
    12, 12,  8,  4,  4, 16,  8, 16, 16,  4, 16,  4,  4,  4,  8, 16,
    12, 12,  8,  4,  4, 16,  8, 16, 12,  8, 16,  4,  4,  4,  8, 16,
];

pub(super) fn valid(op: u8) -> bool {
    !matches!(
        op,
        0xd3 | 0xdb | 0xdd | 0xe3 | 0xe4 | 0xeb | 0xec | 0xed | 0xf4 | 0xfc | 0xfd
    )
}

pub(super) fn control(op: u8) -> Option<&'static str> {
    match op {
        0xe9 => Some("indirect"),
        0xc4 | 0xcc | 0xcd | 0xd4 | 0xdc => Some("call"),
        _ if op & 0xc7 == 0xc7 => Some("call"),
        0xc0 | 0xc8 | 0xc9 | 0xd0 | 0xd8 | 0xd9 => Some("return"),
        0x18 | 0x20 | 0x28 | 0x30 | 0x38 | 0xc2 | 0xc3 | 0xca | 0xd2 | 0xda => Some("branch"),
        _ => None,
    }
}

fn timing(op: u8, cb: u8) -> (u8, u8) {
    if op == 0xcb && cb & 7 == 6 {
        return (if cb >> 6 == 1 { 12 } else { 16 }, 0);
    }
    let taken = match op {
        0x20 | 0x28 | 0x30 | 0x38 => 12,
        0xc0 | 0xc8 | 0xd0 | 0xd8 => 20,
        0xc2 | 0xca | 0xd2 | 0xda => 16,
        0xc4 | 0xcc | 0xd4 | 0xdc => 24,
        _ => 0,
    };
    (CYCLES[op as usize], taken)
}

fn index(rom: &[u8], bank: usize, pc: usize) -> Option<usize> {
    if pc >= 0x8000 || bank >= rom.len() / PAGE {
        return None;
    }
    let i = bank * PAGE + pc % PAGE;
    (length(rom[i]) <= PAGE - pc % PAGE).then_some(i)
}

pub(super) fn scan(rom: &[u8], trace: &[u8], dir: &Path) -> Result<(Vec<u8>, Vec<u8>)> {
    let mut direct = vec![0; rom.len()];
    for (bank, pc) in engine::analyze(rom, false).sites {
        if let Some(i) = index(rom, bank, pc) {
            direct[i] = 1;
        }
    }
    let mut candidates = vec![0; rom.len()];
    let mut sites = output(dir, "sites.csv")?;
    let mut issues = output(dir, "diagnostics.csv")?;
    writeln!(
        sites,
        "bank,pc,length,cycles,branch_cycles,kind,observed,entry_driven"
    )?;
    writeln!(issues, "bank,pc,kind,status")?;
    let broad = engine::analyze(rom, true);
    for line in broad.diagnostics {
        writeln!(issues, "{line}")?;
    }
    for (bank, pc) in broad.sites {
        let Some(i) = index(rom, bank, pc) else {
            continue;
        };
        candidates[i] = 1;
        let op = rom[i];
        let cb = if op == 0xcb { rom[i + 1] } else { 0 };
        let (cycles, taken) = timing(op, cb);
        let kind = control(op).unwrap_or_else(|| access_kind(op, cb));
        writeln!(
            sites,
            "{bank},{pc},{},{cycles},{taken},{kind},{},{}",
            length(op),
            u8::from(trace[i] != 0),
            direct[i]
        )?;
    }
    sites.flush()?;
    issues.flush()?;
    Ok((direct, candidates))
}

#[cfg(test)]
mod tests;
