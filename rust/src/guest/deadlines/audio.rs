const AUDIO_BATCH: u32 = if cfg!(early_mix) {
    8192
} else if cfg!(audio_stream) {
    16384
} else {
    32768
};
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
        if !start_audio_deadline(ctx, old_div, system_cycle_remainder, double_speed) {
            return;
        }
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
        if !double_speed
            && (*ctx).audio_pending_cpu_cycles >= AUDIO_BATCH
            && capture_audio(ctx) != 0
        {
            super::audio_job::offer(ctx);
            return;
        }
        gbrt_audio_sync(ctx);
    } else {
        (*ctx).audio_cycles_until_event =
            (*ctx).audio_cycles_until_event.wrapping_sub(system_cycles);
    };
}

#[inline]
unsafe fn start_audio_deadline(
    ctx: *mut GBContext,
    old_div: u16,
    system_cycle_remainder: u8,
    double_speed: bool,
) -> bool {
    // During a handoff the APU was powered on and its power bit
    // cannot change without a synchronous bus access.
    #[cfg(audio_worker)]
    let deadline = if super::audio_job::pending() {
        AUDIO_BATCH
    } else {
        gb_audio_cycles_until_sample((*ctx).apu)
    };
    #[cfg(not(audio_worker))]
    let deadline = gb_audio_cycles_until_sample((*ctx).apu);
    if deadline == u32::MAX {
        return false;
    }
    (*ctx).audio_pending_old_div = old_div;
    (*ctx).audio_pending_system_cycle_remainder = system_cycle_remainder & 1;
    (*ctx).audio_pending_double_speed = u8::from(double_speed);
    (*ctx).audio_cycles_until_event = if capture_audio(ctx) != 0 {
        AUDIO_BATCH
    } else {
        deadline
    };
    true
}
