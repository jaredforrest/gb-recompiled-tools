#[inline(always)]
unsafe fn bus_read_io(ctx: *mut GBContext, addr: u16) -> u8 {
    match addr {
        0xff00 => bus_read_joypad(ctx),
        0xff4d | 0xff4f | 0xff51..=0xff56 => bus_read_color(ctx, addr),
        0xff6c | 0xff70 | 0xff72..=0xff75 => bus_read_banks(ctx, addr),
        0xff76 | 0xff77 => bus_read_pcm(ctx, addr),
        _ => bus_read_device(ctx, addr),
    }
}

#[inline(always)]
unsafe fn bus_read_joypad(ctx: *mut GBContext) -> u8 {
    let joypad = (*ctx).joypad.cast::<GBJoypadState>();
    let select = *(*ctx).io;
    let (dpad, buttons) = if joypad.is_null() {
        (g_joypad_dpad, g_joypad_buttons)
    } else {
        ((*joypad).dpad, (*joypad).buttons)
    };
    let mut result = 0xcf | (select & 0x30);
    if select & 0x10 == 0 {
        result &= dpad;
    }
    if select & 0x20 == 0 {
        result &= buttons;
    }
    return result;
}

#[inline(always)]
unsafe fn bus_read_color(ctx: *mut GBContext, addr: u16) -> u8 {
    let address = i32::from(addr);
    if address == 0xff4d {
        if !gb_is_cgb_mode(ctx) {
            return 0xff;
        }
        return (*(*ctx).io.add(0x4d) as i32 & 0x1
            | (if (*ctx).cgb_double_speed != 0 {
                0xfe
            } else {
                0x7e
            })) as u8;
    }
    if address == 0xff4f {
        if !gb_is_cgb_mode(ctx) {
            return 0xff;
        }
        return ((*ctx).vram_bank as i32 | 0xfe) as u8;
    }
    if address >= 0xff51 && address <= 0xff54 {
        if !gb_is_cgb_mode(ctx) {
            return 0xff;
        }
        return *(*ctx).io.offset((address - 0xff00) as isize);
    }
    if address == 0xff55 {
        return gb_hdma_status_read(ctx);
    }
    if address == 0xff56 {
        if !gb_is_cgb_mode(ctx) {
            return 0xff;
        }
        return 0x3e;
    }
    unreachable!()
}

#[inline(always)]
unsafe fn bus_read_banks(ctx: *mut GBContext, addr: u16) -> u8 {
    let address = i32::from(addr);
    if address == 0xff6c {
        if !gb_is_cgb_mode(ctx) {
            return 0xff;
        }
        return (0xfe | (*((*ctx).ppu as *mut GBPPU)).opri as i32 & 0x1) as u8;
    }
    if address == 0xff72 || address == 0xff73 {
        if !gb_is_cgb_hardware(ctx) {
            return 0xff;
        }
        return *(*ctx).io.offset((address - 0xff00) as isize);
    }
    if address == 0xff74 {
        if !gb_is_cgb_mode(ctx) {
            return 0xff;
        }
        return *(*ctx).io.add(0x74);
    }
    if address == 0xff75 {
        if !gb_is_cgb_hardware(ctx) {
            return 0xff;
        }
        return (*(*ctx).io.add(0x75) as i32 | 0x8f) as u8;
    }
    if address == 0xff70 {
        if !gb_is_cgb_mode(ctx) {
            return 0xff;
        }
        return *(*ctx).io.add(0x70);
    }
    unreachable!()
}

#[inline(always)]
unsafe fn bus_read_pcm(ctx: *mut GBContext, addr: u16) -> u8 {
    let address = i32::from(addr);
    if address == 0xff76 {
        if !gb_is_cgb_hardware(ctx) {
            return 0xff;
        }
        if (*ctx).apu.is_null() {
            return 0;
        }
        gbrt_audio_sync(ctx);
        return gb_audio_read_pcm12((*ctx).apu);
    }
    if address == 0xff77 {
        if !gb_is_cgb_hardware(ctx) {
            return 0xff;
        }
        if (*ctx).apu.is_null() {
            return 0;
        }
        gbrt_audio_sync(ctx);
        return gb_audio_read_pcm34((*ctx).apu);
    }
    unreachable!()
}

#[inline(always)]
unsafe fn bus_read_device(ctx: *mut GBContext, addr: u16) -> u8 {
    let address = i32::from(addr);
    if address == 0xff04 {
        return ((*ctx).div_counter as i32 >> 8) as u8;
    }
    if address == 0xff0f {
        return (0xe0 | *(*ctx).io.add(0xf) as i32 & 0x1f) as u8;
    }
    if address >= 0xff40 && address <= 0xff4b {
        gb_sync(ctx);
        if matches!(addr, 0xff41 | 0xff44) && !gb_is_cgb_hardware(ctx) {
            return dmg_lcd_read(&*(*ctx).ppu.cast::<GBPPU>(), addr);
        }
        return ppu_read_register((*ctx).ppu as *mut GBPPU, addr);
    }
    if address >= 0xff10 && address <= 0xff3f {
        gbrt_audio_sync(ctx);
        return gb_audio_read(ctx, addr);
    }
    // Unmapped DMG ports and unused timer bits read high.
    if address == 0xff03
        || (0xff08..=0xff0e).contains(&address)
        || (address >= 0xff4c && !gb_is_cgb_hardware(ctx))
    {
        return 0xff;
    }
    if address == 0xff07 {
        return *(*ctx).io.add(TAC) | 0xf8;
    }
    if address >= 0xff68 && address <= 0xff6b {
        gb_sync(ctx);
        return ppu_read_register((*ctx).ppu as *mut GBPPU, addr);
    }
    return *(*ctx).io.offset((address - 0xff00) as isize);
}
