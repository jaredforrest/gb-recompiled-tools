//! Promote byte registers and flags to locals across an already reserved
//! event window. Registers commit only at the single exit. No bus helpers
//! or side exits are permitted here. LLVM assigns physical Xtensa registers.
use super::{Instruction, REG};
use crate::text::SourceText;
const NAMES: [&str; 12] = [
    "b", "c", "d", "e", "h", "l", "", "a", "z", "n", "half", "carry",
];
fn field(r: usize) -> &'static str {
    match r {
        8 => "(*ctx).f_z",
        9 => "(*ctx).f_n",
        10 => "(*ctx).f_h",
        11 => "(*ctx).f_c",
        _ => REG[r],
    }
}
#[derive(Default)]
struct Locals {
    reads: u16,
    writes: u16,
    code: String,
}
impl Locals {
    fn read(&mut self, r: usize) -> &'static str {
        self.reads |= (1 << r) & !self.writes;
        NAMES[r]
    }
    fn set(&mut self, r: usize, value: &str) {
        self.writes |= 1 << r;
        self.code.emit(format_args!("{}={value};", NAMES[r]));
    }
    fn op(&mut self, i: Instruction) -> Option<()> {
        let o = i.op;
        let dst = usize::from(o >> 3 & 7);
        let src = usize::from(o & 7);
        let imm = i.value;
        match o {
            0 => (),
            0x40..=0x7f if dst != 6 && src != 6 => {
                let x = self.read(src);
                self.set(dst, x);
            }
            0x01 | 0x11 | 0x21 => {
                let [lo, hi] = imm.to_le_bytes();
                self.set(dst, &hi.to_string());
                self.set(dst + 1, &lo.to_string());
            }
            0..=63 if src == 6 && dst != 6 => self.set(dst, &imm.to_string()),
            0..=63 if matches!(src, 4 | 5) && dst != 6 => {
                let x = self.read(dst);
                let (f, test, sub) = if src == 4 {
                    ("add", 15, "0")
                } else {
                    ("sub", 0, "1")
                };
                self.set(10, &format!("u8::from({x}&15=={test})"));
                self.set(9, sub);
                self.set(dst, &format!("{x}.wrapping_{f}(1)"));
                self.set(8, &format!("u8::from({x}==0)"));
            }
            0x80..=0xbf if src != 6 => {
                let x = self.read(src);
                self.alu(dst, x);
            }
            0xc6 | 0xce | 0xd6 | 0xde | 0xe6 | 0xee | 0xf6 | 0xfe => {
                self.alu(dst, &imm.to_string())
            }
            _ => return self.extended(o, imm),
        }
        Some(())
    }
    fn extended(&mut self, o: u8, imm: u16) -> Option<()> {
        match o {
            0xe0 | 0xf0 | 0xea | 0xfa => self.access(o, imm)?,
            0xcb if imm & 7 != 6 && imm >= 64 => self.bits(imm),
            _ => return None,
        }
        Some(())
    }
    fn access(&mut self, o: u8, imm: u16) -> Option<()> {
        let addr = if matches!(o, 0xe0 | 0xf0) {
            0xff00 + imm
        } else {
            imm
        };
        let (region, offset) = match addr {
            0xff80..=0xfffe => ("hram", addr - 0xff80),
            0xc000..=0xdfff => ("wram", addr - 0xc000),
            _ => return None,
        };
        let at = format!("*(*ctx).{region}.add({offset})");
        if matches!(o, 0xfa | 0xf0) {
            self.set(7, &at)
        } else {
            let a = self.read(7);
            self.code.emit(format_args!("{at}={a};"));
        }
        Some(())
    }
    fn bits(&mut self, imm: u16) {
        let r = usize::from(imm & 7);
        let x = self.read(r);
        let mask = 1u8 << (imm >> 3 & 7);
        match imm >> 6 {
            1 => {
                self.set(8, &format!("u8::from({x}&{mask}==0)"));
                self.set(9, "0");
                self.set(10, "1");
            }
            2 => self.set(r, &format!("{x}&{}", !mask)),
            _ => self.set(r, &format!("{x}|{mask}")),
        }
    }
    fn alu(&mut self, kind: usize, value: &str) {
        self.read(7);
        if (4..=6).contains(&kind) {
            let op = ["&", "^", "|"][kind - 4];
            self.set(7, &format!("a{op}{value}"));
            self.set(8, "u8::from(a==0)");
            self.set(9, "0");
            self.set(10, if kind == 4 { "1" } else { "0" });
            self.set(11, "0");
        } else {
            let sub = kind >= 2;
            let op = if sub { "sub" } else { "add" };
            let cin = if matches!(kind, 1 | 3) {
                self.read(11);
                "u8::from(carry!=0)"
            } else {
                "0"
            };
            self.code.emit(format_args!("let rhs:u8={value};let wide=(a as u16).wrapping_{op}(rhs as \
                u16).wrapping_{op}({cin} as u16);"));
            self.set(8, "u8::from(wide as u8==0)");
            self.set(9, if sub { "1" } else { "0" });
            self.set(10, "((a^rhs^(wide as u8))>>4)&1");
            self.set(11, "(wide>>8) as u8&1");
            if kind != 7 {
                self.set(7, "wide as u8");
            }
        }
    }
}
pub(super) fn lower(run: &[Instruction]) -> Option<String> {
    if run.len() < 2 {
        return None;
    }
    let mut locals = Locals::default();
    for &i in run {
        locals.op(i)?
    }
    // Use ordinary lowering for cheap moves. Focus on removing redundant
    // flag writes and calls to the ALU.
    // The reserved run cannot call a device or switch banks. Reuse the
    // backing pointer, but keep the actual byte accesses in guest order.
    let memory = cfg!(feature = "word-dispatch") && locals.code.contains(".add(");
    if memory {
        for region in ["hram", "wram"] {
            let field = format!("(*ctx).{region}");
            if locals.code.matches(&field).count() >= 2 {
                let accesses = locals.code.replace(&field, region);
                locals.code = format!("let {region}={field};{accesses}");
            }
        }
    }
    if locals.writes & 0xf00 == 0 && !memory {
        return None;
    }
    let mut out = String::new();
    for (r, name) in NAMES.iter().enumerate() {
        if locals.reads & (1 << r) != 0 {
            out.emit(format_args!("let mut {name}:u8={};", field(r)));
        } else if locals.writes & (1 << r) != 0 {
            out.emit(format_args!("let mut {name}:u8;"));
        }
    }
    out.push_str(&locals.code);
    for (r, name) in NAMES.iter().enumerate() {
        if locals.writes & (1 << r) != 0 {
            out.emit(format_args!("{}={name};", field(r)));
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests;
