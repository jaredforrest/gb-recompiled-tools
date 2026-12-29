#[inline(never)]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
unsafe extern "C" fn s3_audio_block(ctx: *mut GBContext, a: *mut GBAudio, cycles: u32) {
    let mut storage = core::mem::MaybeUninit::<[u32; 88]>::uninit();
    let phase: u32 = (*a).sample_phase as u32;
    let total: u32 = phase.wrapping_add(cycles.wrapping_mul(44100));
    let n: u32 = total >> 22;
    // One frame-sequencer interval, plus a sentinel for intermediate edges.
    // Initialize just the prefix that the oscillators can reach.
    assert!(n <= 87);
    let ptr = storage.as_mut_ptr().cast::<u32>();
    ptr.write_bytes(0, n as usize + 1);
    let mix = core::slice::from_raw_parts_mut(ptr, n as usize + 1);
    let route: u32 = (*a).nr51 as u32;
    block_pulse1(a, cycles, phase, route, mix);
    block_pulse2(a, cycles, phase, route, mix);
    block_wave(a, cycles, phase, route, mix);
    block_noise(a, cycles, phase, route, mix);
    if g_audio_stats.enabled {
        g_audio_stats.samples_generated =
            (g_audio_stats.samples_generated as u32).wrapping_add(n) as u32;
        g_audio_stats.total_samples_generated =
            g_audio_stats.total_samples_generated.wrapping_add(n as u64);
    }
    (*a).sample_timer = ((*a).sample_timer as u32).wrapping_add(cycles) as u32;
    (*a).sample_phase = (total & 4194304u32.wrapping_sub(1)) as u32;
    output_block(a, route, &mix[..n as usize]);
}
#[inline(always)]
unsafe fn block_pulse1(a: *mut GBAudio, cycles: u32, phase: u32, route: u32, mix: &mut [u32]) {
    // The trigger clears wave_pos and every pulse edge wraps it to three bits.
    // An edge on the sample boundary belongs to that sample, hence edge - 1.
    if (*a).ch1.enabled {
        let duty_pattern = DUTY_CYCLES[usize::from((*a).ch1.nr11 >> 6)].as_ptr();
        let amplitude: u32 = if (*a).ch1.nr12 as i32 & 240 != 0 {
            s3_gain(route, 0).wrapping_mul((*a).ch1.volume as u32)
        } else {
            0
        };
        let period: i32 = (2048 - ((*a).ch1.nr13 as i32 | ((*a).ch1.nr14 as i32 & 7) << 8)) * 4;
        let mut edge: i32 = period - (*a).ch1.timer as i32;
        let mut pos: u32 = (*a).ch1.wave_pos as u32;
        let mut last: u32 = 0;
        let mut end = 0u32;
        loop {
            let value: u32 = if *duty_pattern.offset(pos as isize) as i32 != 0 {
                amplitude
            } else {
                amplitude.wrapping_neg()
            };
            mix[end as usize] = mix[end as usize].wrapping_add(value.wrapping_sub(last));
            last = value;
            if edge > cycles as i32 {
                break;
            }
            end = if edge <= 0 {
                0
            } else {
                phase.wrapping_add(((edge - 1) as u32).wrapping_mul(44100)) >> 22
            };
            edge += period;
            pos = pos.wrapping_add(1) & 7;
        }
        (*a).ch1.timer = cycles.wrapping_add(period as u32).wrapping_sub(edge as u32) as u32;
        (*a).ch1.wave_pos = pos as i32;
    }
}

#[inline(always)]
unsafe fn block_pulse2(a: *mut GBAudio, cycles: u32, phase: u32, route: u32, mix: &mut [u32]) {
    if (*a).ch2.enabled {
        let duty_pattern = DUTY_CYCLES[usize::from((*a).ch2.nr21 >> 6)].as_ptr();
        let amplitude: u32 = if (*a).ch2.nr22 as i32 & 240 != 0 {
            s3_gain(route, 1).wrapping_mul((*a).ch2.volume as u32)
        } else {
            0
        };
        let period: i32 = (2048 - ((*a).ch2.nr23 as i32 | ((*a).ch2.nr24 as i32 & 7) << 8)) * 4;
        let mut edge: i32 = period - (*a).ch2.timer as i32;
        let mut pos: u32 = (*a).ch2.wave_pos as u32;
        let mut last: u32 = 0;
        let mut end = 0u32;
        loop {
            let value: u32 = if *duty_pattern.offset(pos as isize) as i32 != 0 {
                amplitude
            } else {
                amplitude.wrapping_neg()
            };
            mix[end as usize] = mix[end as usize].wrapping_add(value.wrapping_sub(last));
            last = value;
            if edge > cycles as i32 {
                break;
            }
            end = if edge <= 0 {
                0
            } else {
                phase.wrapping_add(((edge - 1) as u32).wrapping_mul(44100)) >> 22
            };
            edge += period;
            pos = pos.wrapping_add(1) & 7;
        }
        (*a).ch2.timer = cycles.wrapping_add(period as u32).wrapping_sub(edge as u32) as u32;
        (*a).ch2.wave_pos = pos as i32;
    }
}

#[inline(always)]
unsafe fn block_wave(a: *mut GBAudio, cycles: u32, phase: u32, route: u32, mix: &mut [u32]) {
    if (*a).ch3.enabled {
        let level: u32 = ((*a).ch3.nr32 as i32 >> 5 & 3) as u32;
        let gain: u32 = if level != 0 && (*a).ch3.nr30 as i32 & 128 != 0 {
            s3_gain(route, 2)
        } else {
            0
        };
        let shift: u32 = if level != 0 { level.wrapping_sub(1) } else { 0 };
        let period: i32 = (2048 - ((*a).ch3.nr33 as i32 | ((*a).ch3.nr34 as i32 & 7) << 8)) * 2;
        // A muted or constant waveform contributes one initial delta.
        // The oscillator still advances through every sample position.
        let wave = &mut (*a).ch3;
        let nibble = wave.wave_ram[0] & 15;
        if gain == 0 || (period <= 32 && wave.wave_ram == [nibble * 17; 16]) {
            let value = gain.wrapping_mul(((i32::from(nibble) >> shift) - 8) as u32);
            mix[0] = mix[0].wrapping_add(value);
            wave.step(cycles);
            return;
        }
        let mut edge = (*a).ch3.period() as i32 - (*a).ch3.timer as i32;
        if edge <= cycles as i32 {
            (*a).ch3.freq = period as u16;
        }
        let mut pos: u32 = (*a).ch3.wave_pos as u32;
        let mut last: u32 = 0;
        let mut end = 0u32;
        loop {
            let byte = (*a).ch3.wave_ram[(pos >> 1) as usize];
            let nibble = (i32::from(byte) >> (!pos & 1).wrapping_mul(4)) & 15;
            let value = gain.wrapping_mul(((nibble >> shift) - 8) as u32);
            mix[end as usize] = mix[end as usize].wrapping_add(value.wrapping_sub(last));
            last = value;
            if edge > cycles as i32 {
                break;
            }
            end = if edge <= 0 {
                0
            } else {
                phase.wrapping_add(((edge - 1) as u32).wrapping_mul(44100)) >> 22
            };
            edge += period;
            pos = pos.wrapping_add(1) & 31;
        }
        (*a).ch3.timer = cycles
            .wrapping_add((*a).ch3.period())
            .wrapping_sub(edge as u32) as u32;
        (*a).ch3.wave_pos = pos as i32;
    }
}

#[cfg(test)]
#[path = "audio_block_tests.rs"]
mod wave_block_tests;
