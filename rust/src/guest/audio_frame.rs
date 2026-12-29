unsafe extern "C" fn step_envelope(timer: *mut i32, volume: *mut i32, env_reg: u8) {
    let (timer, volume) = (&mut *timer, &mut *volume);
    if *timer <= 0 {
        return;
    }
    *timer -= 1;
    if *timer != 0 {
        return;
    }
    let period = (i32::from(env_reg) & 7) as u8;
    if period as i32 > 0 {
        *timer = period as i32;
        let increasing = i32::from(env_reg) & 8 != 0;
        if increasing as i32 != 0 && *volume < 15 {
            *volume += 1;
        } else if !increasing && *volume > 0 {
            *volume -= 1;
        }
    } else {
        *timer = 8;
    }
}
unsafe extern "C" fn audio_reset_timing_state(apu: *mut GBAudio) {
    (*apu).fs_timer = 0;
    (*apu).fs_step = 7;
    (*apu).sample_timer = 0;
    (*apu).sample_phase = 0;
    (*apu).last_output_left = 0;
    (*apu).last_output_right = 0;
}
// DIV clocks length at 256 Hz, sweep at 128 Hz and envelopes at 64 Hz.
unsafe extern "C" fn audio_clock_frame_sequencer(apu: *mut GBAudio) {
    (*apu).fs_step = (*apu).fs_step + 1 & 7;
    if (*apu).fs_step & 1 == 0 {
        // The four channel layouts differ, but the length clock is shared.
        macro_rules! clock_length {
            ($ch:expr) => {
                if $ch.length_enabled as i32 != 0 && $ch.length_counter > 0 {
                    $ch.length_counter -= 1;
                    if $ch.length_counter == 0 {
                        $ch.enabled = false;
                    }
                }
            };
        }
        clock_length!((*apu).ch1);
        clock_length!((*apu).ch2);
        clock_length!((*apu).ch3);
        clock_length!((*apu).ch4);
    }
    if (*apu).fs_step == 2 || (*apu).fs_step == 6 {
        clock_sweep(&mut (*apu).ch1);
    }
    if (*apu).fs_step == 7 {
        if (*apu).ch1.enabled {
            step_envelope(
                &raw mut (*apu).ch1.env_timer,
                &raw mut (*apu).ch1.volume,
                (*apu).ch1.nr12,
            );
        }
        if (*apu).ch2.enabled {
            step_envelope(
                &raw mut (*apu).ch2.env_timer,
                &raw mut (*apu).ch2.volume,
                (*apu).ch2.nr22,
            );
        }
        if (*apu).ch4.enabled {
            step_envelope(
                &raw mut (*apu).ch4.env_timer,
                &raw mut (*apu).ch4.volume,
                (*apu).ch4.nr42,
            );
        }
    }
}

fn clock_sweep(ch1: &mut Channel1) {
    if !ch1.sweep_enabled || !ch1.enabled {
        return;
    }
    ch1.sweep_timer -= 1;
    if ch1.sweep_timer > 0 {
        return;
    }
    let period: u8 = (ch1.nr10 as i32 >> 4 & 0x7) as u8;
    ch1.sweep_timer = if period as i32 == 0 { 8 } else { period as i32 };
    if period == 0 {
        return;
    }
    let new_freq: u16 = calc_sweep(ch1);
    if new_freq > 2047 {
        ch1.enabled = false;
    } else if ch1.nr10 & 7 != 0 {
        ch1.shadow_freq = new_freq;
        ch1.nr13 = (new_freq as i32 & 0xff) as u8;
        ch1.nr14 = (ch1.nr14 as i32 & !(0x7) | new_freq as i32 >> 8 & 0x7) as u8;
        // A second overflow check disables the channel without updating the shadow again.
        if calc_sweep(ch1) as i32 > 2047 {
            ch1.enabled = false;
        }
    }
}
