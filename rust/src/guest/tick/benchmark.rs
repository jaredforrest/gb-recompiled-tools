#[inline]
unsafe fn benchmark_tick_ready(ctx: *mut GBContext, cycles: u32) -> bool {
    i32::from(gbrt_benchmark_fast_tick_enabled) != 0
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
}

#[inline]
unsafe fn advance_benchmark_tick(ctx: *mut GBContext) {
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
}

#[inline]
unsafe fn benchmark_devices(ctx: *mut GBContext, cycles: u32, cpu_cycles: u32) {
    gb_add_cycles(ctx, cycles);
    if (*ctx).dma.pending != 0 || (*ctx).dma.active != 0 {
        gb_dma_tick(ctx, cpu_cycles);
    }
    if (*ctx).serial_transfer.active != 0 {
        gb_serial_tick(ctx, cpu_cycles);
    }
    gb_timer_tick(ctx, cpu_cycles);
    if ((*ctx).cycles & 0x3ff) < cycles
        || (*ctx).ime != 0 && *(*ctx).io.add(0xf) as i32 & *(*ctx).io.add(0x80) as i32 & 0x1f != 0
    {
        gb_sync(ctx);
        let interrupt_pending: bool =
            (*ctx).ime != 0 && *(*ctx).io.add(0xf) as i32 & *(*ctx).io.add(0x80) as i32 & 0x1f != 0;
        if (*ctx).frame_done != 0 || i32::from(interrupt_pending) != 0 {
            (*ctx).control.bytes.stopped = 1;
        }
    }
    if (*ctx).ime_pending != 0 {
        (*ctx).ime = 1;
        (*ctx).ime_pending = 0;
    }
}

#[inline]
unsafe fn trace_device_tick(ctx: *mut GBContext) {
    static mut last_log: u32 = 0;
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
}
