// Advance the PPU directly only within a stable mode. At a boundary
// use the full PPU path so interrupts and DMA occur in order. Mark each
// HDMA stall before ticking because that call can re-enter gb_sync.

#[inline]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
unsafe extern "C" fn gb_sync(ctx: *mut GBContext) {
    loop {
        let current = (*ctx).cycles;
        let delta = current.wrapping_sub((*ctx).last_sync_cycles);
        if delta > 0 {
            (*ctx).last_sync_cycles = current;
            if !(*ctx).ppu.is_null() {
                let p = (*ctx).ppu.cast::<GBPPU>();
                if delta < 456
                    && (*ctx).config.model == GB_MODEL_DMG
                    && (*p).lcdc & 0x80 != 0
                    && (*p).lcd_startup_phase == 0
                    && (*ctx).ppu_trace_file.is_null()
                    && u32::from((*p).visible_mode) == (*p).mode
                    && ((*p).mode == PPU_MODE_VBLANK
                        && (*p).scanline != 153
                        && (*p).mode_cycles.wrapping_add(delta) < 456
                        || (*p).mode == PPU_MODE_HBLANK
                            && (*p).mode_cycles.wrapping_add(delta).wrapping_add(1)
                                < u32::from((*p).hblank_length)
                        || (*p).mode == PPU_MODE_OAM
                            && (*p).mode_cycles >= 4
                            && (*p).mode_cycles.wrapping_add(delta) < 80)
                {
                    (*p).mode_cycles = (*p).mode_cycles.wrapping_add(delta);
                } else {
                    ppu_tick(p, ctx, delta);
                }
            }
        }
        if (*ctx).hdma.cpu_stall_cycles == 0 || (*ctx).hdma.processing_stall != 0 {
            break;
        }
        let stall: u16 = (*ctx).hdma.cpu_stall_cycles;
        (*ctx).hdma.cpu_stall_cycles = 0;
        (*ctx).hdma.processing_stall = 1;
        gb_tick(ctx, u32::from(stall));
        (*ctx).hdma.processing_stall = 0;
    }
}
#[no_mangle]
pub unsafe extern "C" fn gb_add_cycles(ctx: *mut GBContext, cycles: u32) {
    (*ctx).cycles = (*ctx).cycles.wrapping_add(cycles);
    (*ctx).total_cycles = (*ctx).total_cycles.wrapping_add(u64::from(cycles));
    (*ctx).frame_cycles = (*ctx).frame_cycles.wrapping_add(cycles);
    if (*ctx).run_cycle_budget > 0
        && (*ctx).cycles.wrapping_sub((*ctx).run_cycle_budget_start) >= (*ctx).run_cycle_budget
    {
        (*ctx).control.bytes.stopped = 1;
    }
    if (*ctx).lcd_off_active != 0 {
        (*ctx).frame_lcd_off_cycles = (*ctx).frame_lcd_off_cycles.wrapping_add(cycles);
        (*ctx).total_lcd_off_cycles = (*ctx).total_lcd_off_cycles.wrapping_add(u64::from(cycles));
    }
}
