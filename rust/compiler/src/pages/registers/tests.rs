use super::*;
use crate::{
    pages::{functions, plain},
    Site,
};
use std::fmt::Write;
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

fn cases() -> (String, usize) {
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
    if cfg!(feature = "word-dispatch") {
        // Store, overwrite A, reload the same byte, and mix both regions.
        let w = instruction(0xea, 0xd123);
        let h = instruction(0xe0, 0x9b);
        let rw = instruction(0xfa, 0xd123);
        let rh = instruction(0xf0, 0x9b);
        let clear = instruction(0xaf, 0);
        add(&[w, clear, rw]);
        add(&[h, clear, rh]);
        add(&[w, rh, h, rw, clear, rh]);
        add(&[rh, w, clear, h, rw]);
        assert_eq!(count, 461);
    } else {
        assert_eq!(count, 453);
    }
    (cases, count)
}
#[test]
fn promoted_matches_scalar() {
    let (cases, count) = cases();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let dir = env::temp_dir().join(format!("gb-locals-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    crate::fixture::copy_guest(&root.join("src/guest"), &dir).expect("copy runtime fixture");
    let (mut code, _, _) = functions::generate(&vec![0; 32768], "fn 00:0000 0000", "").unwrap();
    writeln!(
        code,
        "unsafe fn run(ctx:*mut GBContext,fast:bool,id:usize){{match id{{{cases}_=>panic!()}}}} \
        const CASES:usize={count};"
    )
    .unwrap();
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
    let ok = run_fixture(&dir);
    fs::remove_dir_all(dir).unwrap();
    assert!(ok, "{count} cases");
    eprintln!("{} differential inputs", (count - 8) * 512 + 8 * 256 * 512);
}
fn run_fixture(dir: &Path) -> bool {
    Command::new(env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
        .current_dir(dir)
        .args(["--edition=2021", "-Awarnings", "fixture.rs"])
        .status()
        .unwrap()
        .success()
        && Command::new(dir.join("fixture"))
            .status()
            .unwrap()
            .success()
}
