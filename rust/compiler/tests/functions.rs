//! Synthetic address-only function maps. No SDK or reference source required.
use gb_static::pages::functions::{generate, generate_with_mode, validate, Mode};
use std::{env, fs, path::Path, process::Command};

#[test]
fn malformed_maps_fail_closed() {
    let mut rom = vec![0; 32768];
    rom[0x3fff] = 0x01;
    for map in [
        "",
        "fn 00:0000 0001",
        "fn 00:0000 0000 0000",
        "fn 00:0000 0000\nfn 00:0000 0000",
        "fn 00:4000 4000",
        "fn 01:0000 0000",
        "fn 02:4000 4000",
        "fn 00:3fff 3fff",
        "fn 00:0000 0000\ndma ff80 10",
        "fn 00:0000 0000\nnative 00:0000 0001",
        "fn 00:0000 0000\nextra code",
    ] {
        assert!(validate(&rom, map).is_err(), "{map}");
    }
    rom[0x143] = 0xc0;
    assert!(validate(&rom, "fn 00:0000 0000").is_err());
}

#[test]
fn decode_from_cartridge() {
    let mut rom = vec![0; 32768];
    rom[..3].copy_from_slice(&[0x3e, 12, 0xc9]);
    let map = "fn 00:0000 0000 0002";
    let compile = |rom: &[u8]| generate(rom, map, "1000 00:0000").unwrap();
    let code = compile(&rom);
    assert_eq!(code, compile(&rom));
    rom[1] = 18;
    assert_ne!(code, compile(&rom));
}

