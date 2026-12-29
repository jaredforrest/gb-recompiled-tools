unsafe extern "C" fn audio_emit_sample(ctx: *mut GBContext, apu: *mut GBAudio) {
    audio_stats_sample_generated();
    gbrt_note_audio_sample(ctx);
    let mut left: i16 = 0;
    let mut right: i16 = 0;

    let channels = [
        mix_pulse1(apu),
        mix_pulse2(apu),
        mix_wave(apu),
        mix_noise(apu),
    ];
    for (i, &sample) in channels.iter().enumerate() {
        if (*apu).nr51 & (1 << i) != 0 {
            right = (i32::from(right) + sample) as i16;
        }
        if (*apu).nr51 & (0x10 << i) != 0 {
            left = (i32::from(left) + sample) as i16;
        }
    }
    let vol_l: i32 = (*apu).nr50 as i32 >> 4 & 7;
    let vol_r: i32 = (*apu).nr50 as i32 & 7;
    let mixed_left = i32::from(left) * (vol_l + 1) * 64;
    let mixed_right = i32::from(right) * (vol_r + 1) * 64;
    left = audio_apply_highpass(
        mixed_left,
        &mut (*apu).hp_prev_in_l,
        &mut (*apu).hp_prev_out_l,
    );
    right = audio_apply_highpass(
        mixed_right,
        &mut (*apu).hp_prev_in_r,
        &mut (*apu).hp_prev_out_r,
    );
    (*apu).last_output_left = left;
    (*apu).last_output_right = right;
    if g_audio_debug_trace_enabled {
        audio_trace(ctx, apu, left, right, channels);
    }
    audio_capture(left, right);
    #[cfg(audio_worker)]
    if ctx.is_null() {
        ink_sample(ctx, left, right);
        return;
    }
    gb_audio_callback(ctx, left, right);
}

#[inline(always)]
unsafe fn mix_pulse1(apu: *mut GBAudio) -> i32 {
    if (*apu).ch1.enabled as i32 != 0 && (*apu).ch1.nr12 as i32 & 0xf0 != 0 {
        let duty: i32 = (*apu).ch1.nr11 as i32 >> 6 & 3;
        let first_pulse_wave_polarity: i32 =
            if DUTY_CYCLES[duty as usize][(*apu).ch1.wave_pos as usize] as i32 != 0 {
                1
            } else {
                -1
            };
        return (*apu).ch1.volume * first_pulse_wave_polarity;
    }
    0
}

#[inline(always)]
unsafe fn mix_pulse2(apu: *mut GBAudio) -> i32 {
    if (*apu).ch2.enabled as i32 != 0 && (*apu).ch2.nr22 as i32 & 0xf0 != 0 {
        let duty: i32 = (*apu).ch2.nr21 as i32 >> 6 & 3;
        let second_pulse_wave_direction: i32 =
            if DUTY_CYCLES[duty as usize][(*apu).ch2.wave_pos as usize] as i32 != 0 {
                1
            } else {
                -1
            };
        return (*apu).ch2.volume * second_pulse_wave_direction;
    }
    0
}

#[inline(always)]
unsafe fn mix_wave(apu: *mut GBAudio) -> i32 {
    if (*apu).ch3.enabled as i32 != 0 && (*apu).ch3.nr30 as i32 & 0x80 != 0 {
        let packed_wave_bytes = (*apu).ch3.wave_ram[((*apu).ch3.wave_pos / 2) as usize];
        let mut sample: u8 = (if (*apu).ch3.wave_pos & 1 != 0 {
            packed_wave_bytes as i32 & 0xf
        } else {
            packed_wave_bytes as i32 >> 4
        }) as u8;
        match (*apu).ch3.nr32 as i32 >> 5 & 3 {
            0 => {
                sample = 8;
            }
            2 => {
                sample = (sample as i32 >> 1) as u8;
            }
            3 => {
                sample = (sample as i32 >> 2) as u8;
            }
            _ => {}
        }
        return sample as i32 - 8;
    }
    0
}

#[inline(always)]
unsafe fn mix_noise(apu: *mut GBAudio) -> i32 {
    if (*apu).ch4.enabled as i32 != 0 && (*apu).ch4.nr42 as i32 & 0xf0 != 0 {
        let noise_polarity: i32 = if (*apu).ch4.lfsr as i32 & 1 == 0 {
            1
        } else {
            -1
        };
        return (*apu).ch4.volume * noise_polarity;
    }
    0
}
