// Run complete taken iterations as ordinary instructions and as one native batch.
// The expected T cycles are fixed independently of both implementations.
pub unsafe fn check_loops() {
    check_row_loops();
    check_repeat_window();
    check_ly_loops();
    let loops: &[(&[u8], u32)] = &[
        (&[0x2a, 0x12, 0x13, 0x0d, 0x20, 0xfa], 40),
        (&[0x2a, 0x12, 0x13, 0x0b, 0x79, 0xb0, 0x20, 0xf8], 52),
        (&[0x22, 0x0d, 0x20, 0xfc], 24),
        (&[0x2a, 0xfe, 0xff, 0x20, 0xfb], 28),
        (&[0x1a, 0x13, 0x22, 0x0d, 0x20, 0xfa], 40),
        (&[0xaf, 0x22, 0x0b, 0x78, 0xb1, 0x20, 0xf9], 40),
        (&[0xbd, 0xc8, 0x70, 0x19, 0x18, 0xfa], 40),
        (&[0x2a, 0xfe, 0xff, 0x28, 0x04, 0xb8, 0x2a, 0x20, 0xf7], 48),
        (
            &[
                0xc5, 0x1a, 0x22, 0x13, 0x1a, 0x77, 0x13, 1, 4, 0, 9, 0xc1, 0x0d, 0x20, 0xf1,
            ],
            112,
        ),
        (
            &[
                0x1a, 0x1b, 0x32, 0x0a, 0x0b, 0x32, 0x1a, 0x1b, 0x32, 0x0a, 0x0b, 0x32, 0xf0, 0x82,
                0x3d, 0xe0, 0x82, 0x20, 0xed,
            ],
            136,
        ),
    ];
    let mut rom = vec![0u8; 1 << 20];
    rom[0x147] = 0x13;
    for (id, &(body, period)) in loops.iter().enumerate() {
        rom[0x200..0x200 + body.len()].copy_from_slice(body);
        for count in [0u8, 1, 2, 16, 17, 255] {
            for gap in [0, 1, 2, 127] {
                for budget in [period, period + 1, 2 * period, 4 * period + 1] {
                    let steps = ((budget - 1) / period).min(u32::from(count.saturating_sub(1)));
                    let mut run = |fast: bool| {
                        let mut c: GBContext = core::mem::zeroed();
                        let ctx = &raw mut c;
                        let mut ram = [0u8; 8192];
                        for (i, x) in ram.iter_mut().enumerate() {
                            *x = (i % 121) as u8;
                        }
                        let mut high = [0u8; 127];
                        let mut io = [0u8; 129];
                        c.rom = rom.as_mut_ptr();
                        c.rom_size = rom.len();
                        c.mbc_type = 0x13;
                        c.io = io.as_mut_ptr();
                        c.wram = ram.as_mut_ptr();
                        c.hram = high.as_mut_ptr();
                        c.wram_bank = 1;
                        c.config.model = GB_MODEL_DMG;
                        c.pc = 0x200;
                        c.sp = 0xdffe;
                        c.af.bytes_mut().a = 0xde;
                        c.hl.word = 0xc200;
                        c.de.word = 0xc200 + gap;
                        c.bc.word = 0x9200 | u16::from(count);
                        if id == 1 || id == 5 {
                            c.bc.word = u16::from(count);
                        }
                        if id == 6 {
                            c.de.word = 0x101;
                        }
                        if id == 9 {
                            c.bc.word = 0xc400;
                            high[2] = count;
                        }
                        c.f_c = 1;
                        let iterations =
                            if matches!(id, 3 | 6 | 7) || count == 0 && matches!(id, 2 | 8) {
                                (budget - 1) / period
                            } else {
                                steps
                            };
                        if fast {
                            s3_cpu.owner = ctx;
                            s3_cpu.span = budget;
                            c.safe_ticks = budget;
                            match id {
                                0 => gb_loop_copy8(ctx),
                                1 => gb_loop_copy16(ctx),
                                2 => bulk_fill(ctx),
                                3 => bulk_find(ctx, 255),
                                4 => global_transfer(ctx, 0, 0),
                                5 => global_transfer(ctx, 1, 0),
                                6 => gb_loop_stride(ctx),
                                7 => s3_scan_pairs(ctx),
                                8 => bulk_strided(ctx, 2, 4),
                                9 => global_transfer(ctx, 2, 2),
                                _ => unreachable!(),
                            }
                            assert_eq!(
                                budget - c.safe_ticks,
                                period * iterations,
                                "native loop {id}"
                            );
                            s3_cpu.owner = core::ptr::null_mut();
                            s3_cpu.span = 0;
                        } else {
                            for _ in 0..iterations {
                                for _ in 0..20 {
                                    gb_debug_step(ctx, GB_EXECUTION_INTERPRETER);
                                    if c.pc == 0x200 {
                                        break;
                                    }
                                }
                                assert_eq!(c.pc, 0x200);
                            }
                            assert_eq!(c.cycles, period * iterations, "scalar loop {id}");
                        }
                        (
                            [c.af.word, c.bc.word, c.de.word, c.hl.word, c.sp, c.pc],
                            [c.f_z, c.f_n, c.f_h, c.f_c],
                            ram,
                            high,
                        )
                    };
                    let slow = run(false);
                    let fast = run(true);
                    assert_eq!(
                        slow.0, fast.0,
                        "registers loop {id}, count {count}, gap {gap}"
                    );
                    assert_eq!(slow.1, fast.1, "flags loop {id}");
                    assert!(
                        slow.2 == fast.2 && slow.3 == fast.3,
                        "memory loop {id}, gap {gap}"
                    );
                }
            }
        }
    }
}

