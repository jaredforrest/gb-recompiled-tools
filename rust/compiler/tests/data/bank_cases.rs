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
                check_bank_selection(ctx, banks, low, upper);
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
unsafe fn check_bank_selection(ctx: *mut GBContext, banks: usize, low: u8, upper: u8) {
    (*ctx).rom_bank_upper = upper;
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
        (*ctx).mbc_type = kind;
        assert_eq!(gb_resolve_rom_bank(ctx, 0x3fff), 0);
        assert_eq!(gb_resolve_rom_bank(ctx, 0x4000), bank % banks as u16);
        let mut offset = 0;
        assert!(gb_resolve_rom_offset(ctx, 0x7fff, &mut offset));
        assert_eq!(offset, (usize::from(bank) % banks) * 0x4000 + 0x3fff);
        assert!(!gb_resolve_rom_offset(ctx, 0x8000, &mut offset));
    }
    (*ctx).mbc_type = 3;
    for multi in 0..=1 {
        (*ctx).mbc1_multicart = multi;
        let stride = 32 >> multi;
        let high = upper * stride;
        let selected = high + ((low & 31).max(1) % stride);
        for mode in 0..=1 {
            (*ctx).mbc_mode = mode;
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
