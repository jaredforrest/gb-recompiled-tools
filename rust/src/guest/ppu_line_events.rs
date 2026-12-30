// A single call already covers startup and all 160 pixels. Nothing on
// the bus can change fine scroll in this interval. Keep the partial-line
// cache rules, including dirty masks, instead of promoting to complete_row.
#[inline]
unsafe fn straight_transfer(p: *mut GBPPU, c: *mut GBContext, cycles: u32) -> Option<u32> {
    let dots = 160 + u32::from((*p).draw_startup);
    if cycles < dots || (*p).lcdc & 0x21 != 1 || (*p).visible_sprite_count != 0 {
        return None;
    }
    if (*c).config.model != GB_MODEL_DMG || (*c).vram.is_null() || !(*c).ppu_trace_file.is_null() {
        return None;
    }
    ink_dirty((*p).ly.into());
    (*p).draw_startup = 0;
    (*p).mode_cycles = dots;
    (*p).visible_mode = PPU_MODE_DRAW as u8;
    update_stat(p, c);
    if !reuse_partial(p, c, 160) {
        dmg_pixels(p, c, 160);
        (*p).draw_x = 160;
    }
    Some(cycles - dots)
}
