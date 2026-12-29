unsafe fn check_scanlines() {
    let mut bytes = vec![0u8; 1 << 20];
    bytes[0x147] = 0x13;
    bytes[0x148] = 5;
    bytes[0x149] = 3;
    bytes[800..808].copy_from_slice(&[0xe0, 0x47, 0xe0, 0x43, 0xf0, 0x41, 0xf0, 0x44]);
    cartridge::rom_data = bytes.as_ptr();
    let cpu = gb_context_create(cartridge::cart_default_config());
    assert!(!cpu.is_null());
    cartridge::cart_init(cpu);
    // Post-boot DMG execution reaches visible scanlines during this test.
    let mut strips: [[crate::ppu::Strip; 12]; 12] = core::mem::zeroed();
    for (i, block) in strips.iter_mut().enumerate() {
        crate::ppu::strip_mem[i] = block.as_mut_ptr().cast();
    }
    for ticks in [0, 48, 49, 200] {
        (*cpu).pc = 0;
        (*cpu).sp = 0xe000;
        (*cpu).bc.word = 0xabcd;
        (*cpu).f_z = 0;
        let before = (*cpu).cycles;
        s3_cpu.owner = cpu;
        s3_cpu.span = ticks;
        (*cpu).safe_ticks = ticks;
        assert_eq!(cartridge::extra_rom(cpu, 0, 0), 1);
        s3_leave(cpu);
        assert_eq!(
            (
                (*cpu).pc,
                (*cpu).cycles.wrapping_sub(before),
                (*cpu).sp,
                *(*cpu).hram.add(16),
                (*cpu).de.word
            ),
            (10, 60, 0xe000, 3, 0xabcd)
        );
    }
    compare_scanlines(cpu);
    gb_context_destroy(cpu);
    crate::ppu::strip_mem = [core::ptr::null_mut(); 12];
}
unsafe fn run_scanline(cpu: *mut GBContext, compiled: bool) {
    if compiled {
        s3_cpu.owner = cpu;
        s3_cpu.span = s3_window(cpu);
        (*cpu).safe_ticks = s3_cpu.span;
        for _ in 0..4 {
            let pc = (*cpu).pc;
            if pc == 808 {
                break;
            }
            assert_eq!(cartridge::extra_rom(cpu, 0, u32::from(pc)), 1);
        }
        s3_leave(cpu);
    } else {
        for _ in 0..4 {
            gb_debug_step(cpu, GB_EXECUTION_INTERPRETER);
        }
    }
}
unsafe fn compare_scanlines(cpu: *mut GBContext) {
    // Compare the actual emitted page and the interpreter across an entire
    // line, including the deferred CPU window and scanline boundary.
    for phase in (0..456).step_by(4) {
        let mut expected = None;
        for compiled in [false, true] {
            gb_context_reset(cpu, true);
            gb_write8(cpu, 0xff40, 0);
            gb_write8(cpu, 0xff47, 0xe4);
            for line in 0..8 {
                gb_write8(cpu, 0x8000 + 2 * line, 0x55);
                gb_write8(cpu, 0x8001 + 2 * line, 0x33);
            }
            gb_write8(cpu, 0xff40, 0x91);
            gb_tick(cpu, 456 + phase);
            (*cpu).pc = 800;
            (*cpu).af.bytes_mut().a = 0x1b;
            let before = (*cpu).cycles;
            run_scanline(cpu, compiled);
            assert_eq!(((*cpu).pc, (*cpu).cycles.wrapping_sub(before)), (808, 48));
            let ly = (*cpu).af.bytes().a;
            gb_tick(cpu, 456 - phase);
            gb_sync(cpu);
            let p = &*(*cpu).ppu.cast::<GBPPU>();
            let state = (
                ly,
                p.ly,
                p.mode,
                p.mode_cycles,
                p.bgp,
                p.scx,
                p.framebuffer[160..480].to_vec(),
            );
            if let Some(reference) = &expected {
                assert_eq!(reference, &state, "phase {phase}");
            } else {
                expected = Some(state);
            }
        }
    }
}
