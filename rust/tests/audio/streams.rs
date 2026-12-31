use super::*;

fn digest(data: &[i16]) -> u64 {
    data.iter().fold(0xcbf29ce484222325, |hash, &v| {
        (hash ^ u64::from(v as u16)).wrapping_mul(0x100000001b3)
    })
}

unsafe fn configure_channels(ctx: *mut GBContext) {
    gb_audio_write(ctx, 0xff26, 128);
    for n in 0..16 {
        gb_audio_write(ctx, 0xff30 + n, n as u8 * 17);
    }
    for (reg, value) in [
        (0x10, 0x19),
        (0x11, 0x80),
        (0x12, 0xf2),
        (0x13, 0x45),
        (0x14, 0x84),
        (0x16, 0x40),
        (0x17, 0x59),
        (0x18, 0xba),
        (0x19, 0x87),
        (0x1a, 0x80),
        (0x1c, 0x20),
        (0x1d, 0x17),
        (0x1e, 0x86),
        (0x21, 0xd1),
        (0x22, 8),
        (0x23, 0x80),
    ] {
        gb_audio_write(ctx, 0xff00 + reg, value);
    }
}

unsafe fn assert_streams(dots: u64) {
    let stereo = STEREO.lock().unwrap();
    let mut mono = MONO.lock().unwrap();
    let (sum, phase, tail) = output_tail();
    mono.extend(tail);
    assert_eq!(stereo.len() as u64 / 2, dots * 44100 / 4194304);
    assert_eq!(mono.len(), stereo.len() / 2 * 625 / 882);
    // Independently resample by intersecting each 882-unit output window
    // with the source frames (625 units each). Average stereo first.
    let frames: Vec<i32> = stereo
        .chunks_exact(2)
        .map(|lr| (i32::from(lr[0]) + i32::from(lr[1])) / 2)
        .collect();
    for (i, &actual) in mono.iter().enumerate() {
        let start = i * 882;
        let stop = start + 882;
        let mut weighted = 0;
        for j in start / 625..=(stop - 1) / 625 {
            let overlap = stop.min((j + 1) * 625) - start.max(j * 625);
            weighted += frames[j] * overlap as i32;
        }
        assert_eq!(actual, (weighted / 882) as i16, "output sample {i}");
    }
    // DMG wave output includes the six-dot trigger delay.
    assert_eq!(
        (digest(&stereo), digest(&mono), sum, phase),
        (12117101569643756400, 10837433244778844940, -354860, 745)
    );
}

#[test]
fn sample_streams() {
    let _guard = super::MIXER.lock().unwrap();
    // SAFETY: Reset initializes the local APU and the test holds the mixer lock until both streams finish.
    unsafe {
        let mut c: GBContext = core::mem::zeroed();
        let mut a: GBAudio = core::mem::zeroed();
        c.apu = (&raw mut a).cast();
        gb_audio_reset(c.apu);
        let ctx = &raw mut c;
        configure_channels(ctx);
        let mut fast = a;
        let mut dots = 0u64;
        for i in 0..512usize {
            a.nr51 = if i < 128 { 0xff } else { i as u8 };
            a.nr50 = if i < 128 { 0x77 } else { i as u8 & 0x77 };
            a.ch4.nr43 = [0, 8, 0x12, 0x37][i % 4];
            a.ch3.nr32 = ((i % 4) as u8) << 5;
            fast.nr50 = a.nr50;
            fast.nr51 = a.nr51;
            fast.ch4.nr43 = a.ch4.nr43;
            fast.ch3.nr32 = a.ch3.nr32;
            let ticks = [1, 94, 95, 96, 512, 2047, 4096, 8192][i % 8];
            dots += u64::from(ticks);
            gb_audio_step(ctx, ticks);
            block(ctx, &raw mut fast, ticks);
            assert_eq!(
                (
                    a.sample_phase,
                    a.ch1.wave_pos,
                    a.ch2.wave_pos,
                    a.ch3.wave_pos,
                    a.ch4.lfsr
                ),
                (
                    fast.sample_phase,
                    fast.ch1.wave_pos,
                    fast.ch2.wave_pos,
                    fast.ch3.wave_pos,
                    fast.ch4.lfsr
                )
            );
            if i % 8 == 7 {
                gb_audio_div_reset(c.apu, 4096, false);
                gb_audio_div_reset((&raw mut fast).cast(), 4096, false);
            }
        }
        assert_streams(dots);
    }
}
