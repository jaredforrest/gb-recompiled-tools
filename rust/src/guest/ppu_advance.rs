#[inline]
unsafe extern "C" fn dmg_advance(p: *mut GBPPU, ctx: *mut GBContext, mut dots: u32) -> u32 {
    if (*p).visible_mode as i32 != PPU_MODE_DRAW as i32
        || !(*ctx).ppu_trace_file.is_null()
        || (*ctx).config.model != GB_MODEL_DMG
        || (*ctx).vram.is_null()
    {
        return 0;
    }
    if (*p).draw_startup as i32 != 0 || (*p).draw_stall as i32 != 0 {
        let count: *mut u8 = if (*p).draw_startup as i32 != 0 {
            &raw mut (*p).draw_startup
        } else {
            &raw mut (*p).draw_stall
        };
        if dots > *count as u32 {
            dots = *count as u32;
        }
        *count = (*count as u32).wrapping_sub(dots) as u8;
        return dots;
    }
    let x: i32 = (*p).draw_x as i32;
    let limit = run_limit(p);
    if x >= limit {
        return 0;
    }
    let mut end = (x as u32).saturating_add(dots).min(limit as u32);
    end = clip_window(p, x, end);
    let Some((end, sprite)) = clip_sprites(p, x, end) else {
        return 0;
    };
    dots = end.wrapping_sub(x as u32);
    if dots == 0 {
        return 0;
    }
    if reuse_partial(p, ctx, end) {
        return dots;
    }
    #[cfg(dual_probe)]
    {raster::PARTIAL = raster::PARTIAL.wrapping_add(dots);}
    dmg_pixels(p, ctx, dots);
    if sprite >= 0 {
        overlay_run(p, ctx, sprite, x, dots);
    }
    (*p).draw_x = end as u16;
    if (*p).window_active_line {
        (*p).window_pixel_x = ((*p).window_pixel_x as u32).wrapping_add(dots) as u8;
    }
    return dots;
}

#[inline(always)]
unsafe fn run_limit(p: *const GBPPU) -> i32 {
    // A plain background run can consume dot 159 too. Keep the scalar
    // boundary for window starts, objects and changes to the fine scroll.
    let plain = (*p).visible_sprite_count == 0
        && !(*p).window_active_line
        && (*p).lcdc & 0x21 == 1
        && draw_scroll(&*p) == (*p).scx
        && (*p).ly < 144;
    let limit = if plain { 160 } else { 159 };
    limit
}

#[inline(always)]
unsafe fn clip_window(p: *const GBPPU, x: i32, mut end: u32) -> u32 {
    if !(*p).window_active_line
        && (*p).window_y_triggered as i32 != 0
        && (*p).lcdc as i32 & 0x20 != 0
        && (*p).lcdc as i32 & 0x1 != 0
    {
        let wx: i32 = if ((*p).wx as i32) < 7 {
            0
        } else {
            (*p).wx as i32 - 7
        };
        if wx >= x && (wx as u32) < end {
            end = wx as u32;
        }
    }
    end
}

#[inline(always)]
unsafe fn clip_sprites(p: *const GBPPU, x: i32, mut end: u32) -> Option<(u32, i32)> {
    let mut sprite: i32 = -(1);
    let mut i: u32 = 0;
    while i < (*p).visible_sprite_count as u32 {
        let sprite_left_x: i32 = i32::from((*p).visible_sprite_x[i as usize]) - 8;
        let start: i32 = if sprite_left_x < 0 { 0 } else { sprite_left_x };
        if (*p).fetched_sprite_mask as u32 & (1) << i == 0 && start >= x && (start as u32) < end {
            end = start as u32;
        }
        if (*p).lcdc as i32 & 0x2 != 0 && sprite_left_x <= x && sprite_left_x + 8 > x {
            if sprite >= 0 {
                return None;
            }
            sprite = i as i32;
            if end > (sprite_left_x + 8) as u32 {
                end = (sprite_left_x + 8) as u32;
            }
        }
        i = i.wrapping_add(1);
    }
    Some((end, sprite))
}

#[inline(always)]
unsafe fn reuse_partial(p: *mut GBPPU, ctx: *mut GBContext, end: u32) -> bool {
    if ((*p).ly as i32) < 144 && !(*p).window_active_line && (*p).visible_sprite_count == 0 {
        let prev: *const LineResult =
            (&raw mut saved_lines as *mut LineResult).offset((*p).ly as i32 as isize);
        if (*prev).partial as i32 != 0
            && ctx == tracked_video as *mut GBContext
            && clean[((*p).ly as i32 >> 5) as usize] & (1) << ((*p).ly as i32 & 31) != 0
            && (*prev).key.scx as i32 == (*p).scx as i32
            && line_scy[(*p).ly as usize] as i32 == (*p).scy as i32
            && (*prev).key.lcdc as i32 == (*p).lcdc as i32
            && (*prev).key.bgp as i32 == (*p).bgp as i32
        {
            (*p).draw_x = end as u16;
            return true;
        }
    }
    false
}
