#[inline(always)]
unsafe fn write_wave(ctx: *mut GBContext, apu: *mut GBAudio, addr: u16, value: u8, dmg: bool) {
    let extra = (*apu).fs_step & 1 == 0;
    match addr as i32 {
        0xff1a => {
            (*apu).ch3.nr30 = value;
            if value as i32 & 0x80 == 0 {
                (*apu).ch3.enabled = false;
            }
        }
        0xff1b => {
            (*apu).ch3.nr31 = value;
            (*apu).ch3.length_counter = 256 - value as i32;
        }
        0xff1c => {
            (*apu).ch3.nr32 = value;
        }
        0xff1d => {
            let ch = &mut (*apu).ch3;
            ch.nr33 = value;
        }
        0xff1e => {
            let ch = &mut (*apu).ch3;
            ch.nr34 = value;
            let channel = &mut (*apu).ch3;
            write_length(
                &mut channel.length_counter,
                &mut channel.length_enabled,
                &mut channel.enabled,
                value,
                extra,
                256,
            );
            if value & 128 != 0 {
                channel.retrigger(dmg);
                audio_debug_dump_state(
                    ctx,
                    apu,
                    b"trigger-ch3\0" as *const u8 as *const ::core::ffi::c_char,
                );
            }
        }
        _ => {}
    };
}

#[inline(always)]
unsafe fn write_noise(ctx: *mut GBContext, apu: *mut GBAudio, addr: u16, value: u8) {
    let extra = (*apu).fs_step & 1 == 0;
    match addr as i32 {
        0xff20 => {
            (*apu).ch4.nr41 = value;
            (*apu).ch4.length_counter = 64 - (value as i32 & 0x3f);
        }
        0xff21 => {
            (*apu).ch4.nr42 = value;
            if value as i32 & 0xf8 == 0 {
                (*apu).ch4.enabled = false;
            }
        }
        0xff22 => {
            (*apu).ch4.nr43 = value;
        }
        0xff23 => {
            (*apu).ch4.nr44 = value;
            let channel = &mut (*apu).ch4;
            write_length(
                &mut channel.length_counter,
                &mut channel.length_enabled,
                &mut channel.enabled,
                value,
                extra,
                64,
            );
            if value as i32 & 0x80 != 0 {
                (*apu).ch4.enabled = (*apu).ch4.nr42 as i32 & 0xf8 != 0;

                (*apu).ch4.accum = 0;
                (*apu).ch4.volume = (*apu).ch4.nr42 as i32 >> 4;
                (*apu).ch4.env_timer = (*apu).ch4.nr42 as i32 & 0x7;
                if (*apu).ch4.env_timer == 0 {
                    (*apu).ch4.env_timer = 8;
                }
                (*apu).ch4.lfsr = 0x7fff;
                audio_debug_dump_state(
                    ctx,
                    apu,
                    b"trigger-ch4\0" as *const u8 as *const ::core::ffi::c_char,
                );
            }
        }
        _ => {}
    };
}
#[inline(always)]
fn advance_wave(timer: &mut u32, position: &mut i32, cycles: u32, period: u32, mask: i32) {
    *timer = timer.wrapping_add(cycles);
    while *timer >= period {
        *timer -= period;
        *position = (*position + 1) & mask;
    }
}
fn oscillator_period(low: u8, high: u8, scale: u32) -> u32 {
    let frequency = u32::from(low) | (u32::from(high & 7) << 8);
    (2048 - frequency) * scale
}
fn audio_step_channels(apu: &mut GBAudio, cycles: u32) {
    let GBAudio {
        ch1, ch2, ch3, ch4, ..
    } = apu;
    if ch1.enabled {
        advance_wave(
            &mut ch1.timer,
            &mut ch1.wave_pos,
            cycles,
            oscillator_period(ch1.nr13, ch1.nr14, 4),
            7,
        );
    }
    if ch2.enabled {
        advance_wave(
            &mut ch2.timer,
            &mut ch2.wave_pos,
            cycles,
            oscillator_period(ch2.nr23, ch2.nr24, 4),
            7,
        );
    }
    if ch3.enabled {
        ch3.step(cycles);
    }
    if ch4.enabled {
        let period = ((NOISE_DIVISORS[usize::from(ch4.nr43 & 7)] as u32) << (ch4.nr43 >> 4)).max(8);
        let elapsed = ch4.accum.wrapping_add(cycles);
        let mut steps = elapsed / period;
        ch4.accum = elapsed % period;
        while steps > 0 {
            steps -= 1;
            let feedback = u16::from(ch4.lfsr & 1 != (ch4.lfsr >> 1) & 1);
            ch4.lfsr = (ch4.lfsr >> 1) | (feedback << 14);
            if ch4.nr43 & 8 != 0 {
                ch4.lfsr = (ch4.lfsr & !0x40) | (feedback << 6);
            }
        }
    }
}
