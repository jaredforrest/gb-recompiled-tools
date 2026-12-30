#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
unsafe extern "C" fn audio_advance(ctx: *mut GBContext, apu: *mut GBAudio, mut cycles: u32) {
    if cycles >= 384
        && cycles <= 8192
        && ((cfg!(audio_worker) && ctx.is_null())
            || (*ctx).callbacks.on_audio_sample
                == Some(ink_sample as unsafe extern "C" fn(*mut GBContext, i16, i16) -> ()))
        && !g_audio_debug_enabled
        && !g_audio_debug_trace_enabled
    {
        s3_audio_block(ctx, apu, cycles as u32);
        return;
    }
    while cycles > 0 {
        let phase_until_sample: u32 = 4194304u32.wrapping_sub((*apu).sample_phase);
        let mut cycles_until_sample: u32 = phase_until_sample
            .wrapping_add(44100u32)
            .wrapping_sub(1u32)
            .wrapping_div(44100);
        if cycles_until_sample == 0 {
            cycles_until_sample = 1;
        }
        let step: u32 = if cycles < cycles_until_sample {
            cycles
        } else {
            cycles_until_sample
        };
        audio_step_channels(&mut *apu, step);
        (*apu).sample_timer = (*apu).sample_timer.wrapping_add(step);
        (*apu).sample_phase =
            ((*apu).sample_phase as u32).wrapping_add(step.wrapping_mul(44100) as u32) as u32;
        cycles = cycles.wrapping_sub(step);
        if (*apu).sample_phase >= 4194304 {
            (*apu).sample_phase = ((*apu).sample_phase as u32).wrapping_sub(4194304) as u32;
            audio_emit_sample(ctx, apu);
        }
    }
}
#[no_mangle]
pub unsafe extern "C" fn gb_audio_step(ctx: *mut GBContext, cycles: u32) {
    let apu: *mut GBAudio = if !ctx.is_null() {
        (*ctx).apu as *mut GBAudio
    } else {
        ::core::ptr::null_mut::<GBAudio>()
    };
    if apu.is_null() || (*apu).nr52 as i32 & 0x80 == 0 || cycles == 0 {
        return;
    }
    audio_advance(ctx, apu, cycles);
}
unsafe extern "C" fn audio_cpu_to_system_cycles(
    cpu_cycles: u32,
    double_speed: bool,
    remainder: *mut u8,
) -> u32 {
    if !double_speed {
        return cpu_cycles;
    }
    let system_cycles: u32 = cpu_cycles.wrapping_add(*remainder as u32 & 1) >> 1;
    *remainder = ((*remainder as u32).wrapping_add(cpu_cycles) & 1) as u8;
    return system_cycles;
}
#[no_mangle]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
pub unsafe extern "C" fn gb_audio_step_timed(
    ctx: *mut GBContext,
    old_div: u16,
    cpu_cycles: u32,
    double_speed: bool,
    system_cycle_remainder: u8,
) {
    #[cfg(floor_probe)]
    if super::gbrt::app::stage() < 3 { return; }
    let apu: *mut GBAudio = if !ctx.is_null() {
        (*ctx).apu as *mut GBAudio
    } else {
        ::core::ptr::null_mut::<GBAudio>()
    };
    advance_interval(
        ctx,
        apu,
        old_div,
        cpu_cycles,
        double_speed,
        system_cycle_remainder,
    );
}
