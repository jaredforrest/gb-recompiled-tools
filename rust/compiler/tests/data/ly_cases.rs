// Sweep instruction-aligned entry dots across one DMG line. The CPU samples
// LY on the last read machine cycle of LDH, before CP L and JR NZ.
unsafe fn check_ly_loops() {
    let mut strips: [[crate::ppu::Strip; 12]; 12] = core::mem::zeroed();
    let saved = crate::ppu::strip_mem;
    for (i, block) in strips.iter_mut().enumerate() {
        crate::ppu::strip_mem[i] = block.as_mut_ptr().cast();
    }
    for start in (0..456u32).step_by(4) {
        for budget in [29u32, 57, 457] {
            check_ly_budget(start, budget);
        }
    }
    crate::ppu::strip_mem = saved;
}
unsafe fn check_ly_budget(start: u32, budget: u32) {
    let run = |mode: PollMode| {
        let mut c: GBContext = core::mem::zeroed();
        let mut p: GBPPU = core::mem::zeroed();
        let mut rom = [0u8; 32768];
        rom[0x200..0x205].copy_from_slice(&[0xf0, 0x44, 0xbd, 0x20, 0xfb]);
        let mut video = [0u8; 16384];
        let mut io = [0u8; 129];
        let mut oam = [0u8; 160];
        let ctx = &raw mut c;
        let lcd = &raw mut p;
        c.rom = rom.as_mut_ptr();
        c.rom_size = rom.len();
        c.vram = video.as_mut_ptr();
        c.io = io.as_mut_ptr();
        c.oam = oam.as_mut_ptr();
        c.config.model = GB_MODEL_DMG;
        c.pc = 0x200;
        c.hl.word = 4;
        c.ppu = lcd.cast();
        crate::ppu::ppu_reset(lcd, ctx);
        p.lcdc = 0x91;
        p.ly = 0;
        p.scanline = 0;
        p.mode = PPU_MODE_OAM;
        p.mode_cycles = 0;
        p.lcd_startup_phase = 0;
        io[0x40] = p.lcdc;
        advance_poll(ctx, mode, lcd, start);
        (
            c.cycles,
            c.pc,
            c.af.bytes().a,
            c.f_z,
            c.f_n,
            c.f_h,
            c.f_c,
            p.scanline,
            p.ly,
            p.mode,
            p.mode_cycles,
        )
    };
    let fast = run(PollMode::Native { budget });
    assert_eq!(fast.0, (budget - 1) / 28 * 28);
    assert_eq!(
        u32::from(fast.2),
        // The DMG PPU model advances LY one dot before the line ends.
        (start + fast.0 - 17 + 1) / 456,
        "LY sample {start} {budget}"
    );
    if fast.0 > 0 {
        let slow = run(PollMode::Scalar { span: fast.0 });
        assert_eq!(fast, slow, "LY start {start}, budget {budget}");
    }
}
enum PollMode {
    Native { budget: u32 },
    Scalar { span: u32 },
}
unsafe fn advance_poll(ctx: *mut GBContext, mode: PollMode, lcd: *mut GBPPU, start: u32) {
    for _ in 0..start {
        crate::ppu::ppu_tick(lcd, ctx, 1);
    }
    match mode {
        PollMode::Native { budget } => {
            (*ctx).run_cycle_budget = budget;
            s3_poll_ly(ctx);
            assert!((*ctx).cycles < budget && (*ctx).cycles % 28 == 0);
        }
        PollMode::Scalar { span } => {
            for _ in 0..span / 28 * 3 {
                gb_debug_step(ctx, GB_EXECUTION_INTERPRETER);
            }
        }
    }
} // One repeat can consume complete periods only after a matching snapshot.
  // Changing even the last byte in either RAM region must cancel it.
unsafe fn check_repeat_window() {
    for change in 0..10 {
        let mut cpu: GBContext = core::mem::zeroed();
        let mut low = [0u8; 8192];
        let mut high = [0u8; 127];
        cpu.wram = low.as_mut_ptr();
        cpu.hram = high.as_mut_ptr();
        cpu.wram_bank = 1;
        cpu.pc = 0x4020;
        cpu.rom_bank = 1;
        cpu.rom_bank_low = 1;
        let ctx = &raw mut cpu;
        repeat_stage = 0;
        s3_cpu.owner = ctx;
        s3_cpu.vram_safe = false;
        s3_cpu.span = 16384;
        cpu.safe_ticks = 16384;
        try_fixed_point(ctx);
        assert!(s3_take(ctx, 64));
        try_fixed_point(ctx);
        assert!(s3_take(ctx, 64));
        match change {
            0 => {}
            1 => cpu.f_h = 1,
            2 => cpu.ime_pending = 1,
            3 => cpu.rom_bank_low = 65,
            4 => cpu.pc += 1,
            5 => high[126] = 1,
            6 => low[8191] = 1,
            7 => cpu.dma.pending = 1,
            8 => s3_cpu.vram_safe = true,
            9 => cpu.sp = 0xdffe,
            _ => unreachable!(),
        }
        try_fixed_point(ctx);
        assert_eq!(
            cpu.safe_ticks,
            if change == 0 { 64 } else { 16256 },
            "repeat change {change}"
        );
        s3_cpu.owner = core::ptr::null_mut();
        s3_cpu.vram_safe = false;
        s3_cpu.span = 0;
        repeat_stage = 0;
    }
}
