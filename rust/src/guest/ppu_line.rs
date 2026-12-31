#[inline(never)]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
unsafe extern "C" fn complete_row(ppu: *mut GBPPU, ctx: *mut GBContext, r: *mut LineResult) {
    let y: u32 = (*ppu).ly as u32;
    let bit: u32 = (1) << (y & 31);
    let valid: *mut u32 = (&raw mut clean as *mut u32).offset((y >> 5) as isize);
    let mut bg = background_is_current(ppu, ctx, r, y, valid, bit);
    let delta: u32 = (((*ppu).scx as i32 >> 3) - ((*r).key.scx as i32 >> 3) & 31) as u32;
    if delta != 0 && ((*ppu).lcdc as i32 & 0x1 == 0 || delta != 1 && delta != 31) {
        bg = false;
    }
    if bg
        && (*r).key.scx == (*ppu).scx
        && (*r).key.bgp == (*ppu).bgp
        && same_objects(ppu, ctx, &raw const (*r).key)
    {
        return replay_row(ppu, r);
    }
    // Only materialize a second key when the previous one can still
    // match or is needed for clipping the old and new sprite footprints.
    // Both branches initialize the entire key before describe_objects.
    let mut scratch = core::mem::MaybeUninit::<LineKey>::uninit();
    let key = scratch.as_mut_ptr();
    let different = need_fresh_key(ppu, r, bg);
    let active = if different { &raw mut (*r).key } else { key };
    update_line_key(ppu, ctx, r, active, key, bg, delta); // A valid background already failed the exact object or palette
                                                          // comparison above. Rechecking the whole key cannot produce a hit.
    if !(active == key
        && !bg
        && memcmp(
            &raw mut (*r).key as *const ::core::ffi::c_void,
            key as *const ::core::ffi::c_void,
            ::core::mem::size_of::<LineKey>() as usize,
        ) == 0)
    {
        let (left, right) = line_clip((*ppu).ly, r, active, key, bg);
        if active == key {
            (*r).key = key.read();
        }
        paint_row(ppu, ctx, r, active, left, right);
        return;
    }
    replay_row(ppu, r);
}
#[inline(always)]
unsafe fn background_is_current(
    ppu: *mut GBPPU,
    ctx: *mut GBContext,
    r: *mut LineResult,
    y: u32,
    valid: *const u32,
    bit: u32,
) -> bool {
    let bg: bool = ctx == tracked_video as *mut GBContext
        && *valid & bit as u32 != 0
        && (*r).dots as i32 != 0
        && (*r).key.lcdc as i32 == (*ppu).lcdc as i32
        && ((*r).key.scx as i32 == (*ppu).scx as i32
            || (*ppu).lcdc as i32 & 0x20 == 0
            || !(*ppu).window_y_triggered
            || (*ppu).wx as i32 > 166)
        && line_scy[y as usize] as i32 == (*ppu).scy as i32
        && (*r).key.wx as i32 == (*ppu).wx as i32
        && (*r).key.wy_trigger as i32 == (*ppu).window_y_triggered as i32
        && line_win[y as usize] as i32 == (*ppu).window_line as i32;
    bg
}

#[inline(always)]
unsafe fn need_fresh_key(ppu: *const GBPPU, r: *const LineResult, bg: bool) -> bool {
    let different = (*r).dots == 0
        || (*r).key.scx != (*ppu).scx
        || (!bg
            && ((*r).key.bgp != (*ppu).bgp
                || (*r).key.lcdc != (*ppu).lcdc
                || (*r).key.count != (*ppu).visible_sprite_count));
    different
}

#[inline(always)]
unsafe fn replay_row(ppu: *mut GBPPU, r: *const LineResult) {
    (*ppu).draw_startup = 0;
    (*ppu).draw_x = 160;
    (*ppu).mode_cycles = (*r).dots as u32;
    (*ppu).fetched_sprite_mask = (*r).mask;
    (*ppu).considered_bg_tiles = (*r).tiles;
    if (*r).window {
        (*ppu).window_rendered_line = true;
        (*ppu).window_active_line = (*ppu).window_rendered_line;
        (*ppu).window_triggered = true;
        (*ppu).window_pixel_x = (*r).window_x;
    }
}

#[inline(always)]
unsafe fn paint_row(
    ppu: *mut GBPPU,
    ctx: *mut GBContext,
    r: *mut LineResult,
    active: *mut LineKey,
    left: u32,
    right: u32,
) {
    let y = u32::from((*ppu).ly);
    ink_dirty(y);
    let surface = Surface::live(ppu);
    #[cfg(raster)]
    if !reuse_fetch_timing(ppu, &*active) {
        render_transfer::<true, false>(surface, ppu, ctx, active, left, right);
    }
    #[cfg(not(raster))]
    render_transfer::<true, true>(surface, ppu, ctx, active, left, right);
    #[cfg(raster)]
    raster::push(surface, left, right, false);
    (*r).dots = (*ppu).mode_cycles as u16;
    (*r).mask = (*ppu).fetched_sprite_mask;
    (*r).tiles = (*ppu).considered_bg_tiles;
    (*r).window = (*ppu).window_active_line;
    (*r).window_x = (*ppu).window_pixel_x;
}
