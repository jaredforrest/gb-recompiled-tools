//! Run generated instructions against a recording bus. No desktop runtime,
//! game bytes or ESP-IDF installation are needed.
use gb_static::{emit, Site};
use std::{env, fs, process::Command};

#[test]
fn emitted_timing_and_bank_guards() {
    let mut bytes = vec![0; 3 * 16384];
    bytes[16384..16391].copy_from_slice(&[0x3e, 7, 0xea, 0, 0x20, 0x3e, 8]);
    bytes[32768..32775].copy_from_slice(&[0x3e, 9, 0x20, 0xfc, 0, 0x3e, 11]);
    let sites = [(1, 0), (1, 2), (1, 5), (2, 0), (2, 2), (2, 5)].map(|(bank, offset)| {
        Site {
            bank,
            pc: 0x4000 + offset,
        }
        .decode(&bytes)
        .unwrap()
    });
    let (code, count) = emit(sites);
    assert_eq!(count, 6);
    let dir = env::temp_dir().join(format!("gb-static-execute-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let fixture = FIXTURE;
    fs::write(dir.join("fixture.rs"), code + fixture).unwrap();
    let compiled = Command::new(env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
        .current_dir(&dir)
        .args(["--edition=2021", "fixture.rs"])
        .status()
        .unwrap();
    let ok = compiled.success()
        && Command::new(dir.join("fixture"))
            .status()
            .unwrap()
            .success();
    fs::remove_dir_all(dir).unwrap();
    assert!(ok);
}

const FIXTURE: &str = r#"
#[derive(Default)]
struct Registers{a:u8}
#[derive(Default)]
struct Af{bytes:Registers}
impl Af{ fn bytes_mut(&mut self)->&mut Registers{&mut self.bytes} fn bytes(&self)->&Registers{&self.bytes} }
#[derive(Default)]
pub struct GBContext{
    af:Af, pc:u16, safe_ticks:u32, halted:u8, f_z:u8,
    bank:u16, elapsed:u32, writes:Vec<(u32,u16,u8)>,
}
fn gb_stop_or_step(_:*mut GBContext)->bool{false}
unsafe fn gb_resolve_rom_bank(c:*mut GBContext,_:u16)->u16{(*c).bank}
unsafe fn gb_tick(c:*mut GBContext,t:u32){
    (*c).elapsed+=t;
    (*c).safe_ticks=(*c).safe_ticks.saturating_sub(t);
}
unsafe fn gbrt_timed_bus_write8(c:*mut GBContext,addr:u16,v:u8,t:u8){
    gb_tick(c,t.into());
    gb_write8(c,addr,v);
    gb_tick(c,1);
}
unsafe fn gb_write8(c:*mut GBContext,addr:u16,v:u8){
    (*c).writes.push(((*c).elapsed,addr,v));
    (*c).bank=2;
}
unsafe fn gbrt_timed_jump(c:*mut GBContext,to:u16,t:u8){
    gb_tick(c,t as u32);
    (*c).pc=to;
}
fn main(){unsafe{
    let mut cpu=GBContext{bank:1,safe_ticks:100,..Default::default()};
    assert_eq!(extra_rom(&mut cpu,1,0x4000),1);
    assert_eq!(cpu.writes,vec![(23,0x2000,7)]);
    assert_eq!((cpu.pc,cpu.elapsed,cpu.af.bytes().a),(0x4005,24,7));
    assert_eq!(extra_rom(&mut cpu,2,0x4005),1);
    assert_eq!(cpu.af.bytes().a,11);
    assert_eq!(extra_rom(&mut cpu,2,0x4000),1);
    assert_eq!((cpu.pc,cpu.elapsed),(0x4000,52));
    cpu.f_z=1;
    assert_eq!(extra_rom(&mut cpu,2,0x4002),1);
    assert_eq!((cpu.pc,cpu.elapsed),(0x4004,60));
    cpu.safe_ticks=8;
    assert_eq!(extra_rom(&mut cpu,2,0x4000),1);
    assert_eq!((cpu.pc,cpu.elapsed),(0x4002,68));
    assert_eq!(extra_rom(&mut cpu,2,0x4100),0);
    assert_eq!(cpu.elapsed,68);
}}
"#;
