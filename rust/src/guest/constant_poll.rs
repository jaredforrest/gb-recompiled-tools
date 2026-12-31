// LDH A,(LY), CP immediate, JR NZ. The last sample occurs 23 T cycles before the end of the batch.
#[no_mangle]
pub unsafe extern "C" fn gb_poll_constant(c: *mut GBContext, ly: u32) {
    #[cfg(ppu_window)]
    if VIDEO_PREFIX != 0 { return; }
    #[cfg(video_events)]
    if video_events::active() { return; }
    if s3_cpu.owner != c || ly < 144 || (*c).safe_ticks <= 32 {
        return;
    }
    let p: *mut GBPPU = (*c).ppu as *mut GBPPU;
    if i32::from((*p).lcdc) & 0x80 == 0
        || i32::from((*p).scanline) >= 143
        || i32::from((*p).ly) != i32::from((*p).scanline)
        || (*p).mode as u32 == PPU_MODE_VBLANK as i32 as u32
    {
        return;
    }
    let span = ((*c).safe_ticks)
        .wrapping_sub(1)
        .wrapping_div(32)
        .wrapping_mul(32);
    gb_tick(c, span.wrapping_sub(23));
    (*c).af.bytes_mut().a = gb_read8(c, 0xff44);
    gb_cp8(c, ly as u8);
    gb_tick(c, 23);
}
