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
    let mut rom = vec![0; 1 << 20];
    // CALL 0010, LD B,A. Leaf loads a constant and returns.
    rom[..4].copy_from_slice(&[0xcd, 16, 0, 0x47]);
    rom[16..19].copy_from_slice(&[0x3e, 42, 0xc9]);
    rom[16384..16386].copy_from_slice(&[0x3e, 7]);
    rom[32768..32770].copy_from_slice(&[0x3e, 12]);
    rom[48..58].copy_from_slice(&[0x3e, 0xc0, 0xe0, 0x46, 0x3e, 0x28, 0x3d, 0x20, 0xfd, 0xc9]);
    // ADD B, ADC A, INC C. Another bank jumps to the same numeric PC.
    rom[16388..16391].copy_from_slice(&[0x80, 0x8f, 0x0c]);
    rom[32772..32775].copy_from_slice(&[0xc3, 5, 0x40]);
    rom[64..66].copy_from_slice(&[0xa7, 0xc9]);
    rom[80] = 0xfb;
    let map =
        "fn 00:0000 0000 0003\nfn 00:0010 0010 0012\nfn 01:4000 4000\nfn 02:4000 4000\nfn 01:4004 4004 4005 4006\nfn 02:4004 4004\nfn 00:0040 0040 0041\nfn 00:0050 0050\ndma ff80 48";

    // Cross a hot/cold split in both directions and jump between two
    // physical functions with a cycle in the call graph.
    let mut map = map.to_string() + "\nfn 00:0100";
    use std::fmt::Write;
    for pc in 256..304 {
        write!(map, " {pc:04x}").unwrap();
    }
    rom[272] = 0x04;
    rom[273] = 0x0c;
    rom[288] = 0x14;
    rom[320..326].copy_from_slice(&[0xc3, 0x43, 1, 0xc3, 0x40, 1]);
    map.push_str("\nfn 00:0140 0140\nfn 00:0143 0143");
    // INC B followed by JR NZ or JP NZ. Targets are outside the map.
    rom[512..515].copy_from_slice(&[0x04, 0x20, 5]);
    rom[528..532].copy_from_slice(&[0x04, 0xc2, 0x18, 2]);
    map.push_str("\nfn 00:0200 0200 0201\nfn 00:0210 0210 0211");
    // INC B followed by unconditional JR and JP outside the map.
    rom[544..547].copy_from_slice(&[0x04, 0x18, 5]);
    rom[560..564].copy_from_slice(&[0x04, 0xc3, 0x38, 2]);
    map.push_str("\nfn 00:0220 0220 0221\nfn 00:0230 0230 0231");
    // These banked entries intentionally collide in the resident target cache.
    rom[32768 + 0xc3..32768 + 0xc5].copy_from_slice(&[0x3e, 9]);
    map.push_str("\nfn 02:40c3 40c3\nfn 00:0300");
    let mut visits = String::new();
    for pc in (768..800).step_by(2) {
        rom[pc] = 0x20;
        rom[pc + 1] = (798 - pc) as u8;
        write!(map, " {pc:04x}").unwrap();
        writeln!(visits, "1200 00:{pc:04x}").unwrap();
    }
    // Read the last byte of work RAM, then add B. A second block
    // modifies RAM in place and reads the resulting flags via ADC.
    rom[0x600..0x602].copy_from_slice(&[0x2a, 0x80]);
    rom[0x610..0x612].copy_from_slice(&[0x34, 0x88]);
    map.push_str("\nfn 00:0600 0600 0601\nfn 00:0610 0610 0611");
    for pc in [0x600, 0x601, 0x610, 0x611] {
        writeln!(visits, "1200 00:{pc:04x}").unwrap();
    }
    let visits = format!("{visits}1200 00:0220\n1200 00:0221\n1200 00:0230\n1200 00:0231\n1200 00:0200\n1200 00:0201\n1200 00:0210\n1200 00:0211\n1200 00:0110\n1200 00:0120\n1200 01:4004\n1200 01:4005\n1200 01:4006\n1200 00:0000\n1 00:0010");
    let outlined = cfg!(feature = "outline-resident") && mode == Mode::Resident;
    let (code, n, asm) = if outlined {
        // Exercise both the hot run and its event-boundary side exit
        // using the same synthetic register and WRAM cases below.
        gb_static::pages::functions::generate_profiled(&rom, &map, &visits, "1\n1", 2)
    } else {
        generate_with_mode(&rom, &map, &visits, mode)
    }.unwrap();
    assert_eq!(n, 92);
    for target in [552, 568] {
        assert_eq!(
            code.contains(&format!("pc={target};(*ctx).pc=pc;")),
            outlined && cfg!(feature = "direct-tail")
        );
    }
    let fused = cfg!(feature = "wram-fusion") && mode == Mode::Resident;
    assert_eq!(code.contains("let cell="), fused);
    assert_eq!(code.contains("'step:{"), mode == Mode::Resident);
    assert_eq!(code.matches("safe_ticks+=4;").count(), if mode == Mode::Resident { 2 } else { 0 });
    assert_eq!(asm.contains(".global body_0040"), mode == Mode::Leaf);
    assert_eq!(code.contains("fn rare("), mode == Mode::Split);
    assert_eq!(code.contains("fn slow("), mode == Mode::Outline || outlined);
    let code = format!(
        "pub const FUSED:bool={};pub const LINK:bool={};pub const LEAF:bool={};\n{code}",
        fused,
        mode == Mode::Link,
        mode == Mode::Leaf
    );
    for entry in fs::read_dir(root.join("src/guest")).unwrap() {
        let e = entry.unwrap();
        if e.path().extension().is_some_and(|s| s == "rs") {
            fs::copy(e.path(), dir.join(e.file_name())).unwrap();
        }
    }
    // Instrument the first slow step without booting peripherals. An
    // early stop makes any speculative writes to later registers visible.
    let code = code
        + r#"
