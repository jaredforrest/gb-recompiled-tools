// Executed against the production guest modules, without a cartridge asset.
pub unsafe fn check_interrupts() {
    for ime in 0..=1 {
        for flags in 0..32u8 {
            for enabled in 0..32u8 {
                let mut c: GBContext = core::mem::zeroed();
                let mut io = [0u8; 129];
                let mut high = [0u8; 127];
                io[15] = flags;
                io[128] = enabled;
                c.io = io.as_mut_ptr();
                c.hram = high.as_mut_ptr();
                c.config.model = GB_MODEL_DMG;
                c.ime = ime;
                c.pc = 0x1234;
                c.sp = 0xfffe;
                c.halted = 1;
                gb_handle_interrupts(&raw mut c);
                let pending = flags & enabled;
                if ime == 0 || pending == 0 {
                    assert_eq!(
                        (c.cycles, c.pc, c.sp, c.ime, c.halted, io[15]),
                        (0, 0x1234, 0xfffe, ime, 1, flags)
                    );
                } else {
                    let index = pending.trailing_zeros();
                    assert_eq!(
                        (c.cycles, c.pc, c.sp, c.ime, c.halted, io[15]),
                        (
                            20,
                            0x40 + 8 * index as u16,
                            0xfffc,
                            0,
                            0,
                            flags & !(1 << index)
                        )
                    );
                    assert_eq!(&high[124..126], &[0x34, 0x12]);
                }
            }
        }
    }
    // Writing IE with the high byte can cancel entry. A low byte written
    // to IF cannot replace the request already sampled for this entry.
    for (sp, pc, target, final_flags) in [(0, 0x0034, 0, 1), (0xff11, 0x1204, 0x40, 4)] {
        let mut c: GBContext = core::mem::zeroed();
        let mut io = [0u8; 129];
        let mut high = [0u8; 127];
        c.io = io.as_mut_ptr();
        c.hram = high.as_mut_ptr();
        c.config.model = GB_MODEL_DMG;
        io[15] = 1;
        io[128] = 1;
        c.ime = 1;
        c.pc = pc;
        c.sp = sp;
        gb_handle_interrupts(&raw mut c);
        assert_eq!((c.cycles, c.pc, io[15]), (20, target, final_flags));
    }
}

// Compare the contiguous WRAM path with the byte-at-a-time path at every
// cycle, including the eight-cycle startup delay and final partial byte.
pub unsafe fn check_dma() {
    let mut ram = [0u8; 8192];
    for (i, b) in ram.iter_mut().enumerate() {
        *b = (i as u8).wrapping_add((i >> 8) as u8);
    }
    for bank in [1, 2] {
        let mut c: GBContext = core::mem::zeroed();
        let mut io = [0u8; 129];
        let mut oam = [0xffu8; 160];
        c.config.model = GB_MODEL_DMG;
        c.wram_bank = bank;
        c.wram = ram.as_mut_ptr();
        c.io = io.as_mut_ptr();
        c.oam = oam.as_mut_ptr();
        let ctx = &raw mut c;
        for cycles in 0..=649u32 {
            c.dma = core::mem::zeroed();
            oam.fill(255);
            gb_write8(ctx, 0xff46, 0xc0);
            gb_dma_tick(ctx, cycles);
            let elapsed = cycles.saturating_sub(5).min(640);
            let count = if cycles < 5 { 0 } else { (1 + elapsed as usize / 4).min(160) };
            assert_eq!(
                (c.dma.progress as usize, c.dma.cycles_remaining),
                (count, 640 - elapsed as u16)
            );
            assert_eq!(c.dma.active != 0, (5..645).contains(&cycles));
            assert_eq!(c.dma.pending != 0, cycles < 5);
            assert_eq!(&oam[..count], &ram[..count]);
            assert!(oam[count..].iter().all(|&b| b == 255));
        }
        gb_write8(ctx, 0xff46, 0xc0);
        gb_dma_tick(ctx, 12);
        gb_write8(ctx, 0xff46, 0xc1);
        gb_dma_tick(ctx, 4);
        assert_eq!((c.dma.progress, c.dma.active_source_high), (2, 0xc0));
        gb_dma_tick(ctx, 1);
        assert_eq!((c.dma.progress, c.dma.active_source_high), (1, 0xc1));
        gb_dma_tick(ctx, 640);
        assert_eq!(&oam[..], &ram[256..416]);
    }
    for double in [0, 1] {
        let mut c: GBContext = core::mem::zeroed();
        let mut io = [0u8; 129];
        let mut video = [0u8; 16384];
        c.config.model = GB_MODEL_CGB;
        c.cgb_double_speed = double;
        c.wram = ram.as_mut_ptr();
        c.vram = video.as_mut_ptr();
        c.io = io.as_mut_ptr();
        let ctx = &raw mut c;
        io[0x51..=0x54].copy_from_slice(&[0xc0, 0x0f, 0, 0x0f]);
        gb_hdma_start(ctx, 0x81);
        assert_eq!(io[0x55], 1);
        c.halted = 1;
        gbrt_hdma_hblank(ctx);
        assert_eq!(c.hdma.cpu_stall_cycles, 0);
        c.halted = 0;
        gbrt_hdma_hblank(ctx);
        assert_eq!(c.hdma.cpu_stall_cycles, 32 << double);
        assert_eq!(&video[..16], &ram[..16]);
        gb_sync(ctx);
        assert_eq!(c.cycles, 32);
        gb_hdma_start(ctx, 0);
        assert_eq!(io[0x55], 0x80);
        gb_hdma_start(ctx, 0);
        assert_eq!(io[0x55], 0xff);
        assert_eq!(&video[..32], &ram[..32]);
        assert_eq!(c.cycles, 64);
    }
}

