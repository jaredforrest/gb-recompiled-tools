// The fixture runs in a separate process because the runtime owns a global
// CPU window. No references into these buffers survive a guest operation.
pub unsafe fn check_bus() {
    let mut c: GBContext = core::mem::zeroed();
    let mut io = [0u8; 129];
    let mut ram = [0u8; 32768];
    let mut high = [0u8; 127];
    let mut video = [0u8; 16384];
    let mut rom = [0u8; 32768];
    c.io = io.as_mut_ptr();
    c.wram = ram.as_mut_ptr();
    c.hram = high.as_mut_ptr();
    c.vram = video.as_mut_ptr();
    rom[0] = 0x5a;
    c.rom = rom.as_mut_ptr();
    c.rom_size = rom.len();
    c.config.model = GB_MODEL_DMG;
    let ctx = &raw mut c;

    for bank in 1..=7 {
        c.wram_bank = bank;
        gb_write16(ctx, 0xcfff, 0x1200 | u16::from(bank));
        assert_eq!(ram[0xfff], bank);
        assert_eq!(ram[usize::from(bank) * 4096], 0x12);
        assert_eq!(gb_read16(ctx, 0xefff), 0x1200 | u16::from(bank));
        gb_write8(ctx, 0xfdff, bank);
        assert_eq!(gb_read8(ctx, 0xddff), bank);
    }
    gb_write16(ctx, 0xfffe, 0x1234);
    assert_eq!((high[126], io[128]), (0x34, 0x12));
    assert_eq!(gb_read16(ctx, 0xffff), 0x5a12);
    gb_write16(ctx, 0xffff, 0x0001);
    assert_eq!(io[128], 1);
    assert_eq!(gb_read8(ctx, 0xfea0), 0xff);

    // DMG OAM DMA takes the source bus only after the startup grace period.
    gb_write8(ctx, 0xc123, 77);
    gb_write8(ctx, 0xff46, 0xc1);
    assert_eq!(gbrt_cycles_until_next_event(ctx), 5);
    assert_eq!(gb_read8(ctx, 0xc123), 77);
    gb_tick(ctx, 4);
    assert_eq!(gbrt_cycles_until_next_event(ctx), 1);
    assert_eq!(gb_read8(ctx, 0xc123), 255);
    gb_write8(ctx, 0xc123, 90);
    assert_eq!(ram[0x123], 77);
    gb_write8(ctx, 0xff80, 91);
    assert_eq!(gb_read8(ctx, 0xff80), 91);
    c.dma = core::mem::zeroed();
    c.div_counter = 14;
    io[TAC] = 5;
    assert_eq!(gbrt_cycles_until_next_event(ctx), 2);
    c.tima_reload_pending = 4;
    assert_eq!(gbrt_cycles_until_next_event(ctx), 1);
    c.tima_reload_pending = 0;
    io[TAC] = 0;
    c.ime = 1;
    io[15] = 1;
    assert_eq!(gbrt_cycles_until_next_event(ctx), 0);
    io[15] = 0;
    c.cycles = u32::MAX - 2;
    c.last_sync_cycles = c.cycles;
    c.run_cycle_budget = 4;
    c.run_cycle_budget_start = c.cycles;
    gbrt_timed_bus_write8(ctx, 0xff04, 0, 3);
    assert_eq!((c.cycles, c.last_sync_cycles, c.div_counter), (1, 1, 1));
    assert_eq!(c.control.bytes.stopped, 1);

    // An HRAM read may remain inside a CPU window. Reading DIV must commit
    // exactly the elapsed part, including the carry to the high byte.
    c.run_cycle_budget = 0;
    c.control.bytes.stopped = 0;
    c.div_counter = 255;
    s3_cpu.owner = ctx;
    s3_cpu.span = 8;
    c.safe_ticks = 8;
    gb_tick(ctx, 1);
    assert_eq!(gb_read8(ctx, 0xff80), 91);
    assert_eq!((c.cycles, c.safe_ticks), (1, 7));
    assert_eq!(gb_read8(ctx, 0xff04), 1);
    assert_eq!((c.cycles, c.safe_ticks, c.div_counter), (2, 0, 256));
    s3_leave(ctx);
    assert_eq!(c.cycles, 2);

    // Odd double-speed ticks carry half a system cycle into the next call.
    c.config.model = GB_MODEL_CGB;
    c.cgb_double_speed = 1;
    gb_tick(ctx, 3);
    assert_eq!(
        (c.cycles, c.cgb_system_cycle_remainder, c.div_counter),
        (3, 1, 259)
    );
    gb_tick(ctx, 1);
    assert_eq!(
        (c.cycles, c.cgb_system_cycle_remainder, c.div_counter),
        (4, 0, 260)
    );
    c.cgb_double_speed = 0;

    // HDMA stalls advance devices once even when synchronization recurses.
    c.hdma.cpu_stall_cycles = 12;
    gb_sync(ctx);
    assert_eq!((c.cycles, c.last_sync_cycles, c.div_counter), (16, 16, 272));
    assert_eq!((c.hdma.cpu_stall_cycles, c.hdma.processing_stall), (0, 0));
    c.div_counter = 253;
    assert_eq!(gbrt_timed_bus_read8(ctx, 0xff04, 3), 1);
    assert_eq!(c.div_counter, 257);

    // A sample deadline must consume the deferred cycles exactly once.
    c.config.model = GB_MODEL_DMG;
    let mut apu: crate::audio::GBAudio = core::mem::zeroed();
    apu.nr52 = 0x80;
    c.apu = (&raw mut apu).cast();
    gb_tick(ctx, 95);
    assert_eq!(
        (c.audio_pending_cpu_cycles, c.audio_cycles_until_event),
        (95, 1)
    );
    assert_eq!(apu.sample_phase, 0);
    gb_tick(ctx, 1);
    assert_eq!(
        (c.audio_pending_cpu_cycles, apu.sample_phase),
        (0, 96 * 44100 - 4194304)
    );
    gb_tick(ctx, 5);
    gb_read8(ctx, 0xff26);
    assert_eq!(
        (c.audio_pending_cpu_cycles, apu.sample_phase),
        (0, 101 * 44100 - 4194304)
    );

    // The last dot of a VBlank line must take the full PPU path.
    let mut p: GBPPU = core::mem::zeroed();
    p.lcdc = 0x80;
    p.mode = PPU_MODE_VBLANK;
    p.visible_mode = PPU_MODE_VBLANK as u8;
    p.scanline = 145;
    p.ly = 145;
    p.mode_cycles = 450;
    c.ppu = (&raw mut p).cast();
    assert_eq!(gbrt_cycles_until_next_event(ctx), 6);
    gb_tick(ctx, 5);
    assert_eq!((p.mode_cycles, p.scanline), (455, 145));
    gb_tick(ctx, 1);
    assert_eq!((p.mode_cycles, p.scanline), (0, 146));
}
