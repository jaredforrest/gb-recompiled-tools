//! Run the generated page in the actual runtime with a synthetic ROM.
//! At safe_ticks == cost the group must use individual timed operations.
use gb_static::{pages, Site};
use std::{env, fs, path::Path, process::Command};

#[test]
fn fused_and_scalar_paths_agree() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let dir = env::temp_dir().join(format!("gb-pages-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let mut rom = vec![0; 1 << 20];
    // LD A,3 / LDH ($90),A / PUSH BC / POP DE / JR NZ,+2 / LD A,5
    rom[..11].copy_from_slice(&[0x3e, 3, 0xe0, 0x90, 0xc5, 0xd1, 0x20, 2, 0x3e, 5, 0]);
    // Banked code must stop immediately after remapping its own window.
    rom[16384..16391].copy_from_slice(&[0x3e, 2, 0xea, 0, 0x20, 0x3e, 9]);
    // Paired fixed-bank calls. The indirect form restores the saved
    // bank via BC and must preserve flags set by the callee.
    rom[100..120].copy_from_slice(&[
        0xf0, 0x83, 0xf5, 0x3e, 0x43, 0xe0, 0x83, 0xea, 0, 0x20, 0xcd, 0, 0x42, 0xf1, 0xe0, 0x83,
        0xea, 0, 0x20, 0xc9,
    ]);
    rom[130..152].copy_from_slice(&[
        0xf0, 0x83, 0xf5, 0x78, 0xe0, 0x83, 0xea, 0, 0x20, 1, 144, 0, 0xc5, 0xe9, 0xc1, 0x78, 0xe0,
        0x83, 0xea, 0, 0x20, 0xc9,
    ]);
    // A backward edge straddles the 512-byte page boundary.
    rom[510..514].copy_from_slice(&[0x05, 0x00, 0x20, 0xfc]);
    rom[600..603].copy_from_slice(&[0xc4, 0x6c, 0x02]);
    rom[620..623].copy_from_slice(&[0x3e, 7, 0xc9]);
    rom[700..712].copy_from_slice(&[
        0x21, 0xfc, 0xdf, 0xaf, 0xb6, 0x23, 0xb6, 0x23, 0x23, 0xb6, 0x20, 0xf4,
    ]);
    // A palette or fine-scroll write and both LCD status reads.
    rom[800..808].copy_from_slice(&[0xe0, 0x47, 0xe0, 0x43, 0xf0, 0x41, 0xf0, 0x44]);
    // Isolate each memory opcode so both the short and timed paths
    // can be checked at the exact instruction budget.
    let mut operations = vec![[0x34, 0], [0x35, 0], [0x36, 0xa5]];
    operations.extend((0x46..=0xfe).step_by(8).map(|cb| [0xcb, cb]));
    let mut entries = Vec::new();
    for (index, op) in operations.iter().enumerate() {
        let pc = 900 + 4 * index;
        rom[pc..pc + 2].copy_from_slice(op);
        entries.push(pc as u16);
    }
    let graph = [
        800, 802, 804, 806, 510, 511, 512, 600, 620, 622, 700, 100, 113, 130, 144, 0, 2, 4, 5, 6,
        8, 0x4000, 0x4002, 0x4005,
    ]
    .into_iter()
    .chain(entries)
    .map(|pc| {
        let s = Site { bank: pc >> 14, pc };
        (s, s.decode(&rom).unwrap())
    })
    .collect();
    let (body, n) = pages::generate(&rom, &graph);
    assert_eq!(n, 24 + operations.len());
    for entry in fs::read_dir(root.join("src/guest")).unwrap() {
        let e = entry.unwrap();
        if e.path().extension().is_some_and(|s| s == "rs") {
            fs::copy(e.path(), dir.join(e.file_name())).unwrap();
        }
    }
    let mut module = fs::read_to_string(dir.join("gbrt.rs")).unwrap();
    module.push_str("\n#[path=\"cartridge.rs\"] mod cartridge;\n");
    module.push_str(&format!(
        "const OPERATIONS: [[u8;2];{}] = {operations:?};\n",
        operations.len()
    ));
    module.push_str(r#"
pub unsafe fn check(){
    let mut memory=[0u8;8192];
    let mut high=[0u8;127];
    let mut c:GBContext=core::mem::zeroed();
    c.wram=memory.as_mut_ptr();c.hram=high.as_mut_ptr();c.wram_bank=1;
    c.rom_size=1<<20;c.mbc_type=0x13;
    s3_cpu.owner=&raw mut c;
    for z in [0,1]{
        c.sp=0xe000;c.f_z=z;c.safe_ticks=200;c.bc.word=0xabcd;
        assert_eq!(cartridge::extra_rom(&raw mut c,0,0),1);
        assert_eq!((c.pc,c.safe_ticks,c.sp,high[16],c.de.word),(10,if z==0{140}else{136},0xe000,3,0xabcd));
        assert_eq!(c.af.bytes().a,if z==0{3}else{5});
        assert_eq!(&memory[8190..],&[0xcd,0xab]);
    }
    for (entry,ret,cost,pop) in [(100,113,88,56),(130,144,92,60)]{
        c.sp=0xdffe;c.safe_ticks=200;c.f_z=1;c.f_n=0;c.f_h=1;c.f_c=0;
        c.bc.word=0x4300;c.hl.word=0x4200;
        high[3]=2;memory[8190..].copy_from_slice(&[0xab,0x12]);
        assert_eq!(cartridge::extra_rom(&raw mut c,0,entry),1);
        assert_eq!((c.pc,c.safe_ticks,c.sp,high[3],c.rom_bank,c.rom_bank_low),(0x4200,200-cost,0xdffa,0x43,3,0x43));
        assert_eq!(&memory[8186..8190],&[ret as u8,0,0xa0,2]);
        c.sp+=2;c.f_z=0;
        assert_eq!(cartridge::extra_rom(&raw mut c,0,ret),1);
        assert_eq!((c.pc,c.safe_ticks,c.sp,high[3],c.rom_bank,c.f_z),(0x12ab,200-cost-pop,0xe000,2,2,u8::from(entry==100)));
    }
    c.bc.word=0x0301;c.safe_ticks=200;
    assert_eq!(cartridge::extra_rom(&raw mut c,0,510),1);
    assert_eq!((c.pc,c.safe_ticks,c.bc.word),(514,144,1));
    c.f_z=0;c.bc.word=0x0101;
    assert_eq!(cartridge::extra_rom(&raw mut c,0,512),1);
    assert_eq!((c.pc,c.safe_ticks,c.bc.word),(514,116,1));
    for z in [0,1]{
        c.f_z=z;c.safe_ticks=200;c.sp=0xe000;c.af.bytes_mut().a=0;
        assert_eq!(cartridge::extra_rom(&raw mut c,0,600),1);
        assert_eq!((c.pc,c.safe_ticks,c.sp,c.af.bytes().a),
                    (603,if z==0{152}else{188},0xe000,if z==0{7}else{0}));
    }
    // Polling cannot cross the next event or the pending EI barrier.
    memory[8188..].copy_from_slice(&[4,2,0xff,1]);
    for (budget,pending,remaining) in [(76,0,76),(77,0,1),(153,0,1),(153,1,153)] {
        c.safe_ticks=budget;c.ime_pending=pending;c.af.bytes_mut().a=0;
        assert!(!cartridge::poll_bytes(&raw mut c,8188));
        assert_eq!(c.safe_ticks,remaining);
        assert_eq!(c.af.bytes().a,if remaining==budget{0}else{7});
    }
    c.ime_pending=0;
    memory[8188..].fill(0);
    c.safe_ticks=73;
    assert_eq!(cartridge::extra_rom(&raw mut c,0,700),1);
    assert_eq!((c.pc,c.safe_ticks,c.f_z,c.hl.word),(712,1,1,0xdfff));
    c.safe_ticks=200;
    c.rom_bank_low=1;
    assert_eq!(cartridge::extra_rom(&raw mut c,1,0x4000),1);
    assert_eq!((c.pc,c.rom_bank,c.af.bytes().a),(0x4005,2,2));
    assert_eq!(cartridge::extra_rom(&raw mut c,1,0x4100),0);
    s3_cpu.owner=core::ptr::null_mut();
    let mut bytes=vec![0u8;1<<20];
    bytes[0x147]=0x13;
    bytes[0x148]=5;
    bytes[0x149]=3;
    bytes[800..808].copy_from_slice(&[0xe0,0x47,0xe0,0x43,0xf0,0x41,0xf0,0x44]);
    for (index,op) in OPERATIONS.iter().enumerate(){
        let pc=900+index*4;
        bytes[pc..pc+2].copy_from_slice(op);
    }
    cartridge::rom_data=bytes.as_ptr();
    let cpu=gb_context_create(cartridge::cart_default_config());
    assert!(!cpu.is_null());
    cartridge::cart_init(cpu);
    // Post-boot DMG execution reaches visible scanlines during this test.
    let mut strips:[[crate::ppu::Strip;12];12]=core::mem::zeroed();
    for (i,block) in strips.iter_mut().enumerate(){crate::ppu::strip_mem[i]=block.as_mut_ptr().cast();}
    for ticks in [0,48,49,200]{
        (*cpu).pc=0;
        (*cpu).sp=0xe000;
        (*cpu).bc.word=0xabcd;
        (*cpu).f_z=0;
        let before=(*cpu).cycles;
        s3_cpu.owner=cpu;
        s3_cpu.span=ticks;
        (*cpu).safe_ticks=ticks;
        assert_eq!(cartridge::extra_rom(cpu,0,0),1);
        s3_leave(cpu);
        assert_eq!(((*cpu).pc,(*cpu).cycles.wrapping_sub(before),(*cpu).sp,*(*cpu).hram.add(16),(*cpu).de.word),(10,60,0xe000,3,0xabcd));
    }
    // Compare the actual emitted page and the interpreter across an entire
    // line, including the deferred CPU window and scanline boundary.
    for phase in (0..456).step_by(4) {
        let mut expected=None;
        for compiled in [false,true] {
            gb_context_reset(cpu,true);
            gb_write8(cpu,0xff40,0);
            gb_write8(cpu,0xff47,0xe4);
            for line in 0..8 {
                gb_write8(cpu,0x8000+2*line,0x55);
                gb_write8(cpu,0x8001+2*line,0x33);
            }
            gb_write8(cpu,0xff40,0x91);
            gb_tick(cpu,456+phase);
            (*cpu).pc=800;
            (*cpu).af.bytes_mut().a=0x1b;
            let before=(*cpu).cycles;
            if compiled {
                s3_cpu.owner=cpu;
                s3_cpu.span=s3_window(cpu);
                (*cpu).safe_ticks=s3_cpu.span;
                for _ in 0..4 {
                    let pc=(*cpu).pc;
                    if pc==808 {break;}
                    assert_eq!(cartridge::extra_rom(cpu,0,u32::from(pc)),1);
                }
                s3_leave(cpu);
            } else {
                for _ in 0..4 {gb_debug_step(cpu,GB_EXECUTION_INTERPRETER);}
            }
            assert_eq!(((*cpu).pc,(*cpu).cycles.wrapping_sub(before)),(808,48));
            let ly=(*cpu).af.bytes().a;
            gb_tick(cpu,456-phase);
            gb_sync(cpu);
            let p=&*(*cpu).ppu.cast::<GBPPU>();
            let state=(ly,p.ly,p.mode,p.mode_cycles,p.bgp,p.scx,p.framebuffer[160..480].to_vec());
            if let Some(reference)=&expected {assert_eq!(reference,&state,"phase {phase}");}
            else {expected=Some(state);}
        }
    }
    check_memory_ops(cpu);
    gb_context_destroy(cpu);
    crate::ppu::strip_mem=[core::ptr::null_mut();12];
}
"#);
    module.push_str(include_str!("data/memory_ops.rs"));
    fs::write(dir.join("gbrt.rs"), module).unwrap();
    fs::write(
        dir.join("cartridge.rs"),
        include_str!("../src/cartridge.rs.in")
            .replace("ROM_BYTES", "1048576")
            .replace("unsafe fn poll_bytes(", "pub(super) unsafe fn poll_bytes(")
            + &body,
    )
    .unwrap();
    let fixture = fs::read_to_string(dir.join("mod.rs")).unwrap()
        + r#"
#[no_mangle] static mut g_joypad_buttons:u8=255;
#[no_mangle] static mut g_joypad_dpad:u8=255;
#[no_mangle] extern "C" fn game_audio_submit(_:*const i16,_:usize){}
#[no_mangle] extern "C" fn gbrt_port_detach(_:*mut u8){}
fn main(){unsafe{gbrt::check()}}
"#;
    fs::write(dir.join("fixture.rs"), fixture).unwrap();
    let status = Command::new(env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
        .current_dir(&dir)
        .args(["--edition=2021", "fixture.rs"])
        .status()
        .unwrap();
    let ok = status.success()
        && Command::new(dir.join("fixture"))
            .status()
            .unwrap()
            .success();
    fs::remove_dir_all(dir).unwrap();
    assert!(ok);
}
