unsafe fn check_rtc_wire() {
    let mut rtc: GBRTCPersistedState = core::mem::zeroed();
    rtc.saved_unix_time = 0x123456789abcdef0;
    rtc.cycle_remainder = 123;
    rtc.s = 33;
    let mut wire = [0xaau8; 41];
    let data = wire.as_mut_ptr().add(1);
    gbrt_encode_rtc_persistence(data, &raw const rtc);
    assert_eq!(&wire[..9], &[0xaa, 0x43, 0x54, 0x52, 0x47, 2, 0, 0, 0]);
    assert_eq!(&wire[9..17], &rtc.saved_unix_time.to_le_bytes());
    let mut version = 0;
    for v in [1, 2, 3] {
        wire[5] = v;
        let mut decoded = core::mem::zeroed();
        let success = gbrt_decode_rtc_persistence(data, &raw mut decoded, &raw mut version);
        assert_eq!(success, v < 3);
        if success {
            assert_eq!(version, u32::from(v));
            assert_eq!(
                (decoded.saved_unix_time, decoded.cycle_remainder, decoded.s),
                (rtc.saved_unix_time, 123, 33)
            );
        }
    }
}
unsafe fn check_dmg_handoff() {
    let c = gb_context_create(cartridge::cart_default_config());
    assert!(!c.is_null());
    let rom = [0u8; 32768];
    assert!(gb_context_load_rom(c, rom.as_ptr(), rom.len()));
    gb_context_reset(c, true);
    assert_eq!(gb_read8(c, 0xff26), 0xf1);
    assert_eq!(gb_read8(c, 0xff44), 0);
    let p = (*c).ppu.cast::<GBPPU>();
    assert_eq!(((*p).scanline, (*p).mode_cycles), (153, 452));
    assert_eq!(((*c).cycles, (*c).div_counter), (0, 0xabcc));
    for addr in [0xff03, 0xff08, 0xff0e, 0xff4c, 0xff68, 0xff7f] {
        gb_write8(c, addr, 0);
        assert_eq!(gb_read8(c, addr), 255);
    }
    for value in 0..8 {
        gb_write8(c, 0xff07, value);
        assert_eq!(gb_read8(c, 0xff07), value | 0xf8);
    }
    gb_context_destroy(c);
}
