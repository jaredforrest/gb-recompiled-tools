#[inline(always)]
unsafe fn write_lcdc(ppu: *mut GBPPU, ctx: *mut GBContext, value: u8) {
    let old_lcdc = (*ppu).lcdc;
    (*ppu).lcdc = value;
    if old_lcdc as i32 & 0x80 != 0 && value as i32 & 0x80 == 0 {
        #[cfg(raster)]
        raster::finish();
        (*ppu).ly = 0;
        (*ppu).scanline = 0;
        (*ppu).window_line = 0;
        (*ppu).window_triggered = false;
        (*ppu).window_y_triggered = false;
        (*ppu).window_active_line = false;
        (*ppu).window_rendered_line = false;
        (*ppu).mode = PPU_MODE_HBLANK;
        (*ppu).visible_mode = PPU_MODE_HBLANK as u8;
        (*ppu).stat_irq_mode = PPU_MODE_HBLANK as u8;
        (*ppu).lcd_startup_phase = LCD_STARTUP_NONE as u8;
        (*ppu).mode_cycles = 0;
        (*ppu).mode3_length = 172;
        (*ppu).hblank_length = 204;
        (*ppu).frame_ready = false;
        (*ppu).stat &= !3;
        *(*ctx).io.add(0x41) = (*ppu).stat;
        *(*ctx).io.add(0x44) = 0;
        gbrt_note_lcd_transition(ctx, false, old_lcdc, value, (*ppu).ly, (*ppu).mode as u8);
    } else if old_lcdc as i32 & 0x80 == 0 && value as i32 & 0x80 != 0 {
        (*ppu).ly = 0;
        (*ppu).scanline = 0;
        (*ppu).window_line = 0;
        (*ppu).window_triggered = false;
        (*ppu).window_y_triggered = false;
        (*ppu).window_active_line = false;
        (*ppu).window_rendered_line = false;
        (*ppu).mode = PPU_MODE_HBLANK;
        (*ppu).visible_mode = PPU_MODE_HBLANK as u8;
        (*ppu).stat_irq_mode = PPU_MODE_HBLANK as u8;
        (*ppu).lcd_startup_phase = LCD_STARTUP_MODE0 as u8;
        (*ppu).mode_cycles = 0;
        (*ppu).mode3_length = 172;
        (*ppu).hblank_length = 204;
        (*ppu).frame_ready = false;
        update_stat(ppu, ctx);
        check_stat_interrupt(
            ppu,
            ctx,
            b"lcd-enable-lyc\0" as *const u8 as *const ::core::ffi::c_char,
        );
        gbrt_note_lcd_transition(ctx, true, old_lcdc, value, (*ppu).ly, (*ppu).mode as u8);
    }
}
/// Called only at dot zero of mode 2, DMG, no enabled STAT source,
/// tracing or startup, with OAM indexed and a tracked video context.
/// No CPU bus access occurs inside this span. Leave at least one whole
/// line to publish transfer state and never cross WY or enter VBlank.
#[inline(never)]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
unsafe fn window_lines(p: *mut GBPPU, c: *mut GBContext, cycles: u32) -> u32 {
    let start = (*p).scanline as usize;
    let stop = (start + (cycles / 456) as usize - 1).min(142);
    let mut y = start;
    let mut win = (*p).window_line;
    while y < stop && y != (*p).wy as usize {
        let line = (&raw mut saved_lines).cast::<LineResult>().add(y);
        let k = &raw const (*line).key;
        if line_objects.count[y] == 0
            && clean[y >> 5] & (1 << (y & 31)) != 0
            && (*line).dots != 0
            && (*line).window
            && (*k).count == 0
            && (*k).lcdc == (*p).lcdc
            && (*k).scx == (*p).scx
            && (*k).wx == (*p).wx
            && (*k).wy_trigger != 0
            && (*k).bgp == (*p).bgp
            && line_scy[y] == (*p).scy
            && line_win[y] == win
        {
            (*line).partial = false;
        } else {
            (*p).ly = y as u8;
            (*p).scanline = y as u8;
            (*p).window_line = win;
            ppu_begin_dot_transfer(p, c);
            (*line).partial = false;
            complete_row(p, c, line);
            (*p).mode_cycles = 0;
        }
        win = win.wrapping_add(1);
        y += 1;
    }
    if y != start {
        (*p).window_triggered = true;
        (*p).window_line = win;
        (*p).ly = y as u8;
        (*p).scanline = y as u8;
    }
    (y - start) as u32 * 456
}

/// Compare live sprite bytes directly. No speculative VRAM caching. The OAM
/// selection and its ordering have already been latched for this line.
#[inline(always)]
unsafe fn same_objects(p: *const GBPPU, c: *const GBContext, k: *const LineKey) -> bool {
    let count = (*p).visible_sprite_count as usize;
    if (*k).count as usize != count {
        return false;
    }
    if count == 0 {
        return true;
    }
    if (*p).obp0 != (*k).obp0 || (*p).obp1 != (*k).obp1 {
        return false;
    }
    for i in 0..count {
        let o = (*c).oam.add(4 * (*p).visible_sprite_indices[i] as usize);
        let flags = *o.add(3);
        let sprite = (*k).obj[i];
        if sprite[0] != (*p).visible_sprite_x[i] || sprite[1] != flags {
            return false;
        }
        let mut tile = *o.add(2) as usize;
        let height = (*p).line_sprite_height as usize;
        if height == 16 {
            tile &= !1;
        }
        let mut row = (*p).ly as usize + 16 - (*p).visible_sprite_y[i] as usize;
        if flags & 64 != 0 {
            row = height - 1 - row;
        }
        let data = (*c).vram.add(16 * tile + 2 * row);
        if sprite[2] != *data || sprite[3] != *data.add(1) {
            return false;
        }
    }
    true
}

// SCX fine displacement is latched during startup. Later writes can still change tile selection.
#[inline]
fn draw_scroll(p: &GBPPU) -> u8 {
    (p.scx & !7) | (p.latched_scx & 7)
}
