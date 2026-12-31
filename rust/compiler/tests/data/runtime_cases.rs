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
    check_dispatch(ctx);
    check_halt(ctx);
    check_stack(ctx);
    check_halt_events(ctx);
    check_rtc_wire();
    check_dispatch_limits(ctx);
}
unsafe fn check_dispatch(ctx: *mut GBContext) {
    let tracking = gbrt_dispatch_fallback_tracking_enabled;
    gbrt_dispatch_fallback_tracking_enabled = true;
    (*ctx).pc = 0x200;
    assert_eq!(gb_debug_step(ctx, super::state::GB_EXECUTION_GENERATED), 8);
    assert_eq!(
        (
            (*ctx).pc,
            (*ctx).af.bytes().a,
            (*ctx).control.bytes.single_step_mode
        ),
        (0x202, 0x42, 0)
    );
    assert_eq!(
        (
            (*ctx).used_dispatch_fallback,
            (*ctx).frame_dispatch_fallbacks,
            (*ctx).total_dispatch_fallbacks
        ),
        (1, 1, 1)
    );
    assert_eq!(gb_debug_step(ctx, GB_EXECUTION_INTERPRETER), 4);
    assert_eq!(((*ctx).bc.bytes().b, (*ctx).used_dispatch_fallback), (1, 0));
    assert_eq!((*ctx).total_interpreter_cycles, 12);
    gb_reset_frame(ctx);
    assert_eq!(
        (
            (*ctx).frame_dispatch_fallbacks,
            (*ctx).total_dispatch_fallbacks
        ),
        (0, 1)
    );
    gbrt_dispatch_fallback_tracking_enabled = tracking;
    // Changing RAM between visits must immediately change the decoded operation.
    for pc in [0xc010, 0xff90] {
        (*ctx).bc.word = 0x7f00;
        for (op, expected) in [(0x04, 128), (0x05, 127)] {
            gb_write8(ctx, pc, op);
            (*ctx).pc = pc;
            assert_eq!(gb_debug_step(ctx, super::state::GB_EXECUTION_GENERATED), 4);
            assert_eq!(((*ctx).bc.bytes().b, (*ctx).pc), (expected, pc + 1));
        }
    }
}
unsafe fn check_halt(ctx: *mut GBContext) {
    // A bounded HALT restores its caller's budget even across cycle wrap.
    (*ctx).halted = 1;
    (*ctx).cycles = u32::MAX - 3;
    (*ctx).last_sync_cycles = (*ctx).cycles;
    (*ctx).run_cycle_budget = 700;
    (*ctx).run_cycle_budget_start = 18;
    assert_eq!(gb_run_cycles(ctx, 12), 12);
    assert_eq!(
        (
            (*ctx).cycles,
            (*ctx).run_cycle_budget,
            (*ctx).run_cycle_budget_start
        ),
        (8, 700, 18)
    );
    (*ctx).run_cycle_budget = 0;
    (*ctx).pc = 0x202;
    *(*ctx).io.add(15) = 1;
    *(*ctx).io.add(128) = 1;
    assert_eq!(gb_debug_step(ctx, GB_EXECUTION_INTERPRETER), 4);
    assert_eq!(((*ctx).halted, (*ctx).pc), (0, 0x203));
    *(*ctx).io.add(15) = 0;
    *(*ctx).io.add(128) = 0;
}
unsafe fn check_stack(ctx: *mut GBContext) {
    // Both the direct WRAM path and bus path must preserve stack byte order.
    for reserved in [false, true] {
        (*ctx).sp = 0xc100;
        let start = (*ctx).cycles;
        if reserved {
            s3_cpu.owner = ctx;
            s3_cpu.span = 64;
            (*ctx).safe_ticks = 64;
        }
        gbrt_timed_push16(ctx, 0x1234);
        assert_eq!(
            core::slice::from_raw_parts((*ctx).wram.add(0xfe), 2),
            &[0x34, 0x12]
        );
        assert_eq!(gbrt_timed_pop16(ctx), 0x1234);
        if reserved {
            assert_eq!((*ctx).cycles, start);
            s3_leave(ctx);
        }
        assert_eq!(((*ctx).sp, (*ctx).cycles - start), (0xc100, 28));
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
            (*ctx).sp = sp;
            gb_ld_hl_sp_n(ctx, imm as i8);
            assert_eq!(((*ctx).sp, (*ctx).hl.word), (sp, result));
            assert_eq!([(*ctx).f_z, (*ctx).f_n, (*ctx).f_h, (*ctx).f_c], flags);
            gb_add_sp(ctx, imm as i8);
            assert_eq!((*ctx).sp, result);
            assert_eq!([(*ctx).f_z, (*ctx).f_n, (*ctx).f_h, (*ctx).f_c], flags);
        }
    }
}
unsafe fn check_halt_events(ctx: *mut GBContext) {
    let mut p: GBPPU = core::mem::zeroed();
    (*ctx).ppu = (&raw mut p).cast();
    (*ctx).last_sync_cycles = (*ctx).cycles;
    *(*ctx).io.add(0x40) = 0x80;
    let start = (*ctx).cycles;
    p.scanline = 12;
    assert_eq!(gb_halt_fast_forward_cycles(ctx, start, 913), 912);
    *(*ctx).io.add(7) = 4;
    assert_eq!(gb_halt_fast_forward_cycles(ctx, start, 913), 4);
    *(*ctx).io.add(7) = 0;
    *(*ctx).io.add(128) = 2;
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
    (*ctx).ppu = core::ptr::null_mut();
}
unsafe fn check_dispatch_limits(ctx: *mut GBContext) {
    // A full diagnostics table must still accept hits on an existing site.
    (*ctx).dispatch_fallback_site_count = 0;
    let reason = super::state::GB_DISPATCH_FALLBACK_PAGE_NOT_COMPILED;
    for addr in 0..256 {
        let site = gbrt_find_or_allocate_dispatch_fallback_site(ctx, 0, addr, reason, 1);
        assert!(!site.is_null());
        assert_eq!((*site).addr, addr);
    }
    let dropped = (*ctx).dispatch_fallback_sites_dropped;
    assert!(gbrt_find_or_allocate_dispatch_fallback_site(ctx, 0, 256, reason, 1).is_null());
    assert!(!gbrt_find_or_allocate_dispatch_fallback_site(ctx, 0, 255, reason, 1).is_null());
    assert_eq!((*ctx).dispatch_fallback_sites_dropped, dropped + 1);

    (*ctx).pc = 0x202;
    gb_stop(ctx);
    assert_eq!((*ctx).stop_mode_active, 1);
    *(*ctx).io.add(15) = 1;
    *(*ctx).io.add(128) = 1;
    assert_eq!(gb_debug_step(ctx, GB_EXECUTION_INTERPRETER), 4);
    assert_eq!(((*ctx).stop_mode_active, (*ctx).pc), (0, 0x203));
}