#[test]
fn linked_call_and_banked_entry() {
    assert!("unknown".parse::<Mode>().is_err());
    for mode in [
        Mode::Standard,
        Mode::Compact,
        Mode::Resident,
        Mode::Outline,
        Mode::Split,
        Mode::Link,
        Mode::Leaf,
    ] {
        check_mode(mode);
    }
}
fn check_mode(mode: Mode) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let dir = env::temp_dir().join(format!("gb-functions-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let code = build_mode(mode);
    fixture::copy_guest(&root.join("src/guest"), &dir).expect("copy runtime fixture");
    // Instrument the first slow step without booting peripherals. An
    // early stop makes any speculative writes to later registers visible.
    let tick_import = "use super::gb_tick;";
    assert_eq!(code.matches(tick_import).count(), 1);
    let code = code.replace(tick_import, "")
        + r#"
pub static mut TIMED:u32=0;
unsafe fn gb_tick(ctx:*mut GBContext,cost:u32){
    TIMED+=cost;
    (*ctx).control.stop_or_step=1;
}
"#;
    fs::write(dir.join("cartridge.rs"), code).unwrap();
    let module = fs::read_to_string(dir.join("gbrt.rs")).unwrap()
        + include_str!("data/function_cases.rs")
        + include_str!("data/branch_cases.rs");
    fs::write(dir.join("gbrt.rs"), module).unwrap();
    let fixture = fs::read_to_string(dir.join("mod.rs")).unwrap()
        + r#"
#[no_mangle] static mut g_joypad_buttons:u8=255;
#[no_mangle] static mut g_joypad_dpad:u8=255;
#[no_mangle] extern "C" fn game_audio_submit(_:*const i16,_:usize){}
#[no_mangle] extern "C" fn gbrt_port_detach(_:*mut u8){}
fn main(){unsafe{gbrt::check()}}
"#;
    fs::write(dir.join("fixture.rs"), fixture).unwrap();
    let ok = Command::new(env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
        .current_dir(&dir)
        .args(["--edition=2021", "fixture.rs"])
        .status()
        .unwrap()
        .success()
        && Command::new(dir.join("fixture"))
            .status()
            .unwrap()
            .success();
    fs::remove_dir_all(dir).unwrap();
    assert!(ok);
}

#[path = "data/mode_inputs.rs"]
mod inputs;
use inputs::mode_inputs;
fn build_mode(mode: Mode) -> String {
    let (rom, map, visits) = mode_inputs();
    let visits = format!("{visits}1200 00:0220\n1200 00:0221\n1200 00:0230\n1200 00:0231\n1200 \
        00:0200\n1200 00:0201\n1200 00:0210\n1200 00:0211\n1200 00:0110\n1200 00:0120\n1200 01:4004\n1200 \
        01:4005\n1200 01:4006\n1200 00:0000\n1 00:0010");
    let outlined = cfg!(feature = "outline-resident") && mode == Mode::Resident;
    let (code, n, asm) = if outlined {
        // Exercise both the hot run and its event-boundary side exit
        // using the same synthetic register and WRAM cases below.
        gb_static::pages::functions::generate_profiled(&rom, &map, &visits, "1\n1", 2)
    } else {
        generate_with_mode(&rom, &map, &visits, mode)
    }.unwrap();
    assert_eq!(n, 92);
    assert_eq!(code.contains("let mut pc=u32::from((*ctx).pc);"),
        outlined && cfg!(feature = "word-dispatch"));
    for target in [552, 568] {
        assert_eq!(
            code.contains(&format!("pc={target};(*ctx).pc=pc;")),
            outlined && cfg!(feature = "direct-tail")
        );
    }
    let fused = cfg!(feature = "wram-fusion") && mode == Mode::Resident;
    assert_eq!(code.contains("let cell="), fused);
    assert_eq!(code.contains("'step:{"), mode == Mode::Resident);
    assert_eq!(
        code.matches("safe_ticks+=4;").count(),
        if mode == Mode::Resident { 2 } else { 0 }
    );
    assert_eq!(asm.contains(".global body_0040"), mode == Mode::Leaf);
    assert_eq!(code.contains("fn rare("), mode == Mode::Split);
    assert_eq!(code.contains("fn slow("), mode == Mode::Outline || outlined);
    let code = format!(
        "pub const FUSED:bool={};pub const LINK:bool={};pub const LEAF:bool={};\n{code}",
        fused,
        mode == Mode::Link,
        mode == Mode::Leaf
    );
    code
}

#[test]
fn resident_immediate_access_stays_off_io_and_mbc_writes() {
    for (op, addr, direct) in [
        (0xfa, 0x7fffu16, true),
        (0xfa, 0x8000, false),
        (0xfa, 0xc000, true),
        (0xea, 0xdfff, true),
        (0xea, 0x2000, false),
        (0xea, 0xe000, false),
        (0xea, 0xff46, false),
        (0xfa, 0xff44, false),
    ] {
        let mut rom = vec![0; 32768];
        rom[0] = op;
        rom[1..3].copy_from_slice(&addr.to_le_bytes());
        let (code, _, _) =
            generate_with_mode(&rom, "fn 00:0000 0000", "100 00:0000", Mode::Resident).unwrap();
        let body = code.split("fn body_0000(").nth(1).unwrap();
        let action = if op == 0xfa { "load" } else { "store" };
        assert_eq!(
            body.contains(&format!("{action}(ctx,{addr},")),
            direct,
            "{op:x} {addr:x}"
        );
    }
}

#[cfg(feature = "wram-fusion")]
#[test]
fn select_only_used_sites_in_stable_order() {
    use gb_static::pages::functions::generate_profiled;
    let mut rom = vec![0; 32768];
    rom[..2].copy_from_slice(&[0x2a, 0x80]);
    rom[16..18].copy_from_slice(&[0x1a, 0x80]);
    let map = "fn 00:0000 0000 0001\nfn 00:0010 0010 0011";
    let visits = "1200 00:0000\n1200 00:0001\n1200 00:0010\n1200 00:0011";
    let build = |counts, n| generate_profiled(&rom, map, visits, counts, n);
    let all = generate_with_mode(&rom, map, visits, Mode::Resident).unwrap();
    assert_eq!(all.0.matches("let cell=").count(), 2);
    assert_eq!(build("2\n1", 2).unwrap(), all);
    let first = build("1\n1", 1).unwrap();
    assert_eq!(first, build("7\n0", 2).unwrap());
    assert_eq!(first.0.matches("let cell=").count(), 1);
    assert_ne!(first, build("1\n2", 1).unwrap());
    assert!(!build("0\n0", 2).unwrap().0.contains("let cell="));
    for bad in ["", "1", "1\n2\n3", "1\n-1", "abc\n3"] {
        assert!(build(bad, 1).is_err());
    }
}

#[path = "../src/fixture.rs"]
mod fixture;
