// DMA, serial and DIV use CPU clocks. The RTC and PPU use system clocks.
// In double speed, carry an odd half-cycle into the next tick. Keep the
// widened flag tests for the Xtensa instruction sequence.

#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
unsafe extern "C" fn s3_tick_devices(ctx: *mut GBContext, cycles: u32) {
    #[cfg(stream_clock)]
    if clock_tick(ctx, cycles) { return; }
    tick_general(ctx, cycles);
}

#[inline(always)]
unsafe fn tick_general(ctx: *mut GBContext, cycles: u32) {
    let cpu_cycles = cycles;
    let mut system_cycles = cycles;
    let previous_system_cycle_remainder = (*ctx).cgb_system_cycle_remainder & 1;
    if (*ctx).cgb_double_speed != 0 {
        let previous_remainder = previous_system_cycle_remainder;
        system_cycles = (cycles >> 1).wrapping_add(
            (if cycles & 1 != 0 && previous_remainder != 0 {
                1
            } else {
                0
            }),
        );
        (*ctx).cgb_system_cycle_remainder = previous_remainder ^ (cycles & 1) as u8;
    } else {
        (*ctx).cgb_system_cycle_remainder = 0;
    }
    if benchmark_tick_ready(ctx, cycles) {
        advance_benchmark_tick(ctx);
        return;
    }
    if i32::from(gbrt_benchmark_fast_tick_enabled) != 0 && (*ctx).cgb_double_speed == 0 {
        benchmark_devices(ctx, cycles, cpu_cycles);
        return;
    }
    trace_device_tick(ctx);
    advance_devices(ctx, system_cycles, cpu_cycles);
    let old_div = tick_divider(ctx, cpu_cycles);
    #[cfg(audio_prefix)]
    let (old_div, cpu_cycles, system_cycles_audio) = audio_suffix(old_div, cpu_cycles, system_cycles);
    #[cfg(not(audio_prefix))]
    let system_cycles_audio = system_cycles;
    #[cfg(ppu_worker)]
    let parallel = parallel_devices(ctx, system_cycles, old_div);
    #[cfg(not(ppu_worker))]
    let parallel = false;
    let overlap = !parallel && overlap_audio(ctx, system_cycles);
    if overlap {
        advance_tick_audio(ctx, old_div, cpu_cycles, system_cycles_audio, previous_system_cycle_remainder);
    }
    if !parallel && system_cycles > 0 {
        gb_sync(ctx);
    }
    stop_on_frame_or_interrupt(ctx);
    if !parallel && !overlap {
        advance_tick_audio(ctx, old_div, cpu_cycles, system_cycles_audio, previous_system_cycle_remainder);
    }
    if (*ctx).ime_pending != 0 {
        (*ctx).ime = 1;
        (*ctx).ime_pending = 0;
    }
}

#[inline(always)]
unsafe fn tick_divider(ctx: *mut GBContext, cpu_cycles: u32) -> u16 {
    let old_div: u16 = (*ctx).div_counter;
    if *(*ctx).io.add(TAC) & ENABLE == 0
        && (*ctx).tima_reload_pending == 0
        && !gbrt_force_scalar_timer
    {
        (*ctx).div_counter = ((*ctx).div_counter as u32).wrapping_add(cpu_cycles) as u16;
        *(*ctx).io.add(DIV) = ((*ctx).div_counter >> 8) as u8;
    } else {
        gb_timer_tick(ctx, cpu_cycles);
    }
    old_div
}

#[inline(always)]
unsafe fn overlap_audio(ctx: *const GBContext, system_cycles: u32) -> bool {
    // A long DMG HALT already reserves the whole interval. After DMA,
    // serial and DIV have advanced, the APU can run concurrently with
    // PPU catch-up. Exclude tracing and any reentrant HDMA stall.
    cfg!(all(audio_stream, early_audio))
        && system_cycles >= 8192
        && (*ctx).halted != 0
        && (*ctx).hdma.cpu_stall_cycles == 0
        && (*ctx).ppu_trace_file.is_null()
        && capture_audio(ctx) != 0
}

#[inline]
unsafe fn advance_devices(ctx: *mut GBContext, system_cycles: u32, cpu_cycles: u32) {
    gb_add_cycles(ctx, system_cycles);
    if i32::from((*ctx).rtc.active) != 0
        && !(*ctx).rom.is_null()
        && (*ctx).rom_size > 0x147
        && gb_cart_type_has_rtc(*(*ctx).rom.add(0x147)) as i32 != 0
    {
        gb_rtc_tick(ctx, system_cycles);
    }
    if (*ctx).dma.pending != 0 || (*ctx).dma.active != 0 {
        gb_dma_tick(ctx, cpu_cycles);
    }
    if (*ctx).serial_transfer.active != 0 {
        gb_serial_tick(ctx, cpu_cycles);
    }
}

#[inline]
unsafe fn advance_tick_audio(
    ctx: *mut GBContext,
    old_div: u16,
    cpu_cycles: u32,
    system_cycles: u32,
    previous_system_cycle_remainder: u8,
) {
    if (*ctx).audio_pending_cpu_cycles != 0
        && (*ctx).audio_pending_double_speed == 0
        && (*ctx).cgb_double_speed == 0
        && system_cycles < (*ctx).audio_cycles_until_event
        && !gbrt_force_eager_audio
        && !(*ctx).apu.is_null()
        && cpu_cycles != 0
    {
        (*ctx).audio_pending_cpu_cycles = (*ctx).audio_pending_cpu_cycles.wrapping_add(cpu_cycles);
        (*ctx).audio_cycles_until_event =
            (*ctx).audio_cycles_until_event.wrapping_sub(system_cycles);
    } else {
        gbrt_audio_schedule(
            ctx,
            old_div,
            cpu_cycles,
            system_cycles,
            (*ctx).cgb_double_speed != 0,
            previous_system_cycle_remainder,
        );
    }
}
include!("tick/benchmark.rs");

#[cfg(ppu_worker)]
include!("tick/parallel.rs");

#[inline(always)]
unsafe fn stop_on_frame_or_interrupt(ctx: *mut GBContext) {
    let interrupt_pending: bool =
        (*ctx).ime != 0 && *(*ctx).io.add(0xf) as i32 & *(*ctx).io.add(0x80) as i32 & 0x1f != 0;
    if (*ctx).frame_done != 0 || i32::from(interrupt_pending) != 0 {
        (*ctx).control.bytes.stopped = 1;
    }
}

#[cfg(stream_clock)]
include!("tick/stable.rs");
