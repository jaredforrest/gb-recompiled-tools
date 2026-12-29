// Wait for LY without passing the target line. Leave the last comparison to the guest.
#[no_mangle]
pub unsafe extern "C" fn s3_poll_ly(ctx: *mut GBContext) {
    s3_commit(ctx);
    let p: *const GBPPU = (*ctx).ppu as *const GBPPU;
    if p.is_null()
        || i32::from((*p).scanline) >= 143
        || i32::from((*p).lcd_startup_phase) != 0
        || i32::from((*p).lcdc) & 0x80 == 0
        || i32::from((*p).ly) != i32::from((*p).scanline)
        || i32::from((*p).ly) == i32::from((*ctx).hl.bytes().l)
        || (*ctx).config.model != GB_MODEL_DMG
        || i32::from((*ctx).control.bytes.stopped) != 0
        || i32::from((*ctx).frame_done) != 0
        || i32::from((*ctx).control.bytes.single_step_mode) != 0
        || i32::from((*ctx).halted) != 0
        || i32::from((*ctx).halt_bug) != 0
        || i32::from((*ctx).stop_mode_active) != 0
        || i32::from((*ctx).ime_pending) != 0
        || i32::from((*ctx).cgb_double_speed) != 0
        || gbrt_benchmark_fast_tick_enabled as i32 != 0
        || (*ctx).cycles != (*ctx).last_sync_cycles
        || gbrt_instruction_limit != 0
        || gbrt_trace_enabled as i32 != 0
        || !(*ctx).trace_file.is_null()
        || !(*ctx).ppu_trace_file.is_null()
        || i32::from((*ctx).dma.pending) != 0
        || i32::from((*ctx).dma.active) != 0
        || i32::from((*ctx).serial_transfer.active) != 0
        || i32::from((*ctx).tima_reload_pending) != 0
        || i32::from(*(*ctx).io.add(7)) & 4 != 0
        || i32::from((*ctx).hdma.cpu_stall_cycles) != 0
        || i32::from((*ctx).ime) != 0
            && i32::from(*(*ctx).io.add(0x80)) & (2 | i32::from(*(*ctx).io.add(15)) & 31) != 0
    {
        return;
    }
    // One dot before the next line, relative to the current mode.
    let end = match (*p).mode {
        PPU_MODE_OAM => 455,
        PPU_MODE_DRAW => 455 - 80,
        PPU_MODE_HBLANK if (*p).hblank_length != 0 => (i32::from((*p).hblank_length) - 1) as u32,
        _ => return,
    };
    if end <= (*p).mode_cycles {
        return;
    }
    let mut limit = end.wrapping_sub((*p).mode_cycles);
    let target: u32 = (if i32::from((*ctx).hl.bytes().l) > i32::from((*p).scanline)
        && (i32::from((*ctx).hl.bytes().l)) < 143
    {
        i32::from((*ctx).hl.bytes().l)
    } else {
        143
    }) as u32;
    limit = limit.wrapping_add(
        target
            .wrapping_sub((*p).scanline as u32)
            .wrapping_sub(1)
            .wrapping_mul(456),
    );
    if (*ctx).run_cycle_budget != 0 {
        let used = (*ctx).cycles.wrapping_sub((*ctx).run_cycle_budget_start);
        if used >= (*ctx).run_cycle_budget {
            return;
        }
        let left = (*ctx).run_cycle_budget.wrapping_sub(used);
        if left < limit {
            limit = left;
        }
    }
    if limit <= 28 {
        return;
    }
    let span = limit.wrapping_sub(1).wrapping_div(28).wrapping_mul(28);
    if span < end.wrapping_sub((*p).mode_cycles) {
        (*ctx).af.bytes_mut().a = (*p).ly;
        gb_cp8(ctx, (*ctx).hl.bytes().l);
        gb_tick(ctx, span);
    } else {
        gb_tick(ctx, span.wrapping_sub(17));
        (*ctx).af.bytes_mut().a = (*p).ly;
        gb_cp8(ctx, (*ctx).hl.bytes().l);
        gb_tick(ctx, 17);
    };
}
