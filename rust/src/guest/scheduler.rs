// CPU run budgets, interrupt wake-up, HALT and STOP. The context belongs to one emulation core.

unsafe extern "C" fn gb_stop_should_resume(ctx: *mut GBContext) -> bool {
    if ctx.is_null() || (*ctx).stop_mode_active == 0 {
        return false;
    }
    if *(*ctx).io.add(0xf) as i32 & *(*ctx).io.add(0x80) as i32 & 0x1f != 0 {
        return true;
    }
    return gb_read8(ctx, 0xff00) as i32 & 0xf != 0xf;
}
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
    if *(*ctx).io.add(0x7) as i32 & 0x4 != 0
        || (*ctx).tima_reload_pending as i32 > 0
        || (*ctx).dma.pending as i32 != 0
        || (*ctx).dma.active as i32 != 0
        || (*ctx).serial_transfer.active as i32 != 0
    {
        return cycles;
    }
    let ppu: *const GBPPU = (*ctx).ppu as *const GBPPU;
    if *(*ctx).io.add(0x80) as i32 & 2 == 0
        && (*ppu).lcd_startup_phase == 0
        && ((*ppu).scanline as i32) < 143
        && (*ctx).ime_pending == 0
        && (*ctx).ppu_trace_file.is_null()
        && (*ctx).trace_file.is_null()
        && !gbrt_trace_enabled
        && gbrt_instruction_limit == 0
        && (*ctx).control.bytes.single_step_mode == 0
        && (*ctx).cycles == (*ctx).last_sync_cycles
    {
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
                cycles = cycles_until_vblank & !3;
                if cycles == 0 {
                    cycles = 4;
                }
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
                return cycles;
            }
        }
    }
    // LY changes four dots into the last VBlank line.
    let target = match (*ppu).mode {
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
    };
    if target > (*ppu).mode_cycles {
        cycles = target.wrapping_sub((*ppu).mode_cycles);
        cycles = (cycles as u32 & !3) as u32;
        if cycles == 0 {
            cycles = 4;
        }
    }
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
include!("tick.rs");
include!("interrupts.rs");
#[no_mangle]
pub unsafe extern "C" fn gb_run_frame(ctx: *mut GBContext) -> u32 {
    gb_reset_frame(ctx);
    gb_run_cycles(ctx, 0)
}
#[no_mangle]
pub static mut s3_step_cycles: u32 = 0;
#[no_mangle]
pub static mut s3_halt_cycles: u32 = 0;
#[inline(always)]
unsafe fn irq_pending(c: *const GBContext) -> bool {
    *(*c).io.add(15) & *(*c).io.add(128) & 31 != 0
}

