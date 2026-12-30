// Spend only dots already charged inside the compiled CPU reservation.
// s3_window excludes DMA and caps this span strictly before VBlank.
// Without STAT sources the PPU cannot change IF in this interval.
// An LCD/VRAM/OAM or other timed bus access commits before observing it.
static mut VIDEO_PREFIX: u32 = 0;

#[inline(never)]
unsafe fn publish_prefix(c: *mut GBContext, elapsed: u32) {
    if VIDEO_PREFIX != 0 || s3_cpu.vram_safe || (*c).cycles != (*c).last_sync_cycles {
        return;
    }
    let p = (*c).ppu.cast::<GBPPU>();
    if p.is_null() || (*p).lcdc & 128 == 0 || (*p).stat & 0x78 != 0 {
        return;
    }
    if (*p).scanline >= 143 || (*p).lcd_startup_phase != 0 || elapsed >= display_window(p) {
        return;
    }
    VIDEO_PREFIX = elapsed;
    super::ppu_job::dispatch(c, (*c).cycles.wrapping_add(elapsed));
}

#[inline]
unsafe fn finish_prefix(c: *mut GBContext) {
    if VIDEO_PREFIX != 0 {
        super::ppu_job::join();
        // The CPU still advances DIV, serial and audio for the full span.
        // Only the display clock has already consumed this prefix.
        (*c).last_sync_cycles = (*c).last_sync_cycles.wrapping_add(VIDEO_PREFIX);
        VIDEO_PREFIX = 0;
    }
}
