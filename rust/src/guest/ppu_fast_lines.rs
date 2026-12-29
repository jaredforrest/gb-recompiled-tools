#[inline(always)]
unsafe fn batch_oam_lines(ppu: *mut GBPPU, ctx: *mut GBContext, mut cycles: u32) -> u32 {
    if cycles >= 912
        && (*ppu).lcdc & 0x21 == 0x21
        && (*ppu).window_y_triggered
        && (*ppu).wx <= 166
        && !(*ctx).vram.is_null()
    {
        cycles -= window_lines(ppu, ctx, cycles);
    }
    let mut y: u32 = (*ppu).scanline as u32;
    while cycles >= 912 && y < 142 && y != (*ppu).wy as u32 {
        let line: *mut LineResult = (&raw mut saved_lines as *mut LineResult).offset(y as isize);
        if line_objects.count[y as usize] != 0 {
            if !batch_sprite_line(ppu, ctx, line, y) {
                break;
            }
        } else if !batch_background(ppu, ctx, line, y) {
            break;
        }
        y = y.wrapping_add(1);
        cycles = cycles.wrapping_sub(456);
    }
    (*ppu).scanline = y as u8;
    (*ppu).ly = (*ppu).scanline;
    cycles
}

#[inline(always)]
unsafe fn batch_sprite_line(
    ppu: *mut GBPPU,
    ctx: *mut GBContext,
    line: *mut LineResult,
    y: u32,
) -> bool {
    if (*ctx).vram.is_null()
        || (*ppu).lcdc as i32 & 0x20 != 0
            && (*ppu).window_y_triggered as i32 != 0
            && (*ppu).wx as i32 <= 166
    {
        return false;
    }
    (*ppu).scanline = y as u8;
    (*ppu).ly = (*ppu).scanline;
    ppu_begin_dot_transfer(ppu, ctx);
    (*line).partial = false;
    complete_row(ppu, ctx, line);
    (*ppu).mode_cycles = 0;
    true
}

#[inline(always)]
unsafe fn batch_background(
    ppu: *mut GBPPU,
    ctx: *mut GBContext,
    line: *mut LineResult,
    y: u32,
) -> bool {
    let k: *mut LineKey = &raw mut (*line).key;
    let bit: u32 = (1) << (y & 31);
    let same = background_matches(ppu, line, k, y, bit);
    if same && (*k).scx == (*ppu).scx && (*k).bgp == (*ppu).bgp {
        return true;
    }
    if !can_blit_background(ppu, ctx) {
        return false;
    }
    (*ppu).ly = y as u8;
    let delta: u32 = (((*ppu).scx as i32 >> 3) - ((*k).scx as i32 >> 3) & 31) as u32;
    if !same || delta != 0 && delta != 1 && delta != 31 {
        (*ppu).visible_sprite_count = 0;
        describe_line(k, ppu, ctx);
        line_scy[y as usize] = (*ppu).scy;
        line_win[y as usize] = (*ppu).window_line;
        clean[(y >> 5) as usize] = (clean[(y >> 5) as usize] as u32 | bit) as u32;
    } else if delta != 0 {
        shift_background(ppu, ctx, k, y, delta);
    }
    (*k).scx = (*ppu).scx;
    (*k).bgp = (*ppu).bgp;
    ink_dirty(y);
    #[cfg(raster)]
    raster::push(Surface::live(ppu), 0, 160, true);
    #[cfg(not(raster))]
    blit_tiles(
        Surface::live(ppu),
        &raw mut (*k).data as *mut u16,
        y.wrapping_mul(160),
        ((*ppu).scx as i32 & 7) as u32,
        160,
        0,
        160,
    );
    (*line).dots = (172 + ((*ppu).scx as i32 & 7)) as u16;
    (*line).window_x = 0;
    (*line).tiles = (*line).window_x as u64;
    (*line).mask = (*line).tiles as u16;
    (*line).partial = false;
    (*line).window = (*line).partial;
    true
}

#[inline(always)]
unsafe fn background_matches(
    ppu: *const GBPPU,
    line: *const LineResult,
    k: *const LineKey,
    y: u32,
    bit: u32,
) -> bool {
    let same: bool = clean[(y >> 5) as usize] & bit as u32 != 0
        && (*line).dots as i32 != 0
        && !(*line).window
        && (*k).count == 0
        && (*k).lcdc as i32 == (*ppu).lcdc as i32
        && (*k).wx as i32 == (*ppu).wx as i32
        && (*k).wy_trigger as i32 == (*ppu).window_y_triggered as i32
        && line_scy[y as usize] as i32 == (*ppu).scy as i32
        && line_win[y as usize] as i32 == (*ppu).window_line as i32;
    same
}

#[inline(always)]
unsafe fn can_blit_background(ppu: *mut GBPPU, ctx: *mut GBContext) -> bool {
    if (*ctx).vram.is_null()
        || (*ppu).lcdc as i32 & 0x1 == 0
        || (*ppu).lcdc as i32 & 0x20 != 0
            && (*ppu).window_y_triggered as i32 != 0
            && (*ppu).wx as i32 <= 166
    {
        return false;
    }
    true
}

#[inline(always)]
unsafe fn shift_background(
    ppu: *mut GBPPU,
    ctx: *mut GBContext,
    k: *mut LineKey,
    y: u32,
    delta: u32,
) {
    let edge: u32 = (if delta == 1 { 20 } else { 0 }) as u32;
    if edge != 0 {
        memmove(
            &raw mut (*k).data as *mut u16 as *mut ::core::ffi::c_void,
            (&raw mut (*k).data as *mut u16).add(1) as *const ::core::ffi::c_void,
            40,
        );
    } else {
        memmove(
            (&raw mut (*k).data as *mut u16).add(1) as *mut ::core::ffi::c_void,
            &raw mut (*k).data as *mut u16 as *const ::core::ffi::c_void,
            40,
        );
    }
    source_words(
        (&raw mut (*k).data as *mut u16).offset(edge as isize),
        (*ctx).vram,
        (*ppu).lcdc,
        get_bg_tilemap_addr((*ppu).lcdc) as u32,
        ((*ppu).scx as u32).wrapping_add(8u32.wrapping_mul(edge)),
        y.wrapping_add((*ppu).scy as u32),
        1,
        y,
    );
}