#[no_mangle]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
pub unsafe extern "C" fn gb_run_cycles(ctx: *mut GBContext, max_cycles: u32) -> u32 {
    let start = (*ctx).cycles;
    // Host calls can nest. A bounded run restores the previous deadline.
    let previous = ((*ctx).run_cycle_budget, (*ctx).run_cycle_budget_start);
    let bounded = !matches!(max_cycles, 0 | u32::MAX);
    if bounded {
        (*ctx).run_cycle_budget = max_cycles;
        (*ctx).run_cycle_budget_start = start;
    }
    while (*ctx).frame_done == 0
        && (max_cycles == 0 || (*ctx).cycles.wrapping_sub(start) < max_cycles)
    {
        if (*ctx).ime != 0 && irq_pending(ctx) {
            gb_handle_interrupts(ctx)
        }
        // Interrupt handling can change IF and IE. Re-read them before waking.
        if (*ctx).halted != 0 && irq_pending(ctx) {
            (*ctx).halted = 0
        }
        (*ctx).control.bytes.stopped = 0;
        if (*ctx).stop_mode_active != 0 {
            if !gb_stop_should_resume(ctx) {
                gb_tick(ctx, 4);
                gb_sync(ctx);
                continue;
            }
            (*ctx).stop_mode_active = 0;
        }
        if (*ctx).halted != 0 {
            let wait = gb_halt_fast_forward_cycles(ctx, start, max_cycles);
            s3_halt_cycles = s3_halt_cycles.wrapping_add(wait);
            gb_tick(ctx, wait);
        } else {
            let before = (*ctx).cycles;
            gb_step(ctx);
            s3_step_cycles = s3_step_cycles.wrapping_add((*ctx).cycles.wrapping_sub(before));
        }
    }
    if capture_audio(ctx) != 0 {
        gbrt_audio_sync(ctx)
    }
    if bounded {
        ((*ctx).run_cycle_budget, (*ctx).run_cycle_budget_start) = previous;
    }
    (*ctx).cycles.wrapping_sub(start)
}
#[no_mangle]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
pub unsafe extern "C" fn gb_step(ctx: *mut GBContext) -> u32 {
    if gbrt_instruction_limit > 0 && {
        gbrt_instruction_count = gbrt_instruction_count.wrapping_add(1);
        gbrt_instruction_count >= gbrt_instruction_limit
    } {
        printf(
            b"Instruction limit reached (%llu)\n\0" as *const u8 as *const ::core::ffi::c_char,
            gbrt_instruction_limit as ::core::ffi::c_ulonglong,
        );
        if let Some(callback) = gbrt_instruction_limit_callback {
            callback();
        }
        exit(0);
    }
    // The interpreter owns the suppressed PC increment. The runner
    // accounts for this path from the context cycle delta.
    if (*ctx).halt_bug != 0 {
        gb_interpret(ctx, (*ctx).pc);
        return 0;
    }
    let start: u32 = (*ctx).cycles;
    // The dispatcher may reserve CPU-only cycles. Always drain them on exit.
    s3_cpu.dispatch = ctx;
    gb_dispatch(ctx, (*ctx).pc);
    s3_leave(ctx);
    s3_cpu.dispatch = ::core::ptr::null_mut::<GBContext>();
    (*ctx).cycles.wrapping_sub(start)
}
#[no_mangle]
pub unsafe extern "C" fn gb_debug_step(ctx: *mut GBContext, mode: GBExecutionMode) -> u32 {
    let start: u32 = (*ctx).cycles;
    gb_handle_interrupts(ctx);
    if (*ctx).halted != 0 && irq_pending(ctx) {
        (*ctx).halted = 0;
    }
    (*ctx).control.bytes.stopped = 0;
    if (*ctx).stop_mode_active != 0 {
        if gb_stop_should_resume(ctx) {
            (*ctx).stop_mode_active = 0;
        } else {
            gb_tick(ctx, 4);
            return (*ctx).cycles.wrapping_sub(start);
        }
    }
    if (*ctx).halted != 0 {
        gb_tick(ctx, 4);
        return (*ctx).cycles.wrapping_sub(start);
    }
    let saved_single_step: u8 = (*ctx).control.bytes.single_step_mode;
    (*ctx).control.bytes.single_step_mode = 1;
    (*ctx).used_dispatch_fallback = 0;
    if mode == GB_EXECUTION_INTERPRETER || (*ctx).halt_bug != 0 {
        gb_interpret(ctx, (*ctx).pc);
    } else {
        gb_dispatch(ctx, (*ctx).pc);
    }
    (*ctx).control.bytes.single_step_mode = saved_single_step;
    (*ctx).cycles.wrapping_sub(start)
}
#[no_mangle]
pub unsafe extern "C" fn gb_reset_frame(ctx: *mut GBContext) {
    if (*ctx).frame_done as i32 != 0 || (*ctx).frame_cycles > 0 {
        (*ctx).completed_frames = (*ctx).completed_frames.wrapping_add(1);
    }
    (*ctx).frame_done = 0;
    (*ctx).frame_cycles = 0;
    (*ctx).frame_dispatch_fallbacks = 0;
    (*ctx).frame_first_fallback_bank = 0;
    (*ctx).frame_first_fallback_addr = 0;
    (*ctx).frame_last_fallback_bank = 0;
    (*ctx).frame_last_fallback_addr = 0;
    (*ctx).frame_interpreter_instructions = 0;
    (*ctx).frame_interpreter_cycles = 0;
    (*ctx).frame_lcd_off_cycles = 0;
    (*ctx).frame_lcd_transition_count = 0;
    (*ctx).frame_lcd_off_span_count = 0;
    if !(*ctx).ppu.is_null() {
        ppu_clear_frame_ready((*ctx).ppu as *mut GBPPU);
    }
}
#[no_mangle]
pub unsafe extern "C" fn gb_get_framebuffer(ctx: *mut GBContext) -> *const u32 {
    if !(*ctx).ppu.is_null() {
        return ppu_get_framebuffer((*ctx).ppu as *mut GBPPU);
    }
    return ::core::ptr::null::<u32>();
}
#[no_mangle]
pub unsafe extern "C" fn gb_stop(ctx: *mut GBContext) {
    if ctx.is_null() {
        return;
    }
    s3_leave(ctx);
    if gb_is_cgb_mode(ctx) as i32 != 0 && *(*ctx).io.add(0x4d) as i32 & 0x1 != 0 {
        gbrt_audio_sync(ctx);
        *(*ctx).io.add(0x4d) &= !1;
        (*ctx).cgb_double_speed = ((*ctx).cgb_double_speed as i32 ^ 1) as u8;
        (*ctx).control.bytes.stopped = 1;
        return;
    }
    (*ctx).stop_mode_active = 1;
    (*ctx).control.bytes.stopped = 1;
}
#[no_mangle]
pub unsafe extern "C" fn gb_frame_complete(ctx: *mut GBContext) -> bool {
    return (*ctx).frame_done as i32 != 0;
}
