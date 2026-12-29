#[path = "cartridge.rs"]
mod cartridge;
pub unsafe fn check() {
    let mut mem = [0u8; 12288];
    let mut c: GBContext = core::mem::zeroed();
    c.wram = mem.as_mut_ptr();
    c.wram_bank = 1;
    c.sp = 0xe000;
    c.safe_ticks = 200;
    s3_cpu.owner = &raw mut c;
    assert_eq!(cartridge::extra_rom(&raw mut c, 0, 0), 1);
    assert_eq!(
        (c.pc, c.safe_ticks, c.sp, c.bc.bytes().b),
        (4, 148, 0xe000, 42)
    );
    assert_eq!(&mem[8190..8192], &[3, 0]);
    for (bank, a) in [(1, 7), (2, 12)] {
        c.pc = 0x4000;
        c.rom_bank_low = bank;
        assert_eq!(cartridge::extra_rom(&raw mut c, bank.into(), 0x4000), 1);
        assert_eq!((c.pc, c.af.bytes().a), (0x4002, a));
    }
    assert_eq!(cartridge::extra_rom(&raw mut c, 1, 0x4002), 0);
    let ctx = &raw mut c;
    check_window_entry(ctx);
    check_ei(ctx);
    check_branches(ctx);
    let mut io = [0u8; 128];
    (*ctx).io = io.as_mut_ptr();
    check_fusion(ctx);
    check_hot_entries(ctx);
    s3_cpu.owner = core::ptr::null_mut();
}
unsafe fn check_window_entry(ctx: *mut GBContext) {
    (*ctx).rom_bank_low = 1;
    // Bank 2's JP must not force an extra entry in bank 1.
    (*ctx).pc = 0x4005;
    assert_eq!(cartridge::extra_rom(ctx, 1, 0x4005), 0);
    for budget in [13, 12, 4] {
        (*ctx).pc = 0x4004;
        (*ctx).safe_ticks = budget;
        (*ctx).af.bytes_mut().a = 255;
        (*ctx).bc.word = 0x010f;
        (*ctx).control.stop_or_step = 0;
        cartridge::TIMED = 0;
        assert_eq!(cartridge::extra_rom(ctx, 1, 0x4004), 1);
        let a = (*ctx).af.bytes().a;
        let bc = (*ctx).bc.word;
        let actual = ((*ctx).pc, a, bc, (*ctx).safe_ticks, cartridge::TIMED);
        assert_eq!(
            actual,
            match budget {
                13 => (0x4007, 1, 0x110, 1, 0),
                12 => (0x4007, 1, 0x110, 4, 4),
                _ => (0x4005, 0, 0x10f, 4, 4),
            }
        );
    }
}
unsafe fn check_ei(ctx: *mut GBContext) {
    // EI must force the timed boundary even with room in the window.
    (*ctx).control.stop_or_step = 0;
    (*ctx).safe_ticks = 80;
    (*ctx).pc = 80;
    cartridge::TIMED = 0;
    assert_eq!(cartridge::extra_rom(ctx, 0, 80), 1);
    assert_eq!(
        (
            (*ctx).pc,
            (*ctx).ime_pending,
            (*ctx).safe_ticks,
            cartridge::TIMED
        ),
        (81, 1, 80, 4)
    );
    (*ctx).control.stop_or_step = 0;
    (*ctx).pc = 0x4004;
    cartridge::TIMED = 0;
    let entered = cartridge::extra_rom(ctx, 1, 0x4004);
    assert_eq!(
        (entered, (*ctx).pc, (*ctx).safe_ticks, cartridge::TIMED),
        if cartridge::LEAF {
            (0, 0x4004, 80, 0)
        } else {
            (1, 0x4005, 80, 4)
        }
    );
    (*ctx).ime_pending = 0;
    check_linked_entry(ctx);
}
unsafe fn check_linked_entry(ctx: *mut GBContext) {
    for pc in [64, 65] {
        (*ctx).pc = pc;
        (*ctx).safe_ticks = 100;
        (*ctx).sp = 0xdffe;
        (*ctx).f_h = 0;
        (*ctx).control.stop_or_step = 0;
        assert_eq!(cartridge::extra_rom(ctx, 0, pc.into()), 1);
        assert_eq!(
            ((*ctx).pc, (*ctx).sp, (*ctx).safe_ticks, (*ctx).f_h),
            (
                3,
                0xe000,
                if pc == 64 { 80 } else { 84 },
                u8::from(pc == 64)
            )
        );
    }
    (*ctx).pc = 256;
    (*ctx).safe_ticks = 193;
    (*ctx).bc.word = 0;
    (*ctx).de.word = 0;
    assert_eq!(cartridge::extra_rom(ctx, 0, 256), 1);
    assert_eq!(
        ((*ctx).pc, (*ctx).safe_ticks, (*ctx).bc.word, (*ctx).de.word),
        (304, 1, 257, 256)
    );
    (*ctx).pc = 320;
    (*ctx).safe_ticks = 80;
    assert_eq!(cartridge::extra_rom(ctx, 0, 320), 1);
    assert_eq!(
        ((*ctx).pc, (*ctx).safe_ticks),
        if cartridge::LINK {
            (320, 48)
        } else {
            (323, 64)
        }
    );
}
