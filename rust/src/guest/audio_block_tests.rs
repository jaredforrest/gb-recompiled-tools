use super::*;

#[test]
fn block_deltas_follow_the_sample_clock() {
    for pattern in [0, 0x77, 0xff, 0x5a] {
        for route in [0, 4, 64, 68] {
            for level in 0..4 {
                for phase in [0, 4_194_303] {
                    check_mix(pattern, route, level, phase);
                }
            }
        }
    }
}

fn check_mix(pattern: u8, route: u32, level: u8, phase: u32) {
    // SAFETY: Resetting this register bank clears only numeric samples, counters and bools.
    let mut apu: GBAudio = unsafe { core::mem::zeroed() };
    let wave = &mut apu.ch3;
    wave.enabled = true;
    wave.nr30 = 128;
    wave.nr32 = level << 5;
    wave.nr33 = 255;
    wave.nr34 = 7;
    wave.freq = 10;
    wave.timer = 2;
    wave.wave_ram.fill(pattern);
    let mut reference = *wave;
    let mut mix = [0u32; 88];
    // SAFETY: The APU is exclusive and 8192 dots at 44100 Hz emit at most 87 samples into 88 slots.
    unsafe { block_wave(&mut apu, 8192, phase, route, &mut mix) };
    let mut position = phase;
    let mut integrated = 0u32;
    let mut index = 0;
    for _ in 0..8192 {
        reference.step(1);
        position += 44100;
        if position < 4194304 {
            continue;
        }
        position -= 4194304;
        integrated = integrated.wrapping_add(mix[index]);
        index += 1;
        let nibble = if reference.wave_pos & 1 == 0 {
            pattern >> 4
        } else {
            pattern & 15
        };
        let expected = if level == 0 {
            0
        } else {
            let value = i32::from(nibble >> (level - 1)) - 8;
            s3_gain(route, 2).wrapping_mul(value as u32)
        };
        assert_eq!(integrated, expected);
    }
    assert_eq!(apu.ch3.timer, reference.timer);
    assert_eq!(apu.ch3.freq, reference.freq);
    assert_eq!(apu.ch3.wave_pos, reference.wave_pos);
}
