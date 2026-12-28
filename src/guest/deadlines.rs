// A zero deadline requires immediate synchronization. u32::MAX means
// no scheduled event. Audio keeps its own deadline in system cycles
// and saves the divider phase from the first deferred CPU tick.

#[no_mangle]
pub unsafe extern "C" fn gbrt_cycles_until_next_event(ctx: *const GBContext) -> u32 {
    if ctx.is_null()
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
    {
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

#[no_mangle]
pub unsafe extern "C" fn gbrt_audio_sync(ctx: *mut GBContext) {
    #[cfg(audio_worker)]
    super::audio_job::finish();
    if ctx.is_null() || (*ctx).apu.is_null() || (*ctx).audio_pending_cpu_cycles == 0 {
        return;
    }
    gb_audio_step_timed(
        ctx,
        (*ctx).audio_pending_old_div,
        (*ctx).audio_pending_cpu_cycles,
        (*ctx).audio_pending_double_speed != 0,
        (*ctx).audio_pending_system_cycle_remainder,
    );
    (*ctx).audio_pending_cpu_cycles = 0;
    (*ctx).audio_cycles_until_event = 0;
}
#[inline]
unsafe extern "C" fn capture_audio(c: *const GBContext) -> i32 {
    i32::from(
        (*c).callbacks.on_audio_sample == Some(ink_sample)
            && (*c).control.bytes.single_step_mode == 0
            && (*c).cgb_double_speed == 0
            && !gbrt_force_eager_audio
            && (*c).trace_file.is_null()
            && !gbrt_trace_enabled
            && (*c).config.model == GB_MODEL_DMG,
    )
}
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
unsafe extern "C" fn gbrt_audio_schedule(
    ctx: *mut GBContext,
    old_div: u16,
    cpu_cycles: u32,
    system_cycles: u32,
    double_speed: bool,
    system_cycle_remainder: u8,
) {
    if ctx.is_null() || (*ctx).apu.is_null() || cpu_cycles == 0 {
        return;
    }
    if gbrt_force_eager_audio {
        gbrt_audio_sync(ctx);
        gb_audio_step_timed(
            ctx,
            old_div,
            cpu_cycles,
            double_speed,
            system_cycle_remainder,
        );
        return;
    }
    if (*ctx).audio_pending_cpu_cycles == 0 {
        // During a handoff the APU was powered on and its power bit
        // cannot change without a synchronous bus access.
        #[cfg(audio_worker)]
        let deadline = if super::audio_job::pending() {
            32768
        } else { gb_audio_cycles_until_sample((*ctx).apu) };
        #[cfg(not(audio_worker))]
        let deadline = gb_audio_cycles_until_sample((*ctx).apu);
        if deadline == u32::MAX {
            return;
        }
        (*ctx).audio_pending_old_div = old_div;
        (*ctx).audio_pending_system_cycle_remainder = system_cycle_remainder & 1;
        (*ctx).audio_pending_double_speed = u8::from(double_speed);
        (*ctx).audio_cycles_until_event = if capture_audio(ctx) != 0 {
            32768
        } else {
            deadline
        };
    } else if (*ctx).audio_pending_double_speed != u8::from(double_speed) {
        gbrt_audio_sync(ctx);
        gbrt_audio_schedule(
            ctx,
            old_div,
            cpu_cycles,
            system_cycles,
            double_speed,
            system_cycle_remainder,
        );
        return;
    }
    (*ctx).audio_pending_cpu_cycles = (*ctx).audio_pending_cpu_cycles.wrapping_add(cpu_cycles);
    if system_cycles >= (*ctx).audio_cycles_until_event {
        #[cfg(audio_worker)]
        if !double_speed && (*ctx).audio_pending_cpu_cycles >= 32768 && capture_audio(ctx) != 0 {
            super::audio_job::offer(ctx);
            return;
        }
        gbrt_audio_sync(ctx);
    } else {
        (*ctx).audio_cycles_until_event =
            (*ctx).audio_cycles_until_event.wrapping_sub(system_cycles);
    };
}
