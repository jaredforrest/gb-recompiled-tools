pub unsafe fn check() {
    let mut memory = [0u8; 8192];
    let mut high = [0u8; 127];
    let mut c: GBContext = core::mem::zeroed();
    c.wram = memory.as_mut_ptr();
    c.hram = high.as_mut_ptr();
    c.wram_bank = 1;
    c.rom_size = 1 << 20;
    c.mbc_type = 0x13;
    s3_cpu.owner = &raw mut c;
    for z in [0, 1] {
        c.sp = 0xe000;
        c.f_z = z;
        c.safe_ticks = 200;
        c.bc.word = 0xabcd;
        assert_eq!(cartridge::extra_rom(&raw mut c, 0, 0), 1);
        assert_eq!(
            (c.pc, c.safe_ticks, c.sp, high[16], c.de.word),
            (10, if z == 0 { 140 } else { 136 }, 0xe000, 3, 0xabcd)
        );
        assert_eq!(c.af.bytes().a, if z == 0 { 3 } else { 5 });
        assert_eq!(&memory[8190..], &[0xcd, 0xab]);
    }
    let ctx = &raw mut c;
    check_return_bank(ctx);
    check_profile_pages(ctx);
    check_poll(ctx);
    s3_cpu.owner = core::ptr::null_mut();
    check_scanlines();
}
unsafe fn check_return_bank(ctx: *mut GBContext) {
    for (entry, ret, cost, pop) in [(100, 113, 88, 56), (130, 144, 92, 60)] {
        (*ctx).sp = 0xdffe;
        (*ctx).safe_ticks = 200;
        (*ctx).f_z = 1;
        (*ctx).f_n = 0;
        (*ctx).f_h = 1;
        (*ctx).f_c = 0;
        (*ctx).bc.word = 0x4300;
        (*ctx).hl.word = 0x4200;
        *(*ctx).hram.add(3) = 2;
        core::slice::from_raw_parts_mut((*ctx).wram.add(8190), 2).copy_from_slice(&[0xab, 0x12]);
        assert_eq!(cartridge::extra_rom(ctx, 0, entry), 1);
        assert_eq!(
            (
                (*ctx).pc,
                (*ctx).safe_ticks,
                (*ctx).sp,
                *(*ctx).hram.add(3),
                (*ctx).rom_bank,
                (*ctx).rom_bank_low
            ),
            (0x4200, 200 - cost, 0xdffa, 0x43, 3, 0x43)
        );
        assert_eq!(
            core::slice::from_raw_parts_mut((*ctx).wram.add(8186), 4),
            &[ret as u8, 0, 0xa0, 2]
        );
        (*ctx).sp += 2;
        (*ctx).f_z = 0;
        assert_eq!(cartridge::extra_rom(ctx, 0, ret), 1);
        assert_eq!(
            (
                (*ctx).pc,
                (*ctx).safe_ticks,
                (*ctx).sp,
                *(*ctx).hram.add(3),
                (*ctx).rom_bank,
                (*ctx).f_z
            ),
            (
                0x12ab,
                200 - cost - pop,
                0xe000,
                2,
                2,
                u8::from(entry == 100)
            )
        );
    }
}
unsafe fn check_profile_pages(ctx: *mut GBContext) {
    (*ctx).bc.word = 0x0301;
    (*ctx).safe_ticks = 200;
    assert_eq!(cartridge::extra_rom(ctx, 0, 510), 1);
    assert_eq!(
        ((*ctx).pc, (*ctx).safe_ticks, (*ctx).bc.word),
        (514, 144, 1)
    );
    (*ctx).f_z = 0;
    (*ctx).bc.word = 0x0101;
    assert_eq!(cartridge::extra_rom(ctx, 0, 512), 1);
    assert_eq!(
        ((*ctx).pc, (*ctx).safe_ticks, (*ctx).bc.word),
        (514, 116, 1)
    );
    for z in [0, 1] {
        (*ctx).f_z = z;
        (*ctx).safe_ticks = 200;
        (*ctx).sp = 0xe000;
        (*ctx).af.bytes_mut().a = 0;
        assert_eq!(cartridge::extra_rom(ctx, 0, 600), 1);
        assert_eq!(
            ((*ctx).pc, (*ctx).safe_ticks, (*ctx).sp, (*ctx).af.bytes().a),
            (
                603,
                if z == 0 { 152 } else { 188 },
                0xe000,
                if z == 0 { 7 } else { 0 }
            )
        );
    }
}
unsafe fn check_poll(ctx: *mut GBContext) {
    // Polling cannot cross the next event or the pending EI barrier.
    core::slice::from_raw_parts_mut((*ctx).wram.add(8188), 4).copy_from_slice(&[4, 2, 0xff, 1]);
    for (budget, pending, remaining) in [(76, 0, 76), (77, 0, 1), (153, 0, 1), (153, 1, 153)] {
        (*ctx).safe_ticks = budget;
        (*ctx).ime_pending = pending;
        (*ctx).af.bytes_mut().a = 0;
        assert!(!cartridge::poll_bytes(ctx, 8188, false));
        assert_eq!((*ctx).safe_ticks, remaining);
        assert_eq!((*ctx).af.bytes().a, if remaining == budget { 0 } else { 7 });
    }
    (*ctx).ime_pending = 0;
    (*ctx).safe_ticks = 161;
    assert!(!cartridge::poll_bytes(ctx, 8188, true));
    assert_eq!(((*ctx).safe_ticks, (*ctx).f_h, (*ctx).f_z), (1, 1, 0));
    core::slice::from_raw_parts_mut((*ctx).wram.add(8188), 4).fill(0);
    (*ctx).safe_ticks = 76;
    assert!(!cartridge::poll_bytes(ctx, 8188, true));
    (*ctx).safe_ticks = 77;
    assert!(cartridge::poll_bytes(ctx, 8188, true));
    assert_eq!(((*ctx).safe_ticks, (*ctx).f_h, (*ctx).f_z), (1, 1, 1));
    (*ctx).safe_ticks = 73;
    assert_eq!(cartridge::extra_rom(ctx, 0, 700), 1);
    assert_eq!(
        ((*ctx).pc, (*ctx).safe_ticks, (*ctx).f_z, (*ctx).hl.word),
        (712, 1, 1, 0xdfff)
    );
    (*ctx).safe_ticks = 200;
    (*ctx).rom_bank_low = 1;
    assert_eq!(cartridge::extra_rom(ctx, 1, 0x4000), 1);
    assert_eq!(
        ((*ctx).pc, (*ctx).rom_bank, (*ctx).af.bytes().a),
        (0x4005, 2, 2)
    );
    assert_eq!(cartridge::extra_rom(ctx, 1, 0x4100), 0);
}
