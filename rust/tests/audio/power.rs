use super::*;

#[test]
fn dmg_wave_reload_and_power() {
    let _guard = MIXER.lock().unwrap();
    // SAFETY: The CPU binds the local APU before reset. Register writes finish before either expires.
    unsafe {
        let mut c: GBContext = core::mem::zeroed();
        let mut a: GBAudio = core::mem::zeroed();
        c.apu = (&raw mut a).cast();
        gb_audio_reset(c.apu);
        let ctx = &raw mut c;
        for (port, value) in [
            (0x26, 0),
            (0x30, 0x42),
            (0x31, 0xab),
            (0x1b, 0xfd),
            (0x26, 128),
            (0x1a, 128),
            (0x1d, 0xf8),
            (0x1e, 0x87),
            (0x1d, 0xfe),
        ] {
            gb_audio_write(ctx, 0xff00 + port, value);
        }
        assert_eq!(a.ch3.length_counter, 3);
        // First fetch at 6 + 16 dots, then every 4 after the frequency change.
        for dot in 1..=30 {
            gb_audio_step(ctx, 1);
            let expected = match dot {
                22 | 23 => 0x42,
                26 | 27 | 30 => 0xab,
                _ => 0xff,
            };
            assert_eq!(gb_audio_read(ctx, 0xff3f), expected, "dot {dot}");
        }
        gb_audio_write(ctx, 0xff26, 0);
        assert_eq!(gb_audio_read(ctx, 0xff31), 0xab);
        assert_eq!(a.ch3.length_counter, 3);
    }
}
