#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
unsafe extern "C" fn ppu_begin_dot_transfer(ppu: *mut GBPPU, ctx: *const GBContext) {
    latch_scanline_registers(ppu);
    ppu_select_line_sprites(ppu, ctx);
    (*ppu).mode_cycles = 0;
    (*ppu).mode3_length = 0;
    (*ppu).draw_x = 0;
    (*ppu).draw_startup = 12u32.wrapping_add((*ppu).scx as u32 & 7) as u8;
    (*ppu).draw_stall = 0;
    (*ppu).fetched_sprite_mask = 0;
    (*ppu).considered_bg_tiles = 0;
    (*ppu).window_active_line = false;
    (*ppu).window_rendered_line = false;
    (*ppu).window_pixel_x = 0;
    if (*ppu).ly as i32 == (*ppu).wy as i32 {
        (*ppu).window_y_triggered = true;
    }
}
unsafe extern "C" fn ppu_try_start_window(ppu: *mut GBPPU, ctx: *const GBContext) -> bool {
    let cgb_mode: bool = ppu_is_cgb_mode(ctx);
    let bg_visible: bool = cgb_mode as i32 != 0 || (*ppu).lcdc as i32 & 0x1 != 0;
    if (*ppu).window_active_line as i32 != 0
        || !(*ppu).window_y_triggered
        || (*ppu).lcdc as i32 & 0x20 == 0
        || !bg_visible
        || (*ppu).wx as i32 > 166
    {
        return false;
    }
    let mut trigger_x: i32 = (*ppu).wx as i32 - 7;
    if trigger_x < 0 {
        trigger_x = 0;
    }
    if (*ppu).draw_x as i32 != trigger_x {
        return false;
    }
    (*ppu).window_active_line = true;
    (*ppu).window_rendered_line = true;
    (*ppu).window_triggered = true;
    (*ppu).window_pixel_x = (if ((*ppu).wx as i32) < 7 {
        (7 - (*ppu).wx as i32) as u8 as i32
    } else {
        0
    }) as u8;
    (*ppu).draw_stall = (if (*ppu).wx as i32 == 0 && (*ppu).scx as i32 & 7 != 0 {
        4
    } else {
        5
    }) as u8;
    return true;
}
unsafe extern "C" fn ppu_begin_object_fetches(ppu: *mut GBPPU, ctx: *const GBContext) -> u32 {
    let mut penalty: u32 = 0;
    let cgb_mode: bool = ppu_is_cgb_mode(ctx);
    for slot in 0..(*ppu).visible_sprite_count {
        let bit = 1u16 << slot;
        if (*ppu).fetched_sprite_mask & bit != 0 {
            continue;
        }
        let sprite_pos: u8 = (*ppu).visible_sprite_x[slot as usize];
        let screen_x: i32 = sprite_pos as i32 - 8;
        let trigger_x: i32 = if screen_x < 0 { 0 } else { screen_x };
        if trigger_x >= 160 || trigger_x != i32::from((*ppu).draw_x) {
            continue;
        }
        (*ppu).fetched_sprite_mask = ((*ppu).fetched_sprite_mask as i32 | bit as i32) as u16;
        if !(!cgb_mode && (*ppu).lcdc as i32 & 0x2 == 0) {
            penalty = penalty.wrapping_add(object_penalty(ppu, screen_x));
        }
    }
    penalty
}
#[inline(always)]
unsafe fn object_penalty(ppu: *mut GBPPU, screen_x: i32) -> u32 {
    let mut penalty = 6u32;
    let source_x: i32 = if (*ppu).window_active_line as i32 != 0 {
        (*ppu).window_pixel_x as i32
    } else {
        screen_x + (*ppu).scx as i32 & 0xff
    };
    let tile: u32 = (source_x >> 3 & 31) as u32
        | (if (*ppu).window_active_line as i32 != 0 {
            32
        } else {
            0
        });
    let tile_bit: u64 = (1) << tile;
    if (*ppu).considered_bg_tiles & tile_bit == 0 {
        let pixels_right: i32 = 7 - (source_x & 7);
        if pixels_right > 2 {
            penalty = penalty.wrapping_add((pixels_right - 2) as u32);
        }
        (*ppu).considered_bg_tiles |= tile_bit;
    }
    penalty
}
unsafe extern "C" fn ppu_draw_one_dot(ppu: *mut GBPPU, ctx: *mut GBContext) -> bool {
    if (*ppu).draw_startup as i32 > 0 {
        (*ppu).draw_startup = (*ppu).draw_startup.wrapping_sub(1);
        return false;
    }
    if (*ppu).draw_stall as i32 > 0 {
        (*ppu).draw_stall = (*ppu).draw_stall.wrapping_sub(1);
        return false;
    }
    if ppu_try_start_window(ppu, ctx) {
        return false;
    }
    let object_penalty: u32 = ppu_begin_object_fetches(ppu, ctx) as u32;
    if object_penalty > 0 {
        (*ppu).draw_stall = object_penalty.wrapping_sub(1) as u8;
        return false;
    }
    ppu_render_dot(ppu, ctx);
    (*ppu).draw_x = (*ppu).draw_x.wrapping_add(1);
    if (*ppu).window_active_line {
        (*ppu).window_pixel_x = (*ppu).window_pixel_x.wrapping_add(1);
    }
    return (*ppu).draw_x as i32 >= 160;
}