// POP DE, store E and D through HL, advance to the next row, DEC B, JR NZ.
// Include carry into H, the final untaken branch, and rejected page crossings.
unsafe fn check_row_loops() {
    for copies in [1u32, 2] {
        for adjust in [0u32, 1, 32, 255] {
            for low in [0u16, 0x7f, 0xfc, 0xfe, 0xff] {
                for rows in [1u8, 2, 16] {
                    let width = 2 * copies;
                    let fits = u32::from(low) + width <= 256;
                    let mut rom = [0u8; 32768];
                    let mut code = vec![0xd1];
                    for op in [0x73, 0x72] {
                        for _ in 0..copies {
                            code.extend([op, 0x2c]);
                        }
                    }
                    code.pop();
                    if adjust == 0 {
                        code.push(0x23);
                    } else {
                        code.extend([0x3e, adjust as u8, 0x85, 0x6f, 0x30, 1, 0x24]);
                    }
                    code.extend([5, 0x20]);
                    code.push(0u8.wrapping_sub(code.len() as u8 + 1));
                    rom[0x200..0x200 + code.len()].copy_from_slice(&code);
                    let cost = 12 + width * 12 - 4
                        + if adjust == 0 { 8 } else { 28 }
                        + 4
                        + if rows == 1 { 8 } else { 12 };
                    let mut run = |fast: bool| {
                        let mut c: GBContext = core::mem::zeroed();
                        let ctx = &raw mut c;
                        let mut ram = [0u8; 8192];
                        let mut video = [0u8; 8192];
                        let mut io = [0u8; 129];
                        ram[..2].copy_from_slice(&[0xa5, 0x71]);
                        c.rom = rom.as_mut_ptr();
                        c.rom_size = rom.len();
                        c.wram = ram.as_mut_ptr();
                        c.vram = video.as_mut_ptr();
                        c.io = io.as_mut_ptr();
                        c.config.model = GB_MODEL_DMG;
                        c.wram_bank = 1;
                        c.pc = 0x200;
                        c.sp = 0xc000;
                        c.hl.word = 0x8000 + low;
                        c.bc.bytes_mut().b = rows;
                        c.f_c = 1;
                        if fast {
                            s3_cpu.owner = ctx;
                            s3_cpu.vram_safe = true;
                            c.safe_ticks = cost + 1;
                            s3_cpu.span = c.safe_ticks;
                            let exited = sys_rows(ctx, 1, copies, adjust);
                            assert_eq!(exited, i32::from(fits && rows == 1));
                            assert_eq!(c.safe_ticks, if fits { 1 } else { cost + 1 });
                            if exited != 0 {
                                c.pc += code.len() as u16;
                            }
                            s3_cpu.owner = core::ptr::null_mut();
                            s3_cpu.vram_safe = false;
                            s3_cpu.span = 0;
                        } else if fits {
                            for _ in 0..20 {
                                gb_debug_step(ctx, GB_EXECUTION_INTERPRETER);
                                if c.pc == 0x200 || c.pc == 0x200 + code.len() as u16 {
                                    break;
                                }
                            }
                            assert_eq!(c.cycles, cost);
                        }
                        (
                            [c.af.word, c.bc.word, c.de.word, c.hl.word, c.sp, c.pc],
                            [c.f_z, c.f_n, c.f_h, c.f_c],
                            video,
                        )
                    };
                    let expected = run(false);
                    let actual = run(true);
                    assert_eq!(expected.0, actual.0, "row registers {adjust} {low}");
                    assert_eq!(expected.1, actual.1, "row flags {adjust} {low}");
                    assert!(expected.2 == actual.2);
                }
            }
        }
    }
}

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
            let run = |fast: bool, span: u32| {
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
                for _ in 0..start {
                    crate::ppu::ppu_tick(lcd, ctx, 1);
                }
                if fast {
                    c.run_cycle_budget = budget;
                    s3_poll_ly(ctx);
                    assert!(c.cycles < budget && c.cycles % 28 == 0);
                } else {
                    for _ in 0..span / 28 * 3 {
                        gb_debug_step(ctx, GB_EXECUTION_INTERPRETER);
                    }
                }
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
            let fast = run(true, 0);
            assert_eq!(fast.0, (budget - 1) / 28 * 28);
            assert_eq!(
                u32::from(fast.2),
                // The DMG PPU model advances LY one dot before the line ends.
                (start + fast.0 - 17 + 1) / 456,
                "LY sample {start} {budget}"
            );
            if fast.0 > 0 {
                let slow = run(false, fast.0);
                assert_eq!(fast, slow, "LY start {start}, budget {budget}");
            }
        }
    }
    crate::ppu::strip_mem = saved;
}

// One repeat can consume complete periods only after a matching snapshot.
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
