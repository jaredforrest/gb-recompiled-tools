//! Windowed Xtensa ABI. a2 holds the context, a3 the event budget, a4..a7
//! A/BC/DE/HL and a8..a11 inverted Z, N, H and C. No calls or literal pools.
use super::{BTreeMap, Instruction, Site, VecDeque};
use std::collections::BTreeSet;
type Lines = Vec<String>;
macro_rules! emit { ($v:expr,$($s:literal),+ $(,)?)=>{{ $($v.push(format!($s));)+ }} }
fn imm(v: &mut Lines, dst: &str, n: u16) {
    if n <= 2047 {
        emit!(v, "movi {dst},{n}");
        return;
    }
    let high = (u32::from(n) + 128) >> 8;
    let low = n as i8;
    emit!(v, "movi {dst},{high}", "slli {dst},{dst},8");
    if low != 0 {
        emit!(v, "addi {dst},{dst},{low}");
    }
}
fn get(v: &mut Lines, i: u8) -> &'static str {
    if i == 7 {
        return "a4";
    }
    let base = 5 + i / 2;
    let shift = if i & 1 == 1 { 0 } else { 8 };
    emit!(v, "extui a12,a{base},{shift},8");
    "a12"
}
fn put(v: &mut Lines, i: u8, x: &str) {
    let p = 5 + i / 2;
    if i == 7 {
        if x != "a4" {
            emit!(v, "mov a4,{x}")
        }
    } else if i & 1 == 1 {
        emit!(
            v,
            "srli a{p},a{p},8",
            "slli a{p},a{p},8",
            "or a{p},a{p},{x}"
        )
    } else {
        emit!(
            v,
            "extui a{p},a{p},0,8",
            "slli a15,{x},8",
            "or a{p},a{p},a15"
        )
    }
}
fn alu(v: &mut Lines, r: u8, x: &str) {
    if (4..=6).contains(&r) {
        let half = u8::from(r == 4);
        let op = ["and", "xor", "or"][usize::from(r - 4)];
        if x != "a4" {
            emit!(v, "{op} a4,a4,{x}")
        } else if r == 5 {
            emit!(v, "movi a4,0")
        }
        emit!(v, "mov a8,a4", "movi a9,0", "movi a10,{half}", "movi a11,0");
    } else {
        let sub = u8::from(r >= 2);
        let op = if sub == 1 { "sub" } else { "add" };
        emit!(v, "{op} a13,a4,{x}");
        if r == 1 || r == 3 {
            emit!(v, "{op} a13,a13,a11")
        }
        emit!(
            v,
            "xor a10,a4,{x}",
            "xor a10,a10,a13",
            "extui a10,a10,4,1",
            "extui a11,a13,8,1",
            "movi a9,{sub}",
            "extui a8,a13,0,8"
        );
        if r != 7 {
            put(v, 7, "a8")
        }
    }
}
fn cb(v: &mut Lines, op: u8) {
    let i = op & 7;
    let k = op >> 3 & 7;
    let x = get(v, i);
    match op >> 6 {
        1 => {
            emit!(v, "extui a8,{x},{k},1", "movi a9,0", "movi a10,1");
            return;
        }
        2 | 3 => {
            let m = 1u8 << k;
            let (mask, ins) = if op < 192 { (!m, "and") } else { (m, "or") };
            emit!(v, "movi a13,{mask}", "{ins} a13,{x},a13");
            put(v, i, "a13");
            return;
        }
        _ => {}
    }
    match k {
        0 | 2 | 4 => {
            emit!(v, "slli a13,{x},1");
            if k == 2 {
                emit!(v, "or a13,a13,a11")
            }
            emit!(v, "extui a11,{x},7,1");
            if k == 0 {
                emit!(v, "or a13,a13,a11")
            }
        }
        6 => emit!(
            v,
            "slli a13,{x},4",
            "srli a14,{x},4",
            "or a13,a13,a14",
            "movi a11,0"
        ),
        _ => {
            emit!(v, "srli a13,{x},1");
            if k == 3 {
                emit!(v, "slli a14,a11,7", "or a13,a13,a14")
            }
            emit!(v, "extui a11,{x},0,1");
            if k == 1 {
                emit!(v, "slli a14,a11,7", "or a13,a13,a14")
            }
            if k == 5 {
                emit!(v, "extui a14,{x},7,1", "slli a14,a14,7", "or a13,a13,a14")
            }
        }
    }
    emit!(v, "extui a8,a13,0,8", "movi a9,0", "movi a10,0");
    put(v, i, "a8");
}
#[derive(Clone, Copy)]
enum Guard {
    Ram(u8),
    Oam(u8),
}
impl Guard {
    fn pair(self) -> u8 {
        match self {
            Self::Ram(p) | Self::Oam(p) => p,
        }
    }
    fn code(self, v: &mut Lines, fail: &str) {
        let p = self.pair();
        match self {
            Self::Oam(_) => emit!(v, "srli a12,a{p},8", "movi a13,254", "beq a12,a13,{fail}"),
            Self::Ram(_) => emit!(v, "extui a12,a{p},13,3", "bnei a12,6,{fail}"),
        }
    }
}
struct Node {
    ticks: u16,
    guard: Option<Guard>,
    code: Lines,
    branch: Option<&'static str>,
    edges: Vec<u16>,
}
mod assembly;
mod lower;
mod region;
use lower::lower;
struct Block {
    cost: u16,
    guard: Option<Guard>,
    code: Lines,
    branch: Option<&'static str>,
    edges: Vec<u16>,
}
pub struct Region {
    pub entry: Site,
    pub sites: BTreeSet<u16>,
    blocks: BTreeMap<u16, Block>,
}
#[cfg(test)]
mod tests;
