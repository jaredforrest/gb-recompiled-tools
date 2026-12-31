#[no_mangle]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
pub unsafe extern "C" fn gb_audio_read(ctx: *mut GBContext, addr: u16) -> u8 {
    let apu: *mut GBAudio = (*ctx).apu as *mut GBAudio;
    if apu.is_null() {
        return 0xff;
    }
    if addr as i32 >= 0xff30 && addr as i32 <= 0xff3f {
        let ch = &(*apu).ch3;
        return ch
            .wave_address(addr, (*ctx).config.model == GB_MODEL_DMG)
            .map_or(0xff, |i| ch.wave_ram[i]);
    }
    match addr as i32 {
        0xff10..=0xff19 => return read_pulses(apu, addr),
        0xff1a..=0xff1e => return read_wave(apu, addr),
        0xff1f => return 0xff,
        0xff20 => {
            return ((*apu).ch4.nr41 as i32 | 0xff) as u8;
        }
        0xff21 => return (*apu).ch4.nr42,
        0xff22 => return (*apu).ch4.nr43,
        0xff23 => {
            return ((*apu).ch4.nr44 as i32 | 0xbf) as u8;
        }
        0xff24 => return (*apu).nr50,
        0xff25 => return (*apu).nr51,
        0xff26 => {
            return audio_status(apu);
        }
        _ => return 0xff,
    };
}

#[inline(always)]
unsafe fn read_wave(apu: *mut GBAudio, addr: u16) -> u8 {
    match addr as i32 {
        0xff1a => {
            return ((*apu).ch3.nr30 as i32 | 0x7f) as u8;
        }
        0xff1b => return 0xff,
        0xff1c => {
            return ((*apu).ch3.nr32 as i32 | 0x9f) as u8;
        }
        0xff1d => return 0xff,
        0xff1e => {
            return ((*apu).ch3.nr34 as i32 | 0xbf) as u8;
        }
        _ => return 0xff,
    };
}

#[inline(always)]
unsafe fn read_pulses(apu: *mut GBAudio, addr: u16) -> u8 {
    match addr as i32 {
        0xff10 => {
            return ((*apu).ch1.nr10 as i32 | 0x80) as u8;
        }
        0xff11 => {
            return ((*apu).ch1.nr11 as i32 | 0x3f) as u8;
        }
        0xff12 => return (*apu).ch1.nr12,
        0xff13 => return 0xff,
        0xff14 => {
            return ((*apu).ch1.nr14 as i32 | 0xbf) as u8;
        }
        0xff15 => return 0xff,
        0xff16 => {
            return ((*apu).ch2.nr21 as i32 | 0x3f) as u8;
        }
        0xff17 => return (*apu).ch2.nr22,
        0xff18 => return 0xff,
        0xff19 => {
            return ((*apu).ch2.nr24 as i32 | 0xbf) as u8;
        }
        _ => return 0xff,
    };
}

#[inline(always)]
unsafe fn audio_status(apu: *mut GBAudio) -> u8 {
    let mut val: u8 = ((*apu).nr52 as i32 & 0x80 | 0x70) as u8;
    if (*apu).ch1.enabled {
        val = (val as i32 | 0x1) as u8;
    }
    if (*apu).ch2.enabled {
        val = (val as i32 | 0x2) as u8;
    }
    if (*apu).ch3.enabled {
        val = (val as i32 | 0x4) as u8;
    }
    if (*apu).ch4.enabled {
        val = (val as i32 | 0x8) as u8;
    }
    return val;
}
#[no_mangle]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
pub unsafe extern "C" fn gb_audio_write(ctx: *mut GBContext, addr: u16, value: u8) {
    let apu: *mut GBAudio = (*ctx).apu as *mut GBAudio;
    if apu.is_null() {
        return;
    }
    let dmg = (*ctx).config.model == GB_MODEL_DMG;
    apply_write(ctx, apu, addr, value, dmg);
}

// Only the CPU calls this with NR52. Other writes use the supplied APU,
// model and value. The worker has no live CPU context.
pub(super) unsafe fn apply_write(ctx: *mut GBContext, apu: *mut GBAudio, addr: u16, value: u8, dmg: bool) {
    let power_on: bool = (*apu).nr52 as i32 & 0x80 != 0;
    if addr as i32 >= 0xff30 && addr as i32 <= 0xff3f {
        if let Some(i) = (*apu).ch3.wave_address(addr, dmg) {
            (*apu).ch3.wave_ram[i] = value;
        }
        return;
    }
    if addr as i32 == 0xff26 {
        return audio_power(ctx, apu, value, dmg);
    }
    if !power_on {
        if dmg {
            write_dmg_length(apu, addr, value);
        }
        return;
    }
    match addr {
        0xff10..=0xff14 => write_pulse1(ctx, apu, addr, value),
        0xff16..=0xff19 => write_pulse2(ctx, apu, addr, value),
        0xff1a..=0xff1e => write_wave(ctx, apu, addr, value, dmg),
        0xff20..=0xff23 => write_noise(ctx, apu, addr, value),
        0xff24 => {
            (*apu).nr50 = value;
        }
        0xff25 => {
            (*apu).nr51 = value;
        }
        _ => {}
    };
}

#[inline(always)]
unsafe fn write_dmg_length(apu: *mut GBAudio, addr: u16, value: u8) {
    let len = 64 - i32::from(value & 63);
    match addr {
        0xff11 => (*apu).ch1.length_counter = len,
        0xff16 => (*apu).ch2.length_counter = len,
        0xff1b => (*apu).ch3.length_counter = 256 - i32::from(value),
        0xff20 => (*apu).ch4.length_counter = len,
        _ => {}
    }
}

#[inline(always)]
unsafe fn audio_power(ctx: *mut GBContext, apu: *mut GBAudio, value: u8, dmg: bool) {
    let was_powered: bool = (*apu).nr52 as i32 & 0x80 != 0;
    let power_enable: bool = value as i32 & 0x80 != 0;
    (*apu).nr52 = ((*apu).nr52 as i32 & 0xf | value as i32 & 0x80) as u8;
    if !power_enable {
        let a = &mut *apu;
        let wave = a.ch3.wave_ram;
        let lengths = (
            a.ch1.length_counter,
            a.ch2.length_counter,
            a.ch3.length_counter,
            a.ch4.length_counter,
        );
        a.ch1 = core::mem::zeroed();
        a.ch2 = core::mem::zeroed();
        a.ch3 = core::mem::zeroed();
        a.ch4 = core::mem::zeroed();
        a.ch3.wave_ram = wave;
        if dmg {
            (
                a.ch1.length_counter,
                a.ch2.length_counter,
                a.ch3.length_counter,
                a.ch4.length_counter,
            ) = lengths;
        }
        (*apu).nr50 = 0;
        (*apu).nr51 = 0;
        audio_reset_timing_state(apu);
    } else if !was_powered {
        audio_reset_timing_state(apu);
    }
    audio_debug_dump_state(
        ctx,
        apu,
        if power_enable as i32 != 0 {
            b"nr52-power-on\0" as *const u8 as *const ::core::ffi::c_char
        } else {
            b"nr52-power-off\0" as *const u8 as *const ::core::ffi::c_char
        },
    );
}
