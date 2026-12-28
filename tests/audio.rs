//! Synthetic APU vectors. The two mixers share process-wide output state.
#[allow(warnings)]
#[path = "../src/guest/state.rs"]
mod state;
#[allow(warnings)]
mod audio {
    include!("../src/guest/audio.rs");
    pub unsafe fn block(c: *mut GBContext, a: *mut GBAudio, dots: u32) {
        s3_audio_block(c, a, dots);
    }
    pub unsafe fn output_tail() -> (i32, u32, Vec<i16>) {
        (
            ink_rate.sum,
            ink_rate.phase,
            ink_block[..ink_rate.fill as usize].to_vec(),
        )
    }
}
use audio::*;
use state::*;
use std::sync::Mutex;
#[no_mangle]
static mut g_audio_stats: AudioStats = unsafe { core::mem::zeroed() };
static STEREO: Mutex<Vec<i16>> = Mutex::new(Vec::new());
static MONO: Mutex<Vec<i16>> = Mutex::new(Vec::new());
#[no_mangle]
unsafe extern "C" fn gb_audio_callback(_: *mut GBContext, left: i16, right: i16) {
    STEREO.lock().unwrap().extend([left, right]);
}
#[no_mangle]
unsafe extern "C" fn game_audio_submit(data: *const i16, len: usize) {
    MONO.lock()
        .unwrap()
        .extend_from_slice(core::slice::from_raw_parts(data, len));
}

#[test]
fn sequencer_edges() {
    unsafe {
        let mut a: GBAudio = core::mem::zeroed();
        a.nr52 = 128;
        for register in 0..16 {
            for volume in 0..=15 {
                a.fs_step = 6;
                a.ch2.enabled = true;
                a.ch2.env_timer = 1;
                a.ch2.volume = volume;
                a.ch2.nr22 = register;
                gb_audio_div_reset((&raw mut a).cast(), 4096, false);
                let period = i32::from(register & 7);
                let delta = if period == 0 {
                    0
                } else if register & 8 != 0 {
                    1
                } else {
                    -1
                };
                assert_eq!(a.ch2.volume, (volume + delta).clamp(0, 15));
                assert_eq!(a.ch2.env_timer, if period == 0 { 8 } else { period });
            }
        }
        for (freq, control, expected, enabled) in [
            (512, 0x11, 768, true),
            (1024, 0x11, 1536, false),
            (1600, 0x11, 1600, false),
            (512, 0x19, 256, true),
            (512, 1, 512, true),
        ] {
            a.fs_step = 1;
            a.ch1.shadow_freq = freq;
            a.ch1.nr10 = control;
            a.ch1.sweep_enabled = true;
            a.ch1.enabled = true;
            a.ch1.sweep_timer = 1;
            gb_audio_div_reset((&raw mut a).cast(), 8192, true);
            assert_eq!((a.ch1.shadow_freq, a.ch1.enabled), (expected, enabled));
        }
    }
}
fn digest(data: &[i16]) -> u64 {
    data.iter().fold(0xcbf29ce484222325, |hash, &v| {
        (hash ^ u64::from(v as u16)).wrapping_mul(0x100000001b3)
    })
}

#[test]
fn sample_streams() {
    unsafe {
        let mut c: GBContext = core::mem::zeroed();
        let mut a: GBAudio = core::mem::zeroed();
        c.apu = (&raw mut a).cast();
        gb_audio_reset(c.apu);
        let ctx = &raw mut c;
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
}

#[test]
fn pcm_registers() {
    unsafe {
        let mut a: GBAudio = core::mem::zeroed();
        a.nr52 = 128;
        a.ch1.enabled = true;
        a.ch2.enabled = true;
        a.ch1.volume = 15;
        a.ch2.volume = 6;
        for (i, mask) in [0x80u8, 0x81, 0xe1, 0x7e].into_iter().enumerate() {
            a.ch1.nr11 = (i as u8) << 6;
            a.ch2.nr21 = (i as u8) << 6;
            for pos in 0..8 {
                a.ch1.wave_pos = pos;
                a.ch2.wave_pos = pos;
                assert_eq!(
                    gb_audio_read_pcm12((&raw mut a).cast()),
                    if mask & (1 << pos) != 0 { 0x6f } else { 0 }
                );
            }
        }
        a.ch3.enabled = true;
        a.ch4.enabled = true;
        a.ch4.volume = 13;
        a.ch3.wave_ram.fill(0xa7);
        for level in 0..4 {
            a.ch3.nr32 = level << 5;
            for position in 0..32 {
                a.ch3.wave_pos = position;
                a.ch4.lfsr = position as u16 & 1;
                let wave = if level == 0 {
                    0
                } else {
                    (if position & 1 == 0 { 10 } else { 7 }) >> (level - 1)
                };
                assert_eq!(
                    gb_audio_read_pcm34((&raw mut a).cast()),
                    wave | if position & 1 == 0 { 0xd0 } else { 0 }
                );
            }
        }
        a.nr52 = 0;
        assert_eq!(gb_audio_read_pcm12((&raw mut a).cast()), 0);
        assert_eq!(gb_audio_read_pcm34((&raw mut a).cast()), 0);
    }
}

#[test]
fn divider_and_lengths() {
    unsafe {
        for double in [false, true] {
            let mut a: GBAudio = core::mem::zeroed();
            a.nr52 = 128;
            a.fs_step = 7;
            a.ch1.enabled = true;
            a.ch2.enabled = true;
            a.ch3.enabled = true;
            a.ch4.enabled = true;
            a.ch1.length_counter = 1;
            a.ch2.length_counter = 1;
            a.ch3.length_counter = 2;
            a.ch4.length_counter = 1;
            a.ch1.length_enabled = true;
            a.ch3.length_enabled = true;
            a.ch4.length_enabled = true;
            let edge: u16 = if double { 16384 } else { 8192 };
            gb_audio_div_tick((&raw mut a).cast(), 0, edge - 1, double);
            assert_eq!(a.fs_step, 7);
            gb_audio_div_tick((&raw mut a).cast(), edge - 1, edge, double);
            assert_eq!(a.fs_step, 0);
            assert!(!a.ch1.enabled && a.ch2.enabled && a.ch3.enabled && !a.ch4.enabled);
            assert_eq!((a.ch2.length_counter, a.ch3.length_counter), (1, 1));
            gb_audio_div_tick((&raw mut a).cast(), edge, edge * 3, double);
            assert!(!a.ch3.enabled && a.ch2.enabled);
        }
    }
}

#[test]
fn dmg_wave_reload_and_power() {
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
