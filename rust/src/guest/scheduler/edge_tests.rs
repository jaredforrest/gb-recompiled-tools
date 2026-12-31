use super::*;

#[test]
fn halt_polls_at_first_possible_hblank_or_earlier_deadline() {
    let _guard = super::super::ppu::tile_tests::VIDEO.lock().unwrap();
    // SAFETY: Both PPU and IO pointers stay live under VIDEO through the final interrupt poll.
    unsafe {
        let mut c: GBContext = core::mem::zeroed();
        let mut p: GBPPU = core::mem::zeroed();
        let mut io = [0u8; 129];
        c.io = io.as_mut_ptr();
        c.ppu = (&raw mut p).cast();
        c.config.model = GB_MODEL_DMG;
        io[0x80] = 2;
        io[0x40] = 0x91;
        p.lcdc = 0x91;
        p.stat = 8;
        p.hblank_length = 204;
        for (mode, length, line) in [(PPU_MODE_OAM, 80, 0), (PPU_MODE_HBLANK, 204, 204)] {
            p.mode = mode;
            for dot in 0..length {
                p.mode_cycles = dot;
                for scroll in 0..8 {
                    p.scx = scroll;
                    let edge = line + 252 + u32::from(scroll) - dot;
                    let wait = gb_halt_fast_forward_cycles(&raw mut c, 0, 0);
                    assert!((edge..edge + 4).contains(&wait));
                    assert_eq!(wait % 4, 0);
                    assert_eq!(gb_halt_fast_forward_cycles(&raw mut c, 0, 17), 16);
                }
            }
        }
        p.scanline = 143;
        assert!(halt_to_hblank(&raw mut c, &raw const p).is_none());
        p.scanline = 0;
        p.stat |= 0x40;
        assert!(halt_to_hblank(&raw mut c, &raw const p).is_none());
        p.stat = 8;
        io[7] = 4;
        assert_eq!(gb_halt_fast_forward_cycles(&raw mut c, 0, 0), 4);
    }
}

#[test]
fn native_interrupt_matches_ordered_entry() {
    let _guard = super::super::ppu::tile_tests::VIDEO.lock().unwrap();
    for flags in 1..32 {
        for enable in 1..32 {
            if flags & enable == 0 {
                continue;
            }
            // SAFETY: Each run owns the CPU, PPU, IO and WRAM stack backing until interrupt entry completes.
            let run = |step| unsafe {
                let mut c: GBContext = core::mem::zeroed();
                let mut p: GBPPU = core::mem::zeroed();
                let mut io = [0u8; 129];
                let mut ram = [0u8; 8192];
                c.io = io.as_mut_ptr();
                c.ppu = (&raw mut p).cast();
                c.config.model = GB_MODEL_DMG;
                c.wram = ram.as_mut_ptr();
                c.wram_bank = 1;
                c.pc = 0x1234;
                c.ime = 1;
                io[15] = flags | 0xe0;
                io[128] = enable;
                io[0x40] = 0x91;
                p.lcdc = 0x91;
                p.mode = PPU_MODE_HBLANK;
                p.visible_mode = PPU_MODE_HBLANK as u8;
                p.hblank_length = 204;
                for sp in [0, 0xff11, 0xc001, 0xe001] {
                    c.sp = sp;
                    assert!(!can_enter_irq(&raw mut c));
                }
                c.sp = 0xc100;
                p.mode_cycles = 184;
                assert!(!can_enter_irq(&raw mut c));
                p.mode_cycles = 10;
                c.control.bytes.single_step_mode = step;
                assert_eq!(can_enter_irq(&raw mut c), step == 0);
                gb_handle_interrupts(&raw mut c);
                assert_eq!(c.cycles, 20);
                assert_eq!(&ram[254..256], &[0x34, 0x12]);
                (c.pc, c.sp, c.ime, io, p.mode_cycles, c.last_sync_cycles)
            };
            assert_eq!(run(0), run(1));
        }
    }
}
