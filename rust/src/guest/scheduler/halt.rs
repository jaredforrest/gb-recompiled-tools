unsafe extern "C" fn gb_halt_fast_forward_cycles(
    ctx: *mut GBContext,
    run_start: u32,
    max_cycles: u32,
) -> u32 {
    // Keep machine-cycle polling while timer, DMA or serial work is pending.
    let mut cycles: u32 = 4;
    if ctx.is_null() || (*ctx).ppu.is_null() || *(*ctx).io.add(0x40) as i32 & 0x80 == 0 {
        return cycles;
    }
    if (*ctx).config.model as u32 != GB_MODEL_DMG as i32 as u32 {
        return cycles;
    }
    if halt_has_pending_work(ctx) {
        return cycles;
    }
    let ppu: *const GBPPU = (*ctx).ppu as *const GBPPU;
    if halt_can_skip_lines(ctx, ppu) {
        let mut span: u32 = 143u32
            .wrapping_sub((*ppu).scanline as u32)
            .wrapping_mul(456);
        if max_cycles != 0 && max_cycles != u32::MAX {
            let used: u32 = (*ctx).cycles.wrapping_sub(run_start);
            if used >= max_cycles {
                return 4;
            }
            if span > max_cycles.wrapping_sub(used) {
                span = max_cycles.wrapping_sub(used) & !3;
            }
        }
        if span >= 456 {
            return span;
        }
    }
    if let Some(span) = halt_to_hblank(ctx, ppu) {
        return limit_halt_cycles(ctx, run_start, max_cycles, span);
    }
    if let Some(span) = halt_vblank_span(ctx, ppu, run_start, max_cycles) {
        return span;
    }
    let target = halt_mode_target(ppu);
    if target > (*ppu).mode_cycles {
        cycles = target.wrapping_sub((*ppu).mode_cycles);
        cycles = (cycles as u32 & !3) as u32;
        if cycles == 0 {
            cycles = 4;
        }
    }
    limit_halt_cycles(ctx, run_start, max_cycles, cycles)
}

#[inline]
unsafe fn halt_can_skip_lines(ctx: *mut GBContext, ppu: *const GBPPU) -> bool {
    *(*ctx).io.add(0x80) as i32 & 2 == 0
        && (*ppu).lcd_startup_phase == 0
        && ((*ppu).scanline as i32) < 143
        && (*ctx).ime_pending == 0
        && (*ctx).ppu_trace_file.is_null()
        && (*ctx).trace_file.is_null()
        && !gbrt_trace_enabled
        && gbrt_instruction_limit == 0
        && (*ctx).control.bytes.single_step_mode == 0
        && (*ctx).cycles == (*ctx).last_sync_cycles
}

#[inline]
unsafe fn limit_halt_cycles(
    ctx: *mut GBContext,
    run_start: u32,
    max_cycles: u32,
    mut cycles: u32,
) -> u32 {
    if max_cycles > 0 && max_cycles != u32::MAX {
        let elapsed: u32 = (*ctx).cycles.wrapping_sub(run_start);
        if elapsed >= max_cycles {
            return 4;
        }
        let remaining: u32 = max_cycles.wrapping_sub(elapsed);
        if cycles > remaining {
            cycles = remaining & !3;
            if cycles == 0 {
                cycles = remaining;
            }
        }
    }
    cycles
}

#[inline]
unsafe fn halt_vblank_span(
    ctx: *mut GBContext,
    ppu: *const GBPPU,
    run_start: u32,
    max_cycles: u32,
) -> Option<u32> {
    if gbrt_benchmark_fast_tick_enabled as i32 != 0
        && *(*ctx).io.add(0x80) as i32 & 0x1f == 0x1
        && *(*ctx).io.add(0xf) as i32 & 0x1 == 0
    {
        let line_progress = match (*ppu).mode {
            PPU_MODE_OAM => (*ppu).mode_cycles,
            PPU_MODE_DRAW => 80u32.wrapping_add((*ppu).mode_cycles),
            PPU_MODE_HBLANK => {
                ((80 + i32::from((*ppu).mode3_length)) as u32).wrapping_add((*ppu).mode_cycles)
            }
            PPU_MODE_VBLANK => (*ppu).mode_cycles,
            _ => 0,
        };
        if line_progress < 456 && ((*ppu).scanline as i32) < 154 {
            const FRAME_CYCLES: u32 = 154 * 456;
            const VBLANK_START: u32 = 144 * 456;
            let frame_pos: u32 = ((*ppu).scanline as u32)
                .wrapping_mul(456)
                .wrapping_add(line_progress);
            let cycles_until_vblank: u32 = if frame_pos < VBLANK_START {
                VBLANK_START.wrapping_sub(frame_pos)
            } else {
                FRAME_CYCLES
                    .wrapping_sub(frame_pos)
                    .wrapping_add(VBLANK_START)
            };
            if cycles_until_vblank > 0 {
                return Some(limit_halt_cycles(
                    ctx,
                    run_start,
                    max_cycles,
                    (cycles_until_vblank & !3).max(4),
                ));
            }
        }
    }
    None
}

#[inline]
unsafe fn halt_mode_target(ppu: *const GBPPU) -> u32 {
    // LY changes four dots into the last VBlank line.
    match (*ppu).mode {
        PPU_MODE_OAM => 80,
        PPU_MODE_DRAW => (*ppu)
            .mode_cycles
            .wrapping_add(u32::from((*ppu).draw_startup))
            .wrapping_add(u32::from((*ppu).draw_stall))
            .wrapping_add((160 - i32::from((*ppu).draw_x)) as u32),
        PPU_MODE_HBLANK => u32::from((*ppu).hblank_length),
        PPU_MODE_VBLANK => {
            if i32::from((*ppu).scanline) == 153 && (*ppu).mode_cycles < 4 {
                4
            } else {
                456
            }
        }
        _ => 0,
    }
}

#[inline]
unsafe fn halt_has_pending_work(ctx: *mut GBContext) -> bool {
    *(*ctx).io.add(0x7) as i32 & 0x4 != 0
        || (*ctx).tima_reload_pending as i32 > 0
        || (*ctx).dma.pending as i32 != 0
        || (*ctx).dma.active as i32 != 0
        || (*ctx).serial_transfer.active as i32 != 0
}
