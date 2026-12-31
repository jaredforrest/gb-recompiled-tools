// A zero deadline requires immediate synchronization. u32::MAX means
// no scheduled event. Audio keeps its own deadline in system cycles
// and saves the divider phase from the first deferred CPU tick.

#[no_mangle]
pub unsafe extern "C" fn gbrt_cycles_until_next_event(ctx: *const GBContext) -> u32 {
    #[cfg(ppu_window)]
    if VIDEO_PREFIX != 0 { return 0; }
    #[cfg(video_events)]
    if video_events::active() { return 0; }
    if immediate_sync_required(ctx) {
        return 0;
    }
    if (*ctx).ime != 0 && (*(*ctx).io.add(0xf) & *(*ctx).io.add(0x80)) & 0x1f != 0 {
        return 0;
    }
    let mut deadline: u32 = u32::MAX;
    if (*ctx).run_cycle_budget > 0 {
        let elapsed: u32 = (*ctx).cycles.wrapping_sub((*ctx).run_cycle_budget_start);
        if elapsed >= (*ctx).run_cycle_budget {
            return 0;
        }
        deadline = (*ctx).run_cycle_budget.wrapping_sub(elapsed);
    }
    if (*ctx).tima_reload_pending != 0 {
        deadline = deadline.min(1);
    } else if *(*ctx).io.add(TAC) & ENABLE != 0 {
        let period: u32 = (gb_timer_mask(*(*ctx).io.add(TAC)) as u32) << 1;
        let phase: u32 = u32::from((*ctx).div_counter) & period.wrapping_sub(1);
        deadline = deadline.min(period.wrapping_sub(phase));
    }
    if !(*ctx).ppu.is_null() {
        deadline = deadline.min(ppu_cycles_until_next_event((*ctx).ppu as *const GBPPU, ctx));
    }
    transfer_deadline(ctx, deadline)
}

include!("deadlines/audio.rs");

#[inline]
unsafe fn immediate_sync_required(ctx: *const GBContext) -> bool {
    ctx.is_null()
        || (*ctx).control.bytes.stopped != 0
        || (*ctx).frame_done != 0
        || (*ctx).control.bytes.single_step_mode != 0
        || (*ctx).halted != 0
        || (*ctx).halt_bug != 0
        || (*ctx).stop_mode_active != 0
        || (*ctx).ime_pending != 0
        || (*ctx).cgb_double_speed != 0
        || gbrt_benchmark_fast_tick_enabled
        || (*ctx).last_sync_cycles != (*ctx).cycles
        || gbrt_instruction_limit > 0
        || gbrt_trace_enabled
        || !(*ctx).trace_file.is_null()
        || !(*ctx).ppu_trace_file.is_null()
}

#[inline]
unsafe fn transfer_deadline(ctx: *const GBContext, mut deadline: u32) -> u32 {
    if (*ctx).hdma.cpu_stall_cycles != 0 {
        return 0;
    }
    if (*ctx).dma.pending != 0 {
        if (*ctx).dma.startup_delay == 0 {
            return 0;
        }
        deadline = deadline.min(u32::from((*ctx).dma.startup_delay));
    }
    if (*ctx).dma.active != 0 {
        if (*ctx).dma.cycles_remaining == 0 {
            return 0;
        }
        let mut until_byte: u32 = u32::from((*ctx).dma.cycles_remaining) % 4;
        if until_byte == 0 {
            until_byte = 4;
        }
        deadline = deadline.min(until_byte);
    }
    if (*ctx).serial_transfer.active != 0 {
        if (*ctx).serial_transfer.cycles_remaining == 0 {
            return 0;
        }
        deadline = deadline.min((*ctx).serial_transfer.cycles_remaining);
    }
    deadline
}
