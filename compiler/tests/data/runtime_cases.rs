// Synthetic memory only. The generated fixture has no compiled entry at 0x200.
pub unsafe fn check_runtime() {
    check_dmg_handoff();
    let mut cpu: GBContext = core::mem::zeroed();
    let mut rom = [0u8; 32768];
    let mut ram = [0u8; 8192];
    let mut high = [0u8; 127];
    let mut io = [0u8; 129];
    cpu.rom = rom.as_mut_ptr();
    cpu.rom_size = rom.len();
    cpu.io = io.as_mut_ptr();
    cpu.wram = ram.as_mut_ptr();
    cpu.wram_bank = 1;
    cpu.hram = high.as_mut_ptr();
    cpu.config.model = GB_MODEL_DMG;
    let ctx = &raw mut cpu;
    rom[0x200..0x203].copy_from_slice(&[0x3e, 0x42, 0x04]);
    let tracking = gbrt_dispatch_fallback_tracking_enabled;
    gbrt_dispatch_fallback_tracking_enabled = true;
    cpu.pc = 0x200;
    assert_eq!(gb_debug_step(ctx, GB_EXECUTION_GENERATED), 8);
    assert_eq!(
        (cpu.pc, cpu.af.bytes().a, cpu.control.bytes.single_step_mode),
        (0x202, 0x42, 0)
    );
    assert_eq!(
        (
            cpu.used_dispatch_fallback,
            cpu.frame_dispatch_fallbacks,
            cpu.total_dispatch_fallbacks
        ),
        (1, 1, 1)
    );
    assert_eq!(gb_debug_step(ctx, GB_EXECUTION_INTERPRETER), 4);
    assert_eq!((cpu.bc.bytes().b, cpu.used_dispatch_fallback), (1, 0));
    assert_eq!(cpu.total_interpreter_cycles, 12);
    gb_reset_frame(ctx);
    assert_eq!(
        (cpu.frame_dispatch_fallbacks, cpu.total_dispatch_fallbacks),
        (0, 1)
    );
    gbrt_dispatch_fallback_tracking_enabled = tracking;
    // Changing RAM between visits must immediately change the decoded operation.
    for pc in [0xc010, 0xff90] {
        cpu.bc.word = 0x7f00;
        for (op, expected) in [(0x04, 128), (0x05, 127)] {
            gb_write8(ctx, pc, op);
            cpu.pc = pc;
            assert_eq!(gb_debug_step(ctx, GB_EXECUTION_GENERATED), 4);
            assert_eq!((cpu.bc.bytes().b, cpu.pc), (expected, pc + 1));
        }
    }
    // A bounded HALT restores its caller's budget even across cycle wrap.
    cpu.halted = 1;
    cpu.cycles = u32::MAX - 3;
    cpu.last_sync_cycles = cpu.cycles;
    cpu.run_cycle_budget = 700;
    cpu.run_cycle_budget_start = 18;
    assert_eq!(gb_run_cycles(ctx, 12), 12);
    assert_eq!(
        (cpu.cycles, cpu.run_cycle_budget, cpu.run_cycle_budget_start),
        (8, 700, 18)
    );
    cpu.run_cycle_budget = 0;
    cpu.pc = 0x202;
    io[15] = 1;
    io[128] = 1;
    assert_eq!(gb_debug_step(ctx, GB_EXECUTION_INTERPRETER), 4);
    assert_eq!((cpu.halted, cpu.pc), (0, 0x203));
    io[15] = 0;
    io[128] = 0;
    // Both the direct WRAM path and bus path must preserve stack byte order.
    for reserved in [false, true] {
        cpu.sp = 0xc100;
        let start = cpu.cycles;
        if reserved {
            s3_cpu.owner = ctx;
            s3_cpu.span = 64;
            cpu.safe_ticks = 64;
        }
        gbrt_timed_push16(ctx, 0x1234);
        assert_eq!(&ram[0xfe..0x100], &[0x34, 0x12]);
        assert_eq!(gbrt_timed_pop16(ctx), 0x1234);
        if reserved {
            assert_eq!(cpu.cycles, start);
            s3_leave(ctx);
        }
        assert_eq!((cpu.sp, cpu.cycles - start), (0xc100, 28));
    }
    // All low-byte carry and borrow boundaries, with the upper byte near wrap.
    for lo in 0..=255u16 {
        for imm in 0..=255u8 {
            let sp = 0xff00 | lo;
            let result = sp.wrapping_add_signed(i16::from(imm as i8));
            let flags = [
                0,
                0,
                u8::from((lo ^ u16::from(imm) ^ result) & 16 != 0),
                u8::from(lo + u16::from(imm) > 255),
            ];
            cpu.sp = sp;
            gb_ld_hl_sp_n(ctx, imm as i8);
            assert_eq!((cpu.sp, cpu.hl.word), (sp, result));
            assert_eq!([cpu.f_z, cpu.f_n, cpu.f_h, cpu.f_c], flags);
            gb_add_sp(ctx, imm as i8);
            assert_eq!(cpu.sp, result);
            assert_eq!([cpu.f_z, cpu.f_n, cpu.f_h, cpu.f_c], flags);
        }
    }
    let mut p: GBPPU = core::mem::zeroed();
    cpu.ppu = (&raw mut p).cast();
    cpu.last_sync_cycles = cpu.cycles;
    io[0x40] = 0x80;
    let start = cpu.cycles;
    p.scanline = 12;
    assert_eq!(gb_halt_fast_forward_cycles(ctx, start, 913), 912);
    io[7] = 4;
    assert_eq!(gb_halt_fast_forward_cycles(ctx, start, 913), 4);
    io[7] = 0;
    io[128] = 2;
    for (mode, line, dot, expected) in [
        (PPU_MODE_OAM, 12, 4, 76),
        (PPU_MODE_VBLANK, 153, 0, 4),
        (PPU_MODE_VBLANK, 153, 4, 452),
    ] {
        p.mode = mode;
        p.scanline = line;
        p.mode_cycles = dot;
        assert_eq!(gb_halt_fast_forward_cycles(ctx, start, 0), expected);
    }
    for mode in 0..=3 {
        for visible in 0..=3 {
            p.mode = mode;
            p.visible_mode = visible;
            assert_eq!(
                gb_ppu_blocks_cpu_oam_read(ctx),
                mode == 2 || visible == 2 || visible == 3
            );
            assert_eq!(
                gb_ppu_blocks_cpu_oam_write(ctx),
                visible == 3 || (mode == 2 && visible == 2)
            );
            assert_eq!(gb_ppu_blocks_cpu_vram_read(ctx), mode == 3 || visible == 3);
        }
    }
    let mut rtc: GBRTCPersistedState = core::mem::zeroed();
    rtc.saved_unix_time = 0x123456789abcdef0;
    rtc.cycle_remainder = 123;
    rtc.s = 33;
    let mut wire = [0xaau8; 41];
    let data = wire.as_mut_ptr().add(1);
    gbrt_encode_rtc_persistence(data, &raw const rtc);
    assert_eq!(&wire[..9], &[0xaa, 0x43, 0x54, 0x52, 0x47, 2, 0, 0, 0]);
    assert_eq!(&wire[9..17], &rtc.saved_unix_time.to_le_bytes());
    let mut version = 0;
    for v in [1, 2, 3] {
        wire[5] = v;
        let mut decoded = core::mem::zeroed();
        let success = gbrt_decode_rtc_persistence(data, &raw mut decoded, &raw mut version);
        assert_eq!(success, v < 3);
        if success {
            assert_eq!(version, u32::from(v));
            assert_eq!(
                (decoded.saved_unix_time, decoded.cycle_remainder, decoded.s),
                (rtc.saved_unix_time, 123, 33)
            );
        }
    }
    // A full diagnostics table must still accept hits on an existing site.
    cpu.dispatch_fallback_site_count = 0;
    let reason = GB_DISPATCH_FALLBACK_PAGE_NOT_COMPILED;
    for addr in 0..256 {
        let site = gbrt_find_or_allocate_dispatch_fallback_site(ctx, 0, addr, reason, 1);
        assert!(!site.is_null());
        assert_eq!((*site).addr, addr);
    }
    let dropped = cpu.dispatch_fallback_sites_dropped;
    assert!(gbrt_find_or_allocate_dispatch_fallback_site(ctx, 0, 256, reason, 1).is_null());
    assert!(!gbrt_find_or_allocate_dispatch_fallback_site(ctx, 0, 255, reason, 1).is_null());
    assert_eq!(cpu.dispatch_fallback_sites_dropped, dropped + 1);
    cpu.ppu = core::ptr::null_mut();
    cpu.pc = 0x202;
    gb_stop(ctx);
    assert_eq!(cpu.stop_mode_active, 1);
    io[15] = 1;
    io[128] = 1;
    assert_eq!(gb_debug_step(ctx, GB_EXECUTION_INTERPRETER), 4);
    assert_eq!((cpu.stop_mode_active, cpu.pc), (0, 0x203));
}

unsafe fn check_dmg_handoff() {
    let c = gb_context_create(cartridge::cart_default_config());
    assert!(!c.is_null());
    let rom = [0u8; 32768];
    assert!(gb_context_load_rom(c, rom.as_ptr(), rom.len()));
    gb_context_reset(c, true);
    assert_eq!(gb_read8(c, 0xff26), 0xf1);
    assert_eq!(gb_read8(c, 0xff44), 0);
    let p = (*c).ppu.cast::<GBPPU>();
    assert_eq!(((*p).scanline, (*p).mode_cycles), (153, 452));
    assert_eq!(((*c).cycles, (*c).div_counter), (0, 0xabcc));
    for addr in [0xff03, 0xff08, 0xff0e, 0xff4c, 0xff68, 0xff7f] {
        gb_write8(c, addr, 0);
        assert_eq!(gb_read8(c, addr), 255);
    }
    for value in 0..8 {
        gb_write8(c, 0xff07, value);
        assert_eq!(gb_read8(c, 0xff07), value | 0xf8);
    }
    gb_context_destroy(c);
}
