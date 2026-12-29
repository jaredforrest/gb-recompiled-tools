#[inline(always)]
unsafe fn overlay_run(p: *mut GBPPU, ctx: *const GBContext, sprite: i32, x: i32, dots: u32) {
    #[rustfmt::skip]
        let offset = (4
            * (*p).visible_sprite_indices[sprite as usize] as i32) as u32;
    let mut tile: u32 = *(*ctx).oam.offset(offset.wrapping_add(2) as isize) as u32;
    let flags: u32 = *(*ctx).oam.offset(offset.wrapping_add(3) as isize) as u32;
    #[rustfmt::skip]
        let mut line = ((*p).ly as i32 + 16
            - (*p).visible_sprite_y[sprite as usize] as i32) as u32;
    if (*p).line_sprite_height as i32 == 16 {
        tile &= 254;
    }
    if flags & 0x40 != 0 {
        line = (((*p).line_sprite_height as i32 - 1) as u32).wrapping_sub(line);
    }
    let addr: u32 = 16u32
        .wrapping_mul(tile)
        .wrapping_add(2u32.wrapping_mul(line));
    let lo: u32 = *(*ctx).vram.offset(addr as isize) as u32;
    let hi: u32 = *(*ctx).vram.offset(addr.wrapping_add(1) as isize) as u32;
    let pal: u32 = (if flags & 0x10 != 0 {
        (*p).obp1 as i32
    } else {
        (*p).obp0 as i32
    }) as u32;
    let win: u32 = (*p).window_pixel_x as u32;

    let mut j: u32 = 0;
    while j < dots {
        let mut bit: u32 = (x as u32)
            .wrapping_add(j)
            .wrapping_add(8)
            .wrapping_sub((*p).visible_sprite_x[sprite as usize] as u32);
        if flags & 0x20 == 0 {
            bit = 7u32.wrapping_sub(bit);
        }
        let raw: u32 = lo >> bit & 1 | (hi >> bit & 1) << 1;
        if raw != 0 {
            let hidden = if flags & 0x80 != 0 {
                (*p).draw_x = (x as u32).wrapping_add(j) as u16;
                (*p).window_pixel_x = win.wrapping_add(j) as u8;
                ppu_fetch_background_dot(p, ctx).raw_color != 0
            } else {
                false
            };
            if !hidden {
                let dest = (((*p).ly as i32 * 160 + x) as u32).wrapping_add(j);
                let shade = apply_palette(raw as u8, pal as u8);
                *(&raw mut (*p).framebuffer).cast::<u8>().add(dest as usize) = shade;
            }
        }
        j = j.wrapping_add(1);
    }
    (*p).window_pixel_x = win as u8;
}
/// A DMG fetch penalty depends on ordered X coordinates, scroll and the
/// window trigger. Tile contents, palette and Y do not enter the timing
/// calculation. Read only a completed line. The worker may read it too.
#[cfg(raster)]
#[inline(always)]
unsafe fn reuse_fetch_timing(p: *mut GBPPU, key: &LineKey) -> bool {
    if key.count == 0 || (*p).ly == 0 || (*p).ly >= 144 {
        return false;
    }
    let above = &*(&raw const saved_lines)
        .cast::<LineResult>()
        .add((*p).ly as usize - 1);
    let old = &above.key;
    if above.dots == 0
        || old.count != key.count
        || old.scx != key.scx
        || old.lcdc != key.lcdc
        || old.wx != key.wx
        || old.wy_trigger != key.wy_trigger
        || (*p).draw_startup != 12 + (key.scx & 7)
    {
        return false;
    }
    for i in 0..key.count as usize {
        if old.obj[i][0] != key.obj[i][0] {
            return false;
        }
    }
    (*p).mode_cycles = u32::from(above.dots);
    (*p).fetched_sprite_mask = above.mask;
    (*p).considered_bg_tiles = above.tiles;
    (*p).window_rendered_line = above.window;
    (*p).window_active_line = above.window;
    (*p).window_triggered |= above.window;
    (*p).window_pixel_x = above.window_x;
    (*p).draw_startup = 0;
    (*p).draw_x = 160;
    true
}
