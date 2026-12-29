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

/// Only register-only operations use the supplied scheduling callback.
/// Bus accesses, control transfers and OAM-sensitive operations retain
/// their exact timing and cannot enter an ordinary register batch.
fn lower_with(i: Instruction, mut step: impl FnMut(String, u8) -> String) -> Option<String> {
    let op = i.op;
    let n = i.value;
    let next = i.next();
    let src = REG[(op & 7) as usize];
    let dst = REG[(op >> 3 & 7) as usize];
    let pair = PAIR[(op >> 4 & 3) as usize];
    let cond = COND[(op >> 3 & 3) as usize];
    let a = REG[7];
    let hl = PAIR[2];
    let timed = |s: String| format!("{s} (*ctx).pc={next};");
    let read = |dst: &str, addr: &str, ticks: u8| {
        timed(format!(
            "{dst}=gbrt_timed_bus_read8(ctx,{addr},{});",
            ticks - 1
        ))
    };
    let write = |addr: &str, value: &str, ticks: u8| {
        timed(format!(
            "gbrt_timed_bus_write8(ctx,{addr},{value},{});",
            ticks - 1
        ))
    };
    Some(match op {
        0 => step(String::new(), 4),
        // The HALT bug and STOP require the interpreter's fetch path.
        0x76 | 0x10 => return None,
        0x07 | 0x0f | 0x17 | 0x1f | 0x27 => {
            let helper = ["rlca", "rrca", "rla", "rra", "daa"][usize::from(op >> 3)];
            step(format!("gb_{helper}(ctx);"), 4)
        }
        0x2f => step(format!("{a}=!{a};(*ctx).f_n=1;(*ctx).f_h=1;"), 4),
        0x3f => step("(*ctx).f_n=0;(*ctx).f_h=0;(*ctx).f_c^=1;".into(), 4),
        0x0b | 0x1b | 0x2b | 0x3b => timed(format!("gbrt_timed_dec16(ctx,&raw mut {pair});")),
        0x34 | 0x35 => {
            let helper = if op == 0x34 { "inc8" } else { "dec8" };
            timed(format!("let addr={hl};let old=gbrt_timed_bus_read8(ctx,addr,7);let value=gb_{helper}(ctx,old);gbrt_timed_bus_rmw_write8(ctx,addr,value);"))
        }
        0xe2 => write(&format!("0xff00|u16::from({})", REG[1]), a, 8),
        0xf2 => read(a, &format!("0xff00|u16::from({})", REG[1]), 8),
        0xe8 => timed(format!("gbrt_timed_add_sp(ctx,{});", next - 1)),
        0xf8 => timed(format!("gbrt_timed_ld_hl_sp_n(ctx,{});", next - 1)),
        0xf9 => step(format!("(*ctx).sp={hl};"), 8),
        0xe9 => format!("gbrt_timed_jump(ctx,{hl},4);"),
        0xd9 => "gbrt_timed_reti(ctx);".into(),
        0xc4 | 0xcc | 0xd4 | 0xdc => format!(
            "if {cond}{{gbrt_timed_call(ctx,{n},{next});}}else{{gbrt_timed_jump(ctx,{next},12);}}"
        ),
        op if op & 0xc7 == 0xc7 => format!("gbrt_timed_rst(ctx,{},{next});", op & 56),

        0x40..=0x7f if src.is_empty() => read(dst, hl, 8),
        0x40..=0x7f if dst.is_empty() => write(hl, src, 8),
        0x40..=0x7f => step(format!("{dst}={src};"), 4),
        0x01 | 0x11 | 0x21 | 0x31 => step(format!("{pair}={n};"), 12),
        0x03 | 0x13 | 0x23 | 0x33 => timed(format!("gbrt_timed_inc16(ctx,&raw mut {pair});")),
        0x09 | 0x19 | 0x29 | 0x39 => step(format!("gb_add16(ctx,{pair});"), 8),
        0x36 => write(hl, &n.to_string(), 12),
        op if op & 0xc7 == 6 => step(format!("{dst}={n};"), 8),
        op if (op & 0xc6) == 4 && !dst.is_empty() => {
            let f = if op & 1 == 0 { "gb_inc8" } else { "gb_dec8" };
            step(format!("{dst}={f}(ctx,{dst});"), 4)
        }
        0x22 | 0x32 | 0x2a | 0x3a => {
            let delta = if op & 16 == 0 { 1 } else { -1 };
            timed(if op & 8 == 0 {
                format!("gbrt_timed_hl_write_auto(ctx,{a},{delta});")
            } else {
                format!("{a}=gbrt_timed_hl_read_auto(ctx,{delta});")
            })
        }
        0x02 | 0x0a | 0x12 | 0x1a | 0xea | 0xfa | 0xe0 | 0xf0 => {
            let (addr, t) = match op {
                0xea | 0xfa => (n.to_string(), 16),
                0xe0 | 0xf0 => ((0xff00 + n).to_string(), 12),
                _ => (pair.to_string(), 8),
            };
            if matches!(op, 0x02 | 0x12 | 0xea | 0xe0) {
                write(&addr, a, t)
            } else {
                read(a, &addr, t)
            }
        }
        0x80..=0xbf | 0xc6 | 0xce | 0xd6 | 0xde | 0xe6 | 0xee | 0xf6 | 0xfe => {
            let f = ["add", "adc", "sub", "sbc", "and", "xor", "or", "cp"][(op >> 3 & 7) as usize];
            if op >= 0xc0 {
                step(format!("gb_{f}8(ctx,{n});"), 8)
            } else if src.is_empty() {
                timed(format!("gb_{f}8(ctx,gbrt_timed_bus_read8(ctx,{hl},7));"))
            } else {
                step(format!("gb_{f}8(ctx,{src});"), 4)
            }
        }
        0x37 => step("(*ctx).f_n=0;(*ctx).f_h=0;(*ctx).f_c=1;".into(), 4),
        0xcb => {
            let r = REG[(n & 7) as usize];
            let bit = (n >> 3) & 7;
            let val = if r.is_empty() { "value" } else { r };
            let body = match n >> 6 {
                0 => {
                    let rot = ["rlc", "rrc", "rl", "rr", "sla", "sra", "swap", "srl"][bit as usize];
                    format!("{val}=gb_{rot}(ctx,{val});")
                }
                1 => format!("gb_bit(ctx,{bit},{val});"),
                2 => format!("{val}&=!(1<<{bit});"),
                _ => format!("{val}|=1<<{bit};"),
            };
            if !r.is_empty() {
                step(body, 8)
            } else if n >> 6 == 1 {
                timed(format!(
                    "gb_bit(ctx,{bit},gbrt_timed_bus_read8(ctx,{hl},11));"
                ))
            } else {
                timed(format!("let addr={hl};let mut value=gbrt_timed_bus_read8(ctx,addr,11);{body} gbrt_timed_bus_rmw_write8(ctx,addr,value);"))
            }
        }
        0x18 | 0x20 | 0x28 | 0x30 | 0x38 | 0xc2 | 0xc3 | 0xca | 0xd2 | 0xda => {
            let target = i.target()?;
            let t = if op < 0x40 { 12 } else { 16 };
            let jump = format!("gbrt_timed_jump(ctx,{target},{t});");
            if matches!(op, 0x18 | 0xc3) {
                jump
            } else {
                format!(
                    "if {cond}{{{jump}}}else{{gbrt_timed_jump(ctx,{next},{});}}",
                    t - 4
                )
            }
        }
        0xcd => format!("gbrt_timed_call(ctx,{n},{next});"),
        0xc9 => "gbrt_timed_ret(ctx);".into(),
        0xc0 | 0xc8 | 0xd0 | 0xd8 => {
            format!("if {cond}{{gbrt_timed_ret_cc(ctx);}}else{{gbrt_timed_jump(ctx,{next},8);}}")
        }
        0xf5 => timed("gb_pack_flags(ctx);gbrt_timed_push16(ctx,(*ctx).af.word & 0xfff0);".into()),
        0xf1 => timed("(*ctx).af.word=gbrt_timed_pop16(ctx)&0xfff0;(*ctx).unpack_flags();".into()),
        0xc1 | 0xd1 | 0xe1 => timed(format!("{pair}=gbrt_timed_pop16(ctx);")),
        0xc5 | 0xd5 | 0xe5 => timed(format!("gbrt_timed_push16(ctx,{pair});")),
        _ => return None,
    })
}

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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn instruction_boundaries() {
        let mut rom = vec![0; 32768];
        let end = Site {
            bank: 0,
            pc: 0x3fff,
        };
        rom[0x3fff] = 0x01;
        assert!(end.decode(&rom).is_none());
        assert!(Site {
            bank: 2,
            pc: 0x4000
        }
        .decode(&rom)
        .is_none());
        assert!(Site {
            bank: 0,
            pc: 0x8000
        }
        .decode(&rom)
        .is_none());
        for op in 0..=255 {
            let data = [op, 0x34, 0x12];
            let site = Site { bank: 0, pc: 0 };
            let len = width(op);
            assert!(site.decode(&data[..len - 1]).is_none());
            let decoded = site.decode(&data).unwrap();
            assert_eq!(decoded.value, [0, 0, 0x34, 0x1234][len]);
            let unsupported = matches!(
                op,
                0x08 | 0x10
                    | 0x76
                    | 0xd3
                    | 0xdb
                    | 0xdd
                    | 0xe3
                    | 0xe4
                    | 0xeb
                    | 0xec
                    | 0xed
                    | 0xf3
                    | 0xf4
                    | 0xfb
                    | 0xfc
                    | 0xfd
            );
            assert_eq!(lower(decoded).is_none(), unsupported, "opcode {op:02x}");
            assert!(lower(site.decode(&[0xcb, op]).unwrap()).is_some());
        }
    }
    #[test]
    fn graph_respects_banks() {
        let mut rom = vec![0; 3 * 16384];
        rom[..3].copy_from_slice(&[0xc3, 0, 0x40]);
        rom[16384..16387].copy_from_slice(&[0x20, 0xfe, 0xc9]);
        rom[32768] = 0xc9;
        let fixed = Site { bank: 0, pc: 0 };
        let b1 = Site {
            bank: 1,
            pc: 0x4000,
        };
        let b2 = Site {
            bank: 2,
            pc: 0x4000,
        };
        assert_eq!(reachable(&rom, [fixed]).len(), 1);
        let graph = reachable(&rom, [b1, b2, b1]);
        assert_eq!(graph.len(), 3);
        assert_eq!(graph[&b1].relative(), 0x4000);
        assert_eq!(Site::from_key(b2.key()), b2);
        assert_eq!(
            emit(graph.values().copied()),
            emit(graph.values().rev().copied())
        );
    }
}
pub mod pages;
mod patterns;
pub mod xtensa;
