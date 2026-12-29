//! Bank-aware Game Boy ROM decoder and Rust code emitter.
//! An entry is a resolved physical bank plus the CPU-visible address.
use std::collections::{BTreeMap, VecDeque};
use std::fmt::Write;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Site {
    pub bank: u16,
    pub pc: u16,
}
impl Site {
    pub fn key(self) -> u32 {
        u32::from(self.bank) << 16 | u32::from(self.pc)
    }
    pub fn from_key(key: u32) -> Self {
        Self {
            bank: (key >> 16) as u16,
            pc: key as u16,
        }
    }
    pub fn decode(self, rom: &[u8]) -> Option<Instruction> {
        if self.pc >= 0x8000 {
            return None;
        }
        let offset = usize::from(self.bank) * 16384 + usize::from(self.pc % 16384);
        let op = *rom.get(offset)?;
        let size = width(op);
        if offset % 16384 + size > 16384 {
            return None;
        }
        let data = rom.get(offset..offset + size)?;
        let value = match data {
            [_, lo, hi] => u16::from_le_bytes([*lo, *hi]),
            [_, n] => u16::from(*n),
            _ => 0,
        };
        Some(Instruction {
            site: self,
            op,
            value,
        })
    }
}

pub fn width(op: u8) -> usize {
    match op {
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
#[derive(Clone, Copy, Debug)]
pub struct Instruction {
    pub site: Site,
    pub op: u8,
    pub value: u16,
}
impl Instruction {
    pub fn next(self) -> u16 {
        self.site.pc + width(self.op) as u16
    }
    fn relative(self) -> u16 {
        self.next().wrapping_add_signed(self.value as i8 as i16)
    }
    fn target(self) -> Option<u16> {
        match self.op {
            0x18 | 0x20 | 0x28 | 0x30 | 0x38 => Some(self.relative()),
            0xc2..=0xc4 | 0xca | 0xcc | 0xcd | 0xd2 | 0xd4 | 0xda | 0xdc => Some(self.value),
            op if op & 0xc7 == 0xc7 => Some(u16::from(op & 56)),
            _ => None,
        }
    }
    fn falls_through(self) -> bool {
        !matches!(
            self.op,
            0x18 | 0xc3
                | 0xc9
                | 0xd9
                | 0xe9
                | 0xd3
                | 0xdb
                | 0xdd
                | 0xe3
                | 0xe4
                | 0xeb
                | 0xec
                | 0xed
                | 0xf4
                | 0xfc
                | 0xfd
        )
    }
}
/// Never assume which switchable bank is visible from the fixed window.
/// A linker map or profile can supply additional entry points.
pub fn reachable(rom: &[u8], roots: impl IntoIterator<Item = Site>) -> BTreeMap<Site, Instruction> {
    let mut queue: VecDeque<_> = roots.into_iter().collect();
    let mut out = BTreeMap::new();
    while let Some(site) = queue.pop_front() {
        if out.contains_key(&site) {
            continue;
        }
        let Some(i) = site.decode(rom) else { continue };
        out.insert(site, i);
        for pc in i
            .target()
            .into_iter()
            .chain(i.falls_through().then(|| i.next()))
        {
            let bank = match pc {
                0..=0x3fff => 0,
                0x4000..=0x7fff if site.pc >= 0x4000 => site.bank,
                _ => continue,
            };
            queue.push_back(Site { bank, pc });
        }
    }
    out
}

// Field names below are confined to the ABI adapter. No host pointer is
// embedded in generated code. Bus operations go through the timed runtime.
const REG: [&str; 8] = [
    "(*ctx).bc.bytes_mut().b",
    "(*ctx).bc.bytes_mut().c",
    "(*ctx).de.bytes_mut().d",
    "(*ctx).de.bytes_mut().e",
    "(*ctx).hl.bytes_mut().h",
    "(*ctx).hl.bytes_mut().l",
    "",
    "(*ctx).af.bytes_mut().a",
];
const PAIR: [&str; 4] = [
    "(*ctx).bc.word",
    "(*ctx).de.word",
    "(*ctx).hl.word",
    "(*ctx).sp",
];
const COND: [&str; 4] = [
    "(*ctx).f_z==0",
    "(*ctx).f_z!=0",
    "(*ctx).f_c==0",
    "(*ctx).f_c!=0",
];

fn lower(i: Instruction) -> Option<String> {
    let next = i.next();
    lower_with(i, |s, t| format!("{s} (*ctx).pc={next}; gb_tick(ctx,{t});"))
}

mod lowering;
use lowering::lower_with;
pub fn emit(entries: impl IntoIterator<Item = Instruction>) -> (String, usize) {
    let ops: BTreeMap<_, _> = entries
        .into_iter()
        .filter_map(|i| Some((i.site, (i, lower(i)?))))
        .collect();
    let mut out=String::from("#[no_mangle]\npub unsafe extern \"C\" fn extra_rom(ctx:*mut GBContext,bank:u32,addr:u32)->i32 {\nlet mut key=bank<<16|addr;\nloop {match key {\n");
    for (site, (i, code)) in &ops {
        let next = Site {
            bank: site.bank,
            pc: i.next(),
        };
        let chain = i.target().is_none()
            && !matches!(i.op, 0xc0 | 0xc8 | 0xc9 | 0xd0 | 0xd8 | 0xd9 | 0xe9)
            && ops.contains_key(&next);
        writeln!(out, "{}=>{{{code}", site.key()).unwrap();
        if chain {
            writeln!(out,"if (*ctx).safe_ticks!=0 && (*ctx).halted==0 && !gb_stop_or_step(ctx) && (*ctx).pc=={} && gb_resolve_rom_bank(ctx,(*ctx).pc) as u32==bank {{key={};continue;}}",next.pc,next.key()).unwrap();
        }
        out.push_str("return 1;}\n");
    }
    out.push_str("_=>return 0,\n}}}\n");
    (out, ops.len())
}

pub mod pages;
mod patterns;
#[cfg(test)]
mod tests;
pub mod xtensa;

#[cfg(test)]
mod fixture;
