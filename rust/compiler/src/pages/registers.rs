//! Promote byte registers and flags to locals across an already reserved
//! event window. Registers commit only at the single exit. No bus helpers
//! or side exits are permitted here. LLVM assigns physical Xtensa registers.
use super::*;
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
        write!(self.code, "{}={value};", NAMES[r]).unwrap();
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
            0xe0 | 0xf0 | 0xea | 0xfa => {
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
                    write!(self.code, "{at}={a};").unwrap();
                }
            }
            0xcb if imm & 7 != 6 && imm >= 64 => {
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
            _ => return None,
        }
        Some(())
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
            write!(self.code,"let rhs:u8={value};let wide=(a as u16).wrapping_{op}(rhs as u16).wrapping_{op}({cin} as u16);").unwrap();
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
    if locals.writes & 0xf00 == 0 {
        return None;
    }
    let mut out = String::new();
    for (r, name) in NAMES.iter().enumerate() {
        if locals.reads & (1 << r) != 0 {
            write!(out, "let mut {name}:u8={};", field(r)).unwrap();
        } else if locals.writes & (1 << r) != 0 {
            write!(out, "let mut {name}:u8;").unwrap();
        }
    }
    out.push_str(&locals.code);
    for (r, name) in NAMES.iter().enumerate() {
        if locals.writes & (1 << r) != 0 {
            write!(out, "{}={name};", field(r)).unwrap();
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{env, fs, path::Path, process::Command};

    fn instruction(op: u8, value: u16) -> Instruction {
        Instruction {
            site: Site { bank: 0, pc: 0 },
            op,
            value,
        }
    }

    #[test]
    fn barriers() {
        for op in [0x76, 0xfb, 0xf3, 0xcd, 0xc9, 0x86, 0x34, 0xe0, 0xfa, 0xea] {
            assert!(lower(&[instruction(4, 0), instruction(op, 0)]).is_none());
        }
    }

    #[test]
    fn promoted_matches_scalar() {
        let mut cases = String::new();
        let mut count = 0;
        let mut add = |run: &[Instruction]| {
            let Some(body) = lower(run) else { return };
            let scalar: String = run.iter().map(|&i| plain(i).unwrap().0).collect();
            writeln!(cases, "{count}=>if fast{{{body}}}else{{{scalar}}},").unwrap();
            count += 1;
        };
        // The first eight cases vary both operands independently.
        for op in (0x80..=0xb8).step_by(8) {
            add(&[instruction(0, 0), instruction(op, 0)]);
        }
        for op in 0..=255 {
            let imm = match op {
                0xfa | 0xea => 0xd123,
                1 | 17 | 33 => 0x12ab,
                _ => 0x9b,
            };
            for i in [instruction(op, imm), instruction(0xcb, op.into())] {
                // Test both carry propagation and live-in carry.
                add(&[instruction(0, 0), i]);
                add(&[instruction(0x81, 0), i, instruction(0x9f, 0)]);
            }
        }
        assert_eq!(count, 453);
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let dir = env::temp_dir().join(format!("gb-locals-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        for entry in fs::read_dir(root.join("src/guest")).unwrap() {
            let e = entry.unwrap();
            if e.path().extension().is_some_and(|s| s == "rs") {
                fs::copy(e.path(), dir.join(e.file_name())).unwrap();
            }
        }
        let (mut code, _, _) = functions::generate(&vec![0; 32768], "fn 00:0000 0000", "").unwrap();
        writeln!(code,"unsafe fn run(ctx:*mut GBContext,fast:bool,id:usize){{match id{{{cases}_=>panic!()}}}} const CASES:usize={count};").unwrap();
        code.push_str(
            r#"
unsafe fn sample(id:usize,x:u8,b:u8,carry:u8,fast:bool)->[u16;10]{
 let mut c:GBContext=core::mem::zeroed();
 let mut mem=[0u8;8192];let mut high=[0u8;127];
 mem[0x1123]=!x;high[27]=x^123;
 c.wram=mem.as_mut_ptr();c.hram=high.as_mut_ptr();c.wram_bank=1;
 c.af.word=u16::from(x)<<8;
 c.bc.word=u16::from_be_bytes([b,!x]);
 c.de.word=u16::from_be_bytes([x.rotate_left(1),x^15]);
 c.hl.word=u16::from_be_bytes([x^128,x.rotate_right(1)]);
 c.f_z=1;c.f_n=1;c.f_h=1;c.f_c=carry;
 run(&raw mut c,fast,id);
 [c.af.word,c.bc.word,c.de.word,c.hl.word,
 c.f_z.into(),c.f_n.into(),c.f_h.into(),c.f_c.into(),mem[0x1123].into(),high[27].into()]
}
pub unsafe fn check(){
 for id in 0..CASES{for x in 0u8..=255{for carry in [0,1]{
 let values=if id<8{0..=255}else{x.wrapping_add(1)..=x.wrapping_add(1)};
 for b in values{
   assert_eq!(sample(id,x,b,carry,true),sample(id,x,b,carry,false),"case {id} x={x} b={b} carry={carry}");
 }
 }}}
}
"#,
        );
        fs::write(dir.join("cartridge.rs"), code).unwrap();
        let module = fs::read_to_string(dir.join("gbrt.rs")).unwrap()
            + "\n#[path=\"cartridge.rs\"]pub mod cartridge;\n";
        fs::write(dir.join("gbrt.rs"), module).unwrap();
        let fixture = fs::read_to_string(dir.join("mod.rs")).unwrap()
            + r#"
#[no_mangle] static mut g_joypad_buttons:u8=255;
#[no_mangle] static mut g_joypad_dpad:u8=255;
#[no_mangle] extern "C" fn game_audio_submit(_:*const i16,_:usize){}
#[no_mangle] extern "C" fn gbrt_port_detach(_:*mut u8){}
fn main(){unsafe{gbrt::cartridge::check()}}
"#;
        fs::write(dir.join("fixture.rs"), fixture).unwrap();
        let ok = Command::new(env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
            .current_dir(&dir)
            .args(["--edition=2021", "-Awarnings", "fixture.rs"])
            .status()
            .unwrap()
            .success()
            && Command::new(dir.join("fixture"))
                .status()
                .unwrap()
                .success();
        fs::remove_dir_all(dir).unwrap();
        assert!(ok, "{count} cases");
        eprintln!("{} differential inputs", (count - 8) * 512 + 8 * 256 * 512);
    }
}