pub static mut TIMED:u32=0;
unsafe fn gb_tick(ctx:*mut GBContext,cost:u32){
    TIMED+=cost;
    (*ctx).control.stop_or_step=1;
}
"#;
    fs::write(dir.join("cartridge.rs"), code).unwrap();
    let module = fs::read_to_string(dir.join("gbrt.rs")).unwrap()
        + r#"
#[path="cartridge.rs"] mod cartridge;
pub unsafe fn check(){
 let mut mem=[0u8;12288];
 let mut c:GBContext=core::mem::zeroed();
 c.wram=mem.as_mut_ptr();c.wram_bank=1;c.sp=0xe000;c.safe_ticks=200;
 s3_cpu.owner=&raw mut c;
 assert_eq!(cartridge::extra_rom(&raw mut c,0,0),1);
 assert_eq!((c.pc,c.safe_ticks,c.sp,c.bc.bytes().b),(4,148,0xe000,42));
 assert_eq!(&mem[8190..8192],&[3,0]);
 for (bank,a) in [(1,7),(2,12)]{
  c.pc=0x4000;c.rom_bank_low=bank;
  assert_eq!(cartridge::extra_rom(&raw mut c,bank.into(),0x4000),1);
  assert_eq!((c.pc,c.af.bytes().a),(0x4002,a));
 }
 assert_eq!(cartridge::extra_rom(&raw mut c,1,0x4002),0);
 c.rom_bank_low=1;
 // Bank 2's JP must not force an extra entry in bank 1.
 c.pc=0x4005;
 assert_eq!(cartridge::extra_rom(&raw mut c,1,0x4005),0);
 for budget in [13,12,4]{
   c.pc=0x4004;c.safe_ticks=budget;
   c.af.bytes_mut().a=255;c.bc.word=0x010f;
   c.control.stop_or_step=0;cartridge::TIMED=0;
   assert_eq!(cartridge::extra_rom(&raw mut c,1,0x4004),1);
   let a=c.af.bytes().a;
   let bc=c.bc.word;
   let actual=(c.pc,a,bc,c.safe_ticks,cartridge::TIMED);
   assert_eq!(actual,match budget{13=>(0x4007,1,0x110,1,0),12=>(0x4007,1,0x110,4,4),_=>(0x4005,0,0x10f,4,4)});
 }
 // EI must force the timed boundary even with room in the window.
 c.control.stop_or_step=0;c.safe_ticks=80;c.pc=80;cartridge::TIMED=0;
 assert_eq!(cartridge::extra_rom(&raw mut c,0,80),1);
 assert_eq!((c.pc,c.ime_pending,c.safe_ticks,cartridge::TIMED),(81,1,80,4));
 c.control.stop_or_step=0;c.pc=0x4004;cartridge::TIMED=0;
 let entered=cartridge::extra_rom(&raw mut c,1,0x4004);
 assert_eq!((entered,c.pc,c.safe_ticks,cartridge::TIMED),if cartridge::LEAF{(0,0x4004,80,0)}else{(1,0x4005,80,4)});
 c.ime_pending=0;
 for pc in [64,65]{
   c.pc=pc;c.safe_ticks=100;c.sp=0xdffe;c.f_h=0;c.control.stop_or_step=0;
   assert_eq!(cartridge::extra_rom(&raw mut c,0,pc.into()),1);
   assert_eq!((c.pc,c.sp,c.safe_ticks,c.f_h),(3,0xe000,if pc==64{80}else{84},u8::from(pc==64)));
 }
 c.pc=256;c.safe_ticks=193;c.bc.word=0;c.de.word=0;
 assert_eq!(cartridge::extra_rom(&raw mut c,0,256),1);
 assert_eq!((c.pc,c.safe_ticks,c.bc.word,c.de.word),(304,1,257,256));
 c.pc=320;c.safe_ticks=80;
 assert_eq!(cartridge::extra_rom(&raw mut c,0,320),1);
 assert_eq!((c.pc,c.safe_ticks),if cartridge::LINK{(320,48)}else{(323,64)});
 for (pc,target,cost) in [(544u16,552,16u32),(560,568,20)] {
   for initial in [0u8,255] {
     c.pc=pc;c.safe_ticks=cost+1;c.bc.bytes_mut().b=initial;
     c.control.stop_or_step=0;cartridge::TIMED=0;
     assert_eq!(cartridge::extra_rom(&raw mut c,0,pc.into()),1);
     assert_eq!((c.pc,c.safe_ticks,c.bc.bytes().b,cartridge::TIMED),
                (target,1,initial.wrapping_add(1),0));
   }
   c.pc=pc;c.safe_ticks=4;c.control.stop_or_step=0;cartridge::TIMED=0;
   assert_eq!(cartridge::extra_rom(&raw mut c,0,pc.into()),1);
   assert_eq!((c.pc,c.safe_ticks,cartridge::TIMED),(pc+1,4,4));
 }
 for (pc,taken,next,cost) in [(512u16,520,515,16u32),(528,536,532,20)] {
   for (initial,expected,refund) in [(0u8,taken,0u32),(255,next,4)] {
     c.pc=pc;c.safe_ticks=cost+1;c.bc.bytes_mut().b=initial;
     c.control.stop_or_step=0;cartridge::TIMED=0;
     assert_eq!(cartridge::extra_rom(&raw mut c,0,pc.into()),1);
     assert_eq!((c.pc,c.safe_ticks,c.bc.bytes().b,cartridge::TIMED),
                (expected,1+refund,initial.wrapping_add(1),0));
   }
   // A short event window must stop before the branch.
   c.pc=pc;c.safe_ticks=4;c.control.stop_or_step=0;cartridge::TIMED=0;
   assert_eq!(cartridge::extra_rom(&raw mut c,0,pc.into()),1);
   assert_eq!((c.pc,c.safe_ticks,cartridge::TIMED),(pc+1,4,4));
 }
 for (bank,pc,a) in [(1u8,0x4000u16,7u8),(2,0x40c3,9),(1,0x4000,7),(1,0x4000,7)] {
   c.pc=pc;c.rom_bank_low=bank;c.safe_ticks=200;c.control.stop_or_step=0;
   assert_eq!(cartridge::extra_rom(&raw mut c,bank.into(),pc.into()),1);
   assert_eq!((c.pc,c.af.bytes().a),(pc+2,a));
 }
 let mut io=[0u8;128];c.io=io.as_mut_ptr();
 for budget in [13,12,9] {
   c.pc=0x600;c.hl.word=0xdfff;c.bc.word=0x0200;c.safe_ticks=budget;
   mem[8191]=254;c.control.stop_or_step=0;cartridge::TIMED=0;
   assert_eq!(cartridge::extra_rom(&raw mut c,0,0x600),1);
   assert_eq!(c.hl.word,0xe000);
   assert_eq!((c.pc,c.af.bytes().a,c.safe_ticks,cartridge::TIMED),match budget {
     13=>(0x602,0,1,0),12=>(0x602,0,4,4),_=>(0x602,0,1,4)
   });
 }
 // The fixture intercepts the scalar RMW write tick in other modes.
 if cartridge::FUSED {
   // A non-default bank must fall back to the mapped read.
   c.pc=0x600;c.hl.word=0xd000;c.safe_ticks=13;c.wram_bank=2;
   mem[4096]=20;mem[8192]=40;c.control.stop_or_step=0;cartridge::TIMED=0;
   assert_eq!(cartridge::extra_rom(&raw mut c,0,0x600),1);
   assert_eq!((c.pc,c.af.bytes().a,c.hl.word,c.safe_ticks),(0x602,42,0xd001,1));
   c.wram_bank=1;
   c.pc=0x610;c.hl.word=0xc000;c.safe_ticks=17;c.f_c=1;c.af.bytes_mut().a=1;
   mem[0]=255;c.control.stop_or_step=0;cartridge::TIMED=0;
   assert_eq!(cartridge::extra_rom(&raw mut c,0,0x610),1);
   assert_eq!((c.pc,mem[0],c.af.bytes().a,c.safe_ticks,cartridge::TIMED),(0x612,0,4,1,0));
 }
 // Enter each hot block directly, then follow both exits.
 for pc in (768u16..800).step_by(2) {
   for z in [0,1] {
     c.pc=pc;c.f_z=z;c.safe_ticks=200;c.control.stop_or_step=0;
     assert_eq!(cartridge::extra_rom(&raw mut c,0,pc.into()),1);
     assert_eq!((c.pc,c.safe_ticks),(800,200-if z==0 {12} else {4*u32::from(800-pc)}));
   }
 }
 c.halt_bug=1;
 assert_eq!(cartridge::extra_rom(&raw mut c,0,0),0);
 s3_cpu.owner=core::ptr::null_mut();
}
"#;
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
