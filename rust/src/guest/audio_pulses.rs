#[inline(always)]
unsafe fn write_pulse1(ctx: *mut GBContext, apu: *mut GBAudio, addr: u16, value: u8) {
    let extra = (*apu).fs_step & 1 == 0;
    match addr as i32 {
        0xff10 => {
            let ch = &mut (*apu).ch1;
            if ch.sweep_subtracted == 1 && ch.nr10 & 8 != 0 && value & 8 == 0 {
                ch.enabled = false;
            }
            ch.nr10 = value;
        }
        0xff11 => {
            (*apu).ch1.nr11 = value;
            (*apu).ch1.length_counter = 64 - (value as i32 & 0x3f);
        }
        0xff12 => {
            (*apu).ch1.nr12 = value;
            if value as i32 & 0xf8 == 0 {
                (*apu).ch1.enabled = false;
            }
        }
        0xff13 => {
            (*apu).ch1.nr13 = value;
        }
        0xff14 => {
            (*apu).ch1.nr14 = value;
            let channel = &mut (*apu).ch1;
            write_length(
                &mut channel.length_counter,
                &mut channel.length_enabled,
                &mut channel.enabled,
                value,
                extra,
                64,
            );
            if value as i32 & 0x80 != 0 {
                trigger_pulse1(ctx, apu);
            }
        }
        _ => {}
    };
}

#[inline(always)]
unsafe fn trigger_pulse1(ctx: *mut GBContext, apu: *mut GBAudio) {
    (*apu).ch1.enabled = (*apu).ch1.nr12 as i32 & 0xf8 != 0;

    (*apu).ch1.timer = 0;
    (*apu).ch1.wave_pos = 0;
    (*apu).ch1.volume = (*apu).ch1.nr12 as i32 >> 4;
    (*apu).ch1.env_timer = (*apu).ch1.nr12 as i32 & 0x7;
    if (*apu).ch1.env_timer == 0 {
        (*apu).ch1.env_timer = 8;
    }
    (*apu).ch1.shadow_freq = ((*apu).ch1.nr13 as i32 | ((*apu).ch1.nr14 as i32 & 0x7) << 8) as u16;
    let sweep_period: u8 = ((*apu).ch1.nr10 as i32 >> 4 & 0x7) as u8;
    (*apu).ch1.sweep_timer = if sweep_period as i32 == 0 {
        8
    } else {
        sweep_period as i32
    };
    (*apu).ch1.sweep_subtracted = 0;
    (*apu).ch1.sweep_enabled = sweep_period as i32 > 0 || (*apu).ch1.nr10 as i32 & 0x7 > 0;
    if (*apu).ch1.nr10 as i32 & 0x7 > 0 {
        if calc_sweep(&mut (*apu).ch1) > 2047 {
            (*apu).ch1.enabled = false;
        }
    }
    audio_debug_dump_state(
        ctx,
        apu,
        b"trigger-ch1\0" as *const u8 as *const ::core::ffi::c_char,
    );
}

#[inline(always)]
unsafe fn write_pulse2(ctx: *mut GBContext, apu: *mut GBAudio, addr: u16, value: u8) {
    let extra = (*apu).fs_step & 1 == 0;
    match addr as i32 {
        0xff16 => {
            (*apu).ch2.nr21 = value;
            (*apu).ch2.length_counter = 64 - (value as i32 & 0x3f);
        }
        0xff17 => {
            (*apu).ch2.nr22 = value;
            if value as i32 & 0xf8 == 0 {
                (*apu).ch2.enabled = false;
            }
        }
        0xff18 => {
            (*apu).ch2.nr23 = value;
        }
        0xff19 => {
            (*apu).ch2.nr24 = value;
            let channel = &mut (*apu).ch2;
            write_length(
                &mut channel.length_counter,
                &mut channel.length_enabled,
                &mut channel.enabled,
                value,
                extra,
                64,
            );
            if value as i32 & 0x80 != 0 {
                (*apu).ch2.enabled = (*apu).ch2.nr22 as i32 & 0xf8 != 0;

                (*apu).ch2.timer = 0;
                (*apu).ch2.wave_pos = 0;
                (*apu).ch2.volume = (*apu).ch2.nr22 as i32 >> 4;
                (*apu).ch2.env_timer = (*apu).ch2.nr22 as i32 & 0x7;
                if (*apu).ch2.env_timer == 0 {
                    (*apu).ch2.env_timer = 8;
                }
                audio_debug_dump_state(
                    ctx,
                    apu,
                    b"trigger-ch2\0" as *const u8 as *const ::core::ffi::c_char,
                );
            }
        }
        _ => {}
    };
}
