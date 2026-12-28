// DMA, serial and DIV use CPU clocks. The RTC and PPU use system clocks.
// In double speed, carry an odd half-cycle into the next tick. Keep the
// widened flag tests for the Xtensa instruction sequence.

#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
unsafe extern "C" fn s3_tick_devices(ctx: *mut GBContext, cycles: u32) {
    static mut last_log: u32 = 0;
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
    if i32::from(gbrt_benchmark_fast_tick_enabled) != 0
        && cycles == 4
        && (*ctx).cgb_double_speed == 0
        && (*ctx).dma.pending == 0
        && (*ctx).dma.active == 0
        && (*ctx).serial_transfer.active == 0
        && *(*ctx).io.add(TAC) & ENABLE == 0
        && (*ctx).tima_reload_pending == 0
        && (*ctx).cycles.wrapping_add(4) & 0x3ff >= 4
        && !((*ctx).ime != 0
            && *(*ctx).io.add(0xf) as i32 & *(*ctx).io.add(0x80) as i32 & 0x1f != 0)
    {
        (*ctx).cycles = (*ctx).cycles.wrapping_add(4);
        (*ctx).total_cycles = (*ctx).total_cycles.wrapping_add(4);
        (*ctx).frame_cycles = (*ctx).frame_cycles.wrapping_add(4);
        if (*ctx).run_cycle_budget > 0
            && (*ctx).cycles.wrapping_sub((*ctx).run_cycle_budget_start) >= (*ctx).run_cycle_budget
        {
            (*ctx).control.bytes.stopped = 1;
        }
        if (*ctx).lcd_off_active != 0 {
            (*ctx).frame_lcd_off_cycles = (*ctx).frame_lcd_off_cycles.wrapping_add(4);
            (*ctx).total_lcd_off_cycles = (*ctx).total_lcd_off_cycles.wrapping_add(4);
        }
        (*ctx).div_counter = ((*ctx).div_counter as i32 + 4) as u16;
        *(*ctx).io.add(DIV) = ((*ctx).div_counter >> 8) as u8;
        if (*ctx).ime_pending != 0 {
            (*ctx).ime = 1;
            (*ctx).ime_pending = 0;
        }
        return;
    }
    if i32::from(gbrt_benchmark_fast_tick_enabled) != 0 && (*ctx).cgb_double_speed == 0 {
        gb_add_cycles(ctx, cycles);
        if (*ctx).dma.pending != 0 || (*ctx).dma.active != 0 {
            gb_dma_tick(ctx, cpu_cycles);
        }
        if (*ctx).serial_transfer.active != 0 {
            gb_serial_tick(ctx, cpu_cycles);
        }
        gb_timer_tick(ctx, cpu_cycles);
        if ((*ctx).cycles & 0x3ff) < cycles
            || (*ctx).ime != 0
                && *(*ctx).io.add(0xf) as i32 & *(*ctx).io.add(0x80) as i32 & 0x1f != 0
        {
            gb_sync(ctx);
            let interrupt_pending: bool = (*ctx).ime != 0
                && *(*ctx).io.add(0xf) as i32 & *(*ctx).io.add(0x80) as i32 & 0x1f != 0;
            if (*ctx).frame_done != 0 || i32::from(interrupt_pending) != 0 {
                (*ctx).control.bytes.stopped = 1;
            }
        }
        if (*ctx).ime_pending != 0 {
            (*ctx).ime = 1;
            (*ctx).ime_pending = 0;
        }
        return;
    }
    if gbrt_instruction_limit > 0 {
        gbrt_instruction_count = gbrt_instruction_count.wrapping_add(1);
        if gbrt_instruction_count >= gbrt_instruction_limit {
            printf(
                b"Instruction limit reached (%llu)\n\0" as *const u8 as *const ::core::ffi::c_char,
                gbrt_instruction_limit as ::core::ffi::c_ulonglong,
            );
            if let Some(on_limit) = gbrt_instruction_limit_callback {
                on_limit();
            }
            exit(0);
        }
    }
    if i32::from(gbrt_trace_enabled) != 0 && (*ctx).cycles.wrapping_sub(last_log) >= 10000 {
        last_log = (*ctx).cycles;
        fprintf(
            stderr,
            b"[TICK] Cycles: %u, PC: 0x%04X, IME: %d, IF: 0x%02X, IE: 0x%02X\n\0" as *const u8
                as *const ::core::ffi::c_char,
            (*ctx).cycles,
            (*ctx).pc as i32,
            (*ctx).ime as i32,
            *(*ctx).io.add(0xf) as i32,
            *(*ctx).io.add(0x80) as i32,
        );
    }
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
    if system_cycles > 0 {
        gb_sync(ctx);
    }
    let interrupt_pending: bool =
        (*ctx).ime != 0 && *(*ctx).io.add(0xf) as i32 & *(*ctx).io.add(0x80) as i32 & 0x1f != 0;
    if (*ctx).frame_done != 0 || i32::from(interrupt_pending) != 0 {
        (*ctx).control.bytes.stopped = 1;
    }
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
    if (*ctx).ime_pending != 0 {
        (*ctx).ime = 1;
        (*ctx).ime_pending = 0;
    }
}