// No ROM reads are needed for bank resolution. Vary logical capacities,
// including non-power-of-two sizes and the 1 MiB MBC3 specialization.
pub unsafe fn check_banks() {
    let mut c: GBContext = core::mem::zeroed();
    c.config.model = GB_MODEL_DMG;
    let ctx = &raw mut c;
    for banks in [2usize, 64, 72, 128, 512] {
        c.rom_size = banks * 0x4000;
        for low in 0..=255u8 {
            for upper in 0..4u8 {
                c.rom_bank_low = low;
                c.rom_bank_upper = upper;
                for (kind, bank) in [
                    (0, 1),
                    (8, 1),
                    (9, 1),
                    (5, u16::from((low & 15).max(1))),
                    (6, u16::from((low & 15).max(1))),
                    (0x0f, u16::from((low & 127).max(1))),
                    (0x13, u16::from((low & 127).max(1))),
                    (0x19, u16::from_be_bytes([upper & 1, low])),
                    (0x1e, u16::from_be_bytes([upper & 1, low])),
                ] {
                    c.mbc_type = kind;
                    assert_eq!(gb_resolve_rom_bank(ctx, 0x3fff), 0);
                    assert_eq!(gb_resolve_rom_bank(ctx, 0x4000), bank % banks as u16);
                    let mut offset = 0;
                    assert!(gb_resolve_rom_offset(ctx, 0x7fff, &mut offset));
                    assert_eq!(offset, (usize::from(bank) % banks) * 0x4000 + 0x3fff);
                    assert!(!gb_resolve_rom_offset(ctx, 0x8000, &mut offset));
                }
                c.mbc_type = 3;
                for multi in 0..=1 {
                    c.mbc1_multicart = multi;
                    let stride = 32 >> multi;
                    let high = upper * stride;
                    let selected = high + ((low & 31).max(1) % stride);
                    for mode in 0..=1 {
                        c.mbc_mode = mode;
                        assert_eq!(
                            gb_resolve_rom_bank(ctx, 0),
                            u16::from(high * mode) % banks as u16
                        );
                        assert_eq!(
                            gb_resolve_rom_bank(ctx, 0x4000),
                            u16::from(selected) % banks as u16
                        );
                    }
                }
            }
        }
    }
    c.mbc1_multicart = 0;
    c.mbc_mode = 0;
    gb_write8(ctx, 0x4000, 3);
    gb_write8(ctx, 0x6000, 1);
    gb_write8(ctx, 0x2000, 0);
    assert_eq!((c.ram_bank, c.rom_bank), (3, 97));
    c.mbc_type = 5;
    gb_write8(ctx, 0x0000, 0x0a);
    gb_write8(ctx, 0x2100, 0xff);
    assert_eq!((c.ram_enabled, c.rom_bank), (1, 15));
    c.mbc_type = 0x10;
    c.rtc.s = 37;
    gb_write8(ctx, 0x4000, 8);
    gb_write8(ctx, 0x6000, 0);
    gb_write8(ctx, 0x6000, 1);
    c.rtc.s = 38;
    assert_eq!(gb_read8(ctx, 0xa000), 37);
    gb_write8(ctx, 0x4000, 2);
    assert_eq!((c.rtc_mode, c.ram_bank), (0, 2));
    c.mbc_type = 0x1b;
    gb_write8(ctx, 0x2000, 0x42);
    gb_write8(ctx, 0x3000, 1);
    assert_eq!(c.rom_bank, 0x142);
}

pub unsafe fn check_bus_contention() {
    let mut c: GBContext = core::mem::zeroed();
    let ctx = &raw mut c;
    let mut io = [0u8; 129];
    c.io = io.as_mut_ptr();
    c.config.model = GB_MODEL_DMG;
    for ime in [0, 1] {
        for pending in [0, 1] {
            c.ime = ime;
            io[15] = pending;
            io[128] = 1;
            let cycles = c.cycles;
            gbrt_execute_halt(ctx, 0x1234, 4);
            let bug = ime == 0 && pending != 0;
            assert_eq!(
                (c.pc, c.cycles, c.halt_bug, c.halted),
                (0x1234, cycles + 4, u8::from(bug), u8::from(!bug))
            );
        }
    }
    c.dma.active = 1;
    // Classify CPU addresses independently by source bus. DMG shares
    // the cartridge and WRAM bus, CGB separates them.
    for model in [GB_MODEL_DMG, GB_MODEL_CGB] {
        c.config.model = model;
        for page in [0x40, 0x80, 0xa0, 0xc0] {
            c.dma.active_source_high = page;
            for addr in 0..=u16::MAX {
                let blocked = match addr {
                    0xff00..=0xffff => false,
                    0xfe00..=0xfeff => model == GB_MODEL_DMG,
                    0x8000..=0x9fff => page == 0x80,
                    _ if model == GB_MODEL_DMG => page != 0x80,
                    0xc000..=0xfdff => page == 0xc0,
                    _ => page == 0x40 || page == 0xa0,
                };
                assert_eq!(
                    gb_oam_dma_blocks_cpu_addr(ctx, addr),
                    blocked,
                    "model {model} page {page:x} addr {addr:x}"
                );
            }
        }
    }
}
