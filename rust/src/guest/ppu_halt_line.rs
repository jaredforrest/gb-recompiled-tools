// No CPU access inside this interval. The only enabled STAT source is
// HBlank. Crossing the early LY change and OAM lowers the IRQ line, then
// the regular draw completion raises it again. Resolve the last few dots
// through tick_hblank to preserve the delayed visible-mode transition.
#[inline(always)]
unsafe fn halt_line(p: *mut GBPPU, c: *mut GBContext, cycles: u32) -> bool {
    if (*p).mode != PPU_MODE_HBLANK || (*p).scanline >= 143 || (*p).stat & 0x78 != 8
        || (*p).lcdc & 0xa1 != 0x81 || (*p).lcd_startup_phase != 0
        || (*p).vblank_oam_irq_source || (*p).ly != (*p).scanline
    {
        return false;
    }
    let remaining = u32::from((*p).hblank_length).saturating_sub((*p).mode_cycles);
    let transfer = 172 + u32::from((*p).scx & 7);
    let tail = cycles.wrapping_sub(remaining + 80 + transfer);
    if remaining < 2 || tail > 3 || !plain_next_line(p, c) {
        return false;
    }
    (*p).scanline += 1;
    (*p).ly = (*p).scanline;
    (*p).mode = PPU_MODE_DRAW;
    (*p).stat_irq_mode = PPU_MODE_DRAW as u8;
    (*p).stat_irq_state = false;
    ppu_begin_dot_transfer(p, c);
    let r = &raw mut saved_lines[(*p).ly as usize];
    (*r).partial = (*r).dots != 0 && !(*r).window && (*r).key.count == 0;
    (*r).dots = 0;
    // State already advanced into DRAW. Retrying the slow path would double-count the line.
    let Some(left) = straight_transfer(p, c, transfer + tail) else {
        panic!("plain halted line must complete the committed transfer");
    };
    let mut rest = finish_draw(p, c, left);
    while rest != 0 {
        rest = tick_hblank(p, c, rest);
    }
    true
}

#[inline(always)]
unsafe fn plain_next_line(p: *mut GBPPU, c: *mut GBContext) -> bool {
    if c.cast_const() != tracked_video || (*c).config.model != GB_MODEL_DMG
        || !(*c).ppu_trace_file.is_null() || (*c).vram.is_null()
    {
        return false;
    }
    if !line_objects.active {
        index_objects(p, c);
        line_objects.active = true;
    }
    line_objects.count[usize::from((*p).scanline) + 1] == 0
}
