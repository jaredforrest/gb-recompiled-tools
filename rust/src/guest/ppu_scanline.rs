#[no_mangle]
pub unsafe extern "C" fn ppu_render_scanline(ppu: *mut GBPPU, ctx: *mut GBContext) {
    s3_invalidate_lines();
    let color = ppu_is_cgb_mode(ctx);
    if !gbrt_rgb_framebuffer_enabled && (*ctx).ppu_trace_file.is_null() {
        if window_visible(&*ppu, color) {
            (*ppu).window_triggered = true;
            (*ppu).window_line = (*ppu).window_line.wrapping_add(1);
        }
        return;
    }
    if !(*ctx).ppu_trace_file.is_null() && (*ppu).ly as i32 == 0 {
        gbrt_log_oam_snapshot(
            ctx,
            b"scanline-0\0" as *const u8 as *const ::core::ffi::c_char,
        );
    }
    if !(*ctx).ppu_trace_file.is_null() {
        gbrt_log_ppu_scanline(
            ctx,
            (*ppu).ly,
            (*ppu).mode as u8,
            (*ppu).lcdc,
            (*ppu).stat,
            (*ppu).scx,
            (*ppu).scy,
            (*ppu).wx,
            (*ppu).wy,
            (*ppu).bgp,
            (*ppu).obp0,
            (*ppu).obp1,
            (*ppu).window_line,
            (*ppu).window_triggered,
        );
    }
    // The mapped banks are separate allocations from the PPU. Borrow
    // only after the trace callbacks, which can re-enter the runtime.
    let vram = if (*ctx).vram.is_null() {
        &[][..]
    } else {
        core::slice::from_raw_parts((*ctx).vram, if color { 16384 } else { 8192 })
    };
    let oam = if (*ctx).oam.is_null() {
        &[][..]
    } else {
        core::slice::from_raw_parts((*ctx).oam, 160)
    };
    let mut background = BackgroundLine {
        raw: [0; WIDTH],
        priority: [false; WIDTH],
    };
    render_bg_scanline(&mut *ppu, vram, color, &mut background);
    render_sprites_scanline(&mut *ppu, vram, oam, color, &background);
}
unsafe extern "C" fn convert_to_rgb(ppu: *mut GBPPU) {
    static mut convert_count: i32 = 0;
    if !gbrt_rgb_framebuffer_enabled {
        return;
    }
    let mut i: i32 = 0;
    while i < 160 * 144 {
        i += 1;
    }
    convert_count += 1;
    if convert_count <= 5 || convert_count % 60 == 0 {
        let has_content: bool =
            dbg_has_nonzero_pixels(&raw mut (*ppu).framebuffer as *mut u8, 160 * 144);
        dbg_dump_framebuffer(&raw mut (*ppu).framebuffer as *mut u8, 160);
    }
}
