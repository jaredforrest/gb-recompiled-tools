#[inline(always)]
unsafe fn update_line_key(
    ppu: *mut GBPPU,
    ctx: *mut GBContext,
    r: *mut LineResult,
    active: *mut LineKey,
    key: *mut LineKey,
    bg: bool,
    delta: u32,
) {
    let y = u32::from((*ppu).ly);
    let bit: u32 = (1) << (y & 31);
    let valid: *mut u32 = (&raw mut clean as *mut u32).offset((y >> 5) as isize);
    if bg {
        if active == key {
            key.write((*r).key);
        }
        if delta != 0 {
            shift_background(ppu, ctx, active, y, delta);
        }
        (*active).scx = (*ppu).scx;
        (*active).bgp = (*ppu).bgp;
        (*active).obp0 = (*ppu).obp0;
        (*active).obp1 = (*ppu).obp1;
        (*active).count = (*ppu).visible_sprite_count;
    } else {
        describe_line(active, ppu, ctx);
        line_scy[y as usize] = (*ppu).scy;
        line_win[y as usize] = (*ppu).window_line;
        if ctx == tracked_video as *mut GBContext {
            *valid = (*valid as u32 | bit) as u32;
        } else {
            *valid = (*valid as u32 & !bit) as u32;
        }
    }
    describe_objects(active, ppu, ctx);
}

#[inline(always)]
unsafe fn line_clip(
    _y: u8,
    r: *mut LineResult,
    active: *mut LineKey,
    key: *mut LineKey,
    bg: bool,
) -> (u32, u32) {
    if active == key
        && bg as i32 != 0
        && (*key).scx as i32 == (*r).key.scx as i32
        && (*key).bgp as i32 == (*r).key.bgp as i32
        && ((*key).lcdc as i32 & 0x20 == 0 || (*key).wy_trigger == 0 || (*key).wx as i32 > 166)
    {
        #[cfg(all(worker_clip, raster))]
        return raster::queue_bounds(_y, &(*r).key);
        #[cfg(not(all(worker_clip, raster)))]
        return sprite_bounds(r, key);
    }
    (0, 160)
}

#[inline(always)]
unsafe fn sprite_bounds(r: *mut LineResult, key: *mut LineKey) -> (u32, u32) {
    let mut left: u32 = 0;
    let mut right: u32 = 160;
    let mut low: u32 = 168;
    let mut high: u32 = 0;
    let mut j: u32 = 0;
    while j < 2 {
        let line: *const LineKey = if j != 0 { key } else { &raw mut (*r).key };
        let mut i: u32 = 0;
        while i < (*line).count as u32 {
            let sprite_edge: u32 = u32::from((*line).obj[i as usize][0]);
            if sprite_edge < low {
                low = sprite_edge;
            }
            if sprite_edge > high {
                high = sprite_edge;
            }
            i = i.wrapping_add(1);
        }
        j = j.wrapping_add(1);
    }
    if low < 168 && high != 0 {
        left = if low > 8 { low.wrapping_sub(8) } else { 0 };
        right = if high < 160 { high } else { 160 };
    }
    (left, right)
}
