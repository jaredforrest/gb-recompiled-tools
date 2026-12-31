#[inline(always)]
unsafe fn bus_write_io(ctx: *mut GBContext, addr: u16, value: u8) {
    match addr {
        0xff46 => bus_write_dma(ctx, value),
        0xff02 => serial_write(ctx, value),
        0xff4d | 0xff4f | 0xff55 | 0xff56 | 0xff6c => bus_write_color(ctx, addr, value),
        0xff51..=0xff54 => bus_write_hdma(ctx, addr, value),
        0xff70 | 0xff72..=0xff77 => bus_write_banks(ctx, addr, value),
        _ => bus_write_device(ctx, addr, value),
    }
}

#[inline(always)]
unsafe fn bus_write_dma(ctx: *mut GBContext, value: u8) {
    gb_sync(ctx);
    if !(*ctx).ppu.is_null() {
        (*((*ctx).ppu as *mut GBPPU)).dma = value;
    }
    *(*ctx).io.add(0x46) = value;
    gbrt_log_dma_start(ctx, value);
    (*ctx).dma.source_high = value;
    if (*ctx).dma.active == 0 {
        (*ctx).dma.active_source_high = value;
        (*ctx).dma.progress = 0;
        (*ctx).dma.cycles_remaining = 640;
    }
    (*ctx).dma.startup_delay = if gb_is_cgb_hardware(ctx) { 8 } else { 5 };
    (*ctx).dma.pending = 1;
    return;
}

#[inline(always)]
unsafe fn bus_write_color(ctx: *mut GBContext, addr: u16, value: u8) {
    if addr as i32 == 0xff4d {
        if gb_is_cgb_mode(ctx) {
            *(*ctx).io.add(0x4d) = (i32::from(value) & 0x1) as u8;
        }
        return;
    }
    if addr as i32 == 0xff4f {
        if gb_is_cgb_mode(ctx) {
            (*ctx).vram_bank = (i32::from(value) & 0x1) as u8;
            *(*ctx).io.add(0x4f) = (0xfe | (*ctx).vram_bank as i32) as u8;
        }
        return;
    }
    if addr as i32 == 0xff55 {
        gb_sync(ctx);
        gb_hdma_start(ctx, value);
        return;
    }
    if addr as i32 == 0xff56 {
        if gb_is_cgb_mode(ctx) {
            *(*ctx).io.add(0x56) = (value as i32 & 0xc1 | 0x3e) as u8;
        }
        return;
    }
    if addr as i32 == 0xff6c {
        if gb_is_cgb_mode(ctx) as i32 != 0 && !(*ctx).ppu.is_null() {
            (*((*ctx).ppu as *mut GBPPU)).opri = (i32::from(value) & 0x1) as u8;
            *(*ctx).io.add(0x6c) = (0xfe | (*((*ctx).ppu as *mut GBPPU)).opri as i32 & 0x1) as u8;
        }
        return;
    }
}

#[inline(always)]
unsafe fn bus_write_hdma(ctx: *mut GBContext, addr: u16, value: u8) {
    if addr as i32 == 0xff51 {
        if gb_is_cgb_mode(ctx) {
            *(*ctx).io.add(0x51) = value;
            (*ctx).hdma.source =
                ((value as u16 as i32) << 8 | (*ctx).hdma.source as i32 & 0xf0) as u16;
        }
        return;
    }
    if addr as i32 == 0xff52 {
        if gb_is_cgb_mode(ctx) {
            *(*ctx).io.add(0x52) = (i32::from(value) & 0xf0) as u8;
            (*ctx).hdma.source = ((*ctx).hdma.source as i32 & 0xff00 | value as i32 & 0xf0) as u16;
        }
        return;
    }
    if addr as i32 == 0xff53 {
        if gb_is_cgb_mode(ctx) {
            *(*ctx).io.add(0x53) = (i32::from(value) & 0x1f) as u8;
            (*ctx).hdma.dest = (0x8000
                | (value as u16 as i32 & 0x1f) << 8
                | (*ctx).hdma.dest as i32 & 0xf0) as u16;
        }
        return;
    }
    if addr as i32 == 0xff54 {
        if gb_is_cgb_mode(ctx) {
            *(*ctx).io.add(0x54) = (i32::from(value) & 0xf0) as u8;
            (*ctx).hdma.dest =
                (0x8000 | (*ctx).hdma.dest as i32 & 0x1f00 | value as i32 & 0xf0) as u16;
        }
        return;
    }
}

#[inline(always)]
unsafe fn bus_write_banks(ctx: *mut GBContext, addr: u16, value: u8) {
    if addr as i32 == 0xff72 || addr as i32 == 0xff73 {
        if gb_is_cgb_hardware(ctx) {
            *(*ctx).io.offset((i32::from(addr) - 0xff00) as isize) = value;
        }
        return;
    }
    if addr as i32 == 0xff74 {
        if gb_is_cgb_mode(ctx) {
            *(*ctx).io.add(0x74) = value;
        }
        return;
    }
    if addr as i32 == 0xff75 {
        if gb_is_cgb_hardware(ctx) {
            *(*ctx).io.add(0x75) = (i32::from(value) & 0x70) as u8;
        }
        return;
    }
    if addr as i32 == 0xff76 || addr as i32 == 0xff77 {
        return;
    }
    if addr as i32 == 0xff70 {
        if gb_is_cgb_mode(ctx) {
            (*ctx).wram_bank = (i32::from(value) & 0x7) as u8;
            if (*ctx).wram_bank == 0 {
                (*ctx).wram_bank = 1;
            }
            *(*ctx).io.add(0x70) = (0xf8 | (*ctx).wram_bank as i32) as u8;
        }
        return;
    }
}

#[inline(always)]
unsafe fn bus_write_device(ctx: *mut GBContext, addr: u16, value: u8) {
    if addr as i32 >= 0xff40 && addr as i32 <= 0xff4b
        || addr as i32 >= 0xff68 && addr as i32 <= 0xff6b
    {
        ppu_write_register((*ctx).ppu as *mut GBPPU, ctx, addr, value);
        return;
    }
    if addr as i32 >= 0xff10 && addr as i32 <= 0xff3f {
        #[cfg(all(audio_stream, av_commands))]
        if can_queue_audio(ctx, addr) {
            super::audio_job::command(ctx, addr, value);
            return;
        }
        gbrt_audio_sync(ctx);
        gb_audio_write(ctx, addr, value);
        return;
    }
    if addr as i32 == 0xff04 {
        gb_timer_write_div(ctx);
        return;
    }
    if addr as i32 == 0xff05 {
        timer_write_counter(ctx, value);
        return;
    }
    if addr as i32 == 0xff06 {
        timer_write_modulo(ctx, value);
        return;
    }
    if addr as i32 == 0xff07 {
        gb_timer_write_tac(ctx, value);
        return;
    }
    if addr as i32 == 0xff0f {
        *(*ctx).io.add(0xf) = (i32::from(value) & 0x1f) as u8;
        return;
    }
    *(*ctx).io.offset((i32::from(addr) - 0xff00) as isize) = value;
    return;
}

// NR52 changes ownership of powered state. Keeping NR32 local also
// lets a repeated volume write use the existing identical-value check.
#[cfg(all(audio_stream, av_commands))]
#[inline(always)]
unsafe fn can_queue_audio(ctx: *mut GBContext, addr: u16) -> bool {
    addr != 0xff26
        && !(*ctx).apu.is_null()
        && capture_audio(ctx) != 0
        && (!cfg!(local_level) || addr != 0xff1c)
        && (*ctx).audio_pending_double_speed == 0
}
