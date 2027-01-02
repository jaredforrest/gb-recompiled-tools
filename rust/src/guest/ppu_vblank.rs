#[inline(always)]
unsafe fn tick_vblank(ppu: *mut GBPPU, ctx: *mut GBContext, mut cycles: u32) -> u32 {
    let mut next_event_1: u32 = 456;
    if (*ppu).scanline as i32 == 153 && (*ppu).mode_cycles < 4 {
        next_event_1 = 4;
    }
    let remaining_3: u32 = next_event_1.wrapping_sub((*ppu).mode_cycles);
    let step_5: u32 = cycles.min(remaining_3);
    (*ppu).mode_cycles = (*ppu).mode_cycles.wrapping_add(step_5);
    cycles = cycles.wrapping_sub(step_5);
    if (*ppu).mode_cycles < next_event_1 {
        return cycles;
    }
    if (*ppu).scanline as i32 == 153 && (*ppu).mode_cycles == 4 {
        (*ppu).ly = 0;
        update_stat(ppu, ctx);
        check_stat_interrupt(
            ppu,
            ctx,
            b"ly153-dot4\0" as *const u8 as *const ::core::ffi::c_char,
        );
    } else {
        (*ppu).mode_cycles = 0;
        if (*ppu).scanline as i32 == 153 {
            (*ppu).scanline = 0;
            #[cfg(raster)]
            raster::finish();
            (*ppu).ly = 0;
            (*ppu).window_line = 0;
            (*ppu).window_triggered = false;
            (*ppu).window_y_triggered = false;
            (*ppu).window_active_line = false;
            (*ppu).window_rendered_line = false;
            (*ppu).mode = PPU_MODE_OAM;
            (*ppu).visible_mode = PPU_MODE_OAM as u8;
            (*ppu).stat_irq_mode = PPU_MODE_OAM as u8;
        } else {
            (*ppu).scanline = (*ppu).scanline.wrapping_add(1);
            (*ppu).ly = (*ppu).scanline;
            (*ppu).visible_mode = PPU_MODE_VBLANK as u8;
            (*ppu).stat_irq_mode = PPU_MODE_VBLANK as u8;
        }
        update_stat(ppu, ctx);
        check_stat_interrupt(
            ppu,
            ctx,
            b"vblank->next\0" as *const u8 as *const ::core::ffi::c_char,
        );
    }
    cycles
}

#[inline(always)]
unsafe fn finish_draw(ppu: *mut GBPPU, ctx: *mut GBContext, mut cycles: u32) -> u32 {
    (*ppu).mode3_length = (*ppu).mode_cycles as u16;
    if (*ppu).lcd_startup_phase as i32 == LCD_STARTUP_DRAW as i32 {
        // The LCD enable strobe precedes the old end-of-write point by
        // four dots. Include the strobe interval in both line budgets.
        let used = 83 + u32::from((*ppu).mode3_length);
        (*ppu).hblank_length = (if used < 456 {
            456u32.wrapping_sub(used) as u16 as i32
        } else {
            0
        }) as u16;
        (*ppu).lcd_startup_phase = LCD_STARTUP_HBLANK as u8;
    } else {
        (*ppu).hblank_length = (if ((*ppu).mode3_length as i32) < 456 - 80 {
            (456 - 80 - (*ppu).mode3_length as i32) as u16 as i32
        } else {
            0
        }) as u16;
    }
    if (*ppu).window_rendered_line {
        (*ppu).window_line = (*ppu).window_line.wrapping_add(1);
    }
    trace_line(ppu, ctx);
    if cycles >= (*ppu).hblank_length as u32
        && (*ppu).hblank_length as i32 > 1
        && (*ctx).config.model == GB_MODEL_DMG
        && (*ctx).ppu_trace_file.is_null()
        && (*ppu).lcd_startup_phase == 0
        && ((*ppu).scanline as i32) < 143
        && (*ppu).stat as i32 & 0x78 == 0
        && !(*ppu).vblank_oam_irq_source
    {
        cycles = cycles.wrapping_sub((*ppu).hblank_length as u32);
        (*ppu).mode_cycles = 0;
        (*ppu).stat_irq_mode = PPU_MODE_OAM as u8;
        (*ppu).mode = (*ppu).stat_irq_mode as PPUMode;
        (*ppu).visible_mode = PPU_MODE_HBLANK as u8;
        (*ppu).stat_irq_state = false;
        (*ppu).scanline = (*ppu).scanline.wrapping_add(1);
        (*ppu).ly = (*ppu).scanline;
        update_stat_deferring_lyc_rise(ppu, ctx);
    } else {
        (*ppu).mode = PPU_MODE_HBLANK;
        let sprite_line: bool = (*ppu).visible_sprite_count as u32 > 0;
        if sprite_line {
            (*ppu).visible_mode = PPU_MODE_HBLANK as u8;
        }
        (*ppu).stat_irq_mode = PPU_MODE_HBLANK as u8;
        (*ppu).mode_cycles = 0;
        update_stat(ppu, ctx);
        check_stat_interrupt(
            ppu,
            ctx,
            b"draw->hblank\0" as *const u8 as *const ::core::ffi::c_char,
        );
        gbrt_hdma_hblank(ctx);
    }
    cycles
}

#[inline(always)]
unsafe fn trace_line(ppu: *mut GBPPU, ctx: *mut GBContext) {
    if !(*ctx).ppu_trace_file.is_null() && (*ppu).ly as i32 == 0 {
        gbrt_log_oam_snapshot(
            ctx,
            b"scanline-0\0" as *const u8 as *const ::core::ffi::c_char,
        );
    }
    if !(*ctx).ppu_trace_file.is_null() {
        gbrt_log_ppu_scanline(
            ctx,
            Scanline {
                ly: (*ppu).ly,
                mode: (*ppu).mode as u8,
                lcdc: (*ppu).lcdc,
                stat: (*ppu).stat,
                scx: (*ppu).scx,
                scy: (*ppu).scy,
                wx: (*ppu).wx,
                wy: (*ppu).wy,
                bgp: (*ppu).bgp,
                obp0: (*ppu).obp0,
                obp1: (*ppu).obp1,
                window_line: (*ppu).window_line,
                window_triggered: (*ppu).window_triggered,
            },
        );
    }
}
