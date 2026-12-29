unsafe fn check_branches(ctx: *mut GBContext) {
    for (pc, taken, next, cost) in [(512u16, 520, 515, 16u32), (528, 536, 532, 20),(544,552,552,16),(560,568,568,20)] {
        for (initial, expected, refund) in [(0u8, taken, 0u32), (255, next, if taken==next {0}else{4})] {
            (*ctx).pc = pc;
            (*ctx).safe_ticks = cost + 1;
            (*ctx).bc.bytes_mut().b = initial;
            (*ctx).control.stop_or_step = 0;
            cartridge::TIMED = 0;
            assert_eq!(cartridge::extra_rom(ctx, 0, pc.into()), 1);
            assert_eq!(
                (
                    (*ctx).pc,
                    (*ctx).safe_ticks,
                    (*ctx).bc.bytes().b,
                    cartridge::TIMED
                ),
                (expected, 1 + refund, initial.wrapping_add(1), 0)
            );
        }
        // A short event window must stop before the branch.
        (*ctx).pc = pc;
        (*ctx).safe_ticks = 4;
        (*ctx).control.stop_or_step = 0;
        cartridge::TIMED = 0;
        assert_eq!(cartridge::extra_rom(ctx, 0, pc.into()), 1);
        assert_eq!(
            ((*ctx).pc, (*ctx).safe_ticks, cartridge::TIMED),
            (pc + 1, 4, 4)
        );
    }
    for (bank, pc, a) in [
        (1u8, 0x4000u16, 7u8),
        (2, 0x40c3, 9),
        (1, 0x4000, 7),
        (1, 0x4000, 7),
    ] {
        (*ctx).pc = pc;
        (*ctx).rom_bank_low = bank;
        (*ctx).safe_ticks = 200;
        (*ctx).control.stop_or_step = 0;
        assert_eq!(cartridge::extra_rom(ctx, bank.into(), pc.into()), 1);
        assert_eq!(((*ctx).pc, (*ctx).af.bytes().a), (pc + 2, a));
    }
}
unsafe fn check_fusion(ctx: *mut GBContext) {
    for budget in [13, 12, 9] {
        (*ctx).pc = 0x600;
        (*ctx).hl.word = 0xdfff;
        (*ctx).bc.word = 0x0200;
        (*ctx).safe_ticks = budget;
        *(*ctx).wram.add(8191) = 254;
        (*ctx).control.stop_or_step = 0;
        cartridge::TIMED = 0;
        assert_eq!(cartridge::extra_rom(ctx, 0, 0x600), 1);
        assert_eq!((*ctx).hl.word, 0xe000);
        assert_eq!(
            (
                (*ctx).pc,
                (*ctx).af.bytes().a,
                (*ctx).safe_ticks,
                cartridge::TIMED
            ),
            match budget {
                13 => (0x602, 0, 1, 0),
                12 => (0x602, 0, 4, 4),
                _ => (0x602, 0, 1, 4),
            }
        );
    }
    check_fused_access(ctx);
}
unsafe fn check_fused_access(ctx: *mut GBContext) {
    // The fixture intercepts the scalar RMW write tick in other modes.
    if cartridge::FUSED {
        // A non-default bank must fall back to the mapped read.
        (*ctx).pc = 0x600;
        (*ctx).hl.word = 0xd000;
        (*ctx).safe_ticks = 13;
        (*ctx).wram_bank = 2;
        *(*ctx).wram.add(4096) = 20;
        *(*ctx).wram.add(8192) = 40;
        (*ctx).control.stop_or_step = 0;
        cartridge::TIMED = 0;
        assert_eq!(cartridge::extra_rom(ctx, 0, 0x600), 1);
        assert_eq!(
            (
                (*ctx).pc,
                (*ctx).af.bytes().a,
                (*ctx).hl.word,
                (*ctx).safe_ticks
            ),
            (0x602, 42, 0xd001, 1)
        );
        (*ctx).wram_bank = 1;
        (*ctx).pc = 0x610;
        (*ctx).hl.word = 0xc000;
        (*ctx).safe_ticks = 17;
        (*ctx).f_c = 1;
        (*ctx).af.bytes_mut().a = 1;
        *(*ctx).wram.add(0) = 255;
        (*ctx).control.stop_or_step = 0;
        cartridge::TIMED = 0;
        assert_eq!(cartridge::extra_rom(ctx, 0, 0x610), 1);
        assert_eq!(
            (
                (*ctx).pc,
                *(*ctx).wram.add(0),
                (*ctx).af.bytes().a,
                (*ctx).safe_ticks,
                cartridge::TIMED
            ),
            (0x612, 0, 4, 1, 0)
        );
    }
}
unsafe fn check_hot_entries(ctx: *mut GBContext) {
    // Enter each hot block directly, then follow both exits.
    for pc in (768u16..800).step_by(2) {
        for z in [0, 1] {
            (*ctx).pc = pc;
            (*ctx).f_z = z;
            (*ctx).safe_ticks = 200;
            (*ctx).control.stop_or_step = 0;
            assert_eq!(cartridge::extra_rom(ctx, 0, pc.into()), 1);
            assert_eq!(
                ((*ctx).pc, (*ctx).safe_ticks),
                (800, 200 - if z == 0 { 12 } else { 4 * u32::from(800 - pc) })
            );
        }
    }
    (*ctx).halt_bug = 1;
    assert_eq!(cartridge::extra_rom(ctx, 0, 0), 0);
}
