// Divider falling edges clock TIMA. The reload byte is part of saved state:
// low bits count down, and bit 7 marks the four-cycle write collision window.
const DIV: usize = 4;
const TIMA: usize = 5;
const TMA: usize = 6;
const TAC: usize = 7;
const TIMER_IRQ: u8 = 4;
const ENABLE: u8 = 4;
const RELOADING: u8 = 0x80;
const RELOAD_DELAY: u8 = 4;

fn gb_timer_mask(tac: u8) -> u16 {
    #[allow(non_upper_case_globals)]
    static masks: [u16; 4] = [1 << 9, 1 << 3, 1 << 5, 1 << 7];
    masks[usize::from(tac & 3)]
}

unsafe fn timer_input(ctx: *const GBContext, tac: u8) -> bool {
    tac & ENABLE != 0 && (*ctx).div_counter & gb_timer_mask(tac) != 0
}

unsafe fn gb_timer_increment(ctx: *mut GBContext) {
    if *(*ctx).io.add(TIMA) == u8::MAX {
        *(*ctx).io.add(TIMA) = 0;
        (*ctx).tima_reload_pending = RELOAD_DELAY;
    } else {
        *(*ctx).io.add(TIMA) = (*(*ctx).io.add(TIMA)).wrapping_add(1);
    }
}

// Keep the widened bit tests and wrapping countdown. Narrow tests change
// branch selection in the Xtensa scalar and inlined timer paths.
unsafe fn advance_reload(ctx: *mut GBContext) {
    let mut state = (*ctx).tima_reload_pending;
    if state == 0 {
        return;
    }
    if u32::from(state) & u32::from(RELOADING) != 0 {
        let left = state & !RELOADING;
        (*ctx).tima_reload_pending = if left > 1 { RELOADING | (left - 1) } else { 0 };
        return;
    }
    state = state.wrapping_sub(1);
    if state == 0 {
        *(*ctx).io.add(TIMA) = *(*ctx).io.add(TMA);
        *(*ctx).io.add(0x0f) |= TIMER_IRQ;
        (*ctx).tima_reload_pending = RELOADING | RELOAD_DELAY;
    } else {
        (*ctx).tima_reload_pending = state;
    }
}

unsafe extern "C" fn gb_timer_tick_scalar(ctx: *mut GBContext, cycles: u32) {
    let mut cycle = 0;
    while cycle < cycles {
        advance_reload(ctx);
        let old = timer_input(ctx, *(*ctx).io.add(TAC));
        (*ctx).div_counter = (*ctx).div_counter.wrapping_add(1);
        let new = timer_input(ctx, *(*ctx).io.add(TAC));
        if i32::from(old) != 0 && !new {
            gb_timer_increment(ctx);
        }
        cycle += 1;
    }
    *(*ctx).io.add(DIV) = ((*ctx).div_counter >> 8) as u8;
}

// Batching must stop at every overflow. Tick the pending reload and its
// collision window one cycle at a time before resuming edge counting.
#[inline(always)]
unsafe fn drain_reload(ctx: *mut GBContext, mut remaining: u32) -> u32 {
    while remaining > 0 && (*ctx).tima_reload_pending != 0 {
        gb_timer_tick_scalar(ctx, 1);
        remaining -= 1;
    }
    remaining
}
unsafe fn gb_timer_tick_arithmetic(ctx: *mut GBContext, cycles: u32) {
    let mut remaining = cycles;
    remaining = drain_reload(ctx, remaining);
    while remaining > 0 {
        let tac = *(*ctx).io.add(TAC);
        if tac & ENABLE == 0 {
            (*ctx).div_counter = u32::from((*ctx).div_counter).wrapping_add(remaining) as u16;
            break;
        }
        let period = u32::from(gb_timer_mask(tac)) << 1;
        let phase = u32::from((*ctx).div_counter) & (period - 1);
        let first = period - phase;
        if remaining < first {
            (*ctx).div_counter = u32::from((*ctx).div_counter).wrapping_add(remaining) as u16;
            break;
        }
        let edges = 1 + (remaining - first) / period;

        let until_overflow = 256 - u32::from(*(*ctx).io.add(TIMA));
        if edges < until_overflow {
            *(*ctx).io.add(TIMA) += edges as u8;
            (*ctx).div_counter = u32::from((*ctx).div_counter).wrapping_add(remaining) as u16;
            break;
        }
        let elapsed = first + (until_overflow - 1) * period;
        (*ctx).div_counter = u32::from((*ctx).div_counter).wrapping_add(elapsed) as u16;
        remaining -= elapsed;
        *(*ctx).io.add(TIMA) = 0;
        (*ctx).tima_reload_pending = RELOAD_DELAY;
        remaining = drain_reload(ctx, remaining);
    }
    *(*ctx).io.add(DIV) = ((*ctx).div_counter >> 8) as u8;
}
#[cfg_attr(all(target_arch = "xtensa", hot_iram), link_section = ".iram1")]
unsafe extern "C" fn gb_timer_tick(ctx: *mut GBContext, cycles: u32) {
    if gbrt_force_scalar_timer {
        gb_timer_tick_scalar(ctx, cycles)
    } else {
        gb_timer_tick_arithmetic(ctx, cycles)
    }
}
unsafe extern "C" fn gb_timer_write_div(ctx: *mut GBContext) {
    gbrt_audio_sync(ctx);
    let old = (*ctx).div_counter;
    let falling = timer_input(ctx, *(*ctx).io.add(TAC));
    (*ctx).div_counter = 0;
    *(*ctx).io.add(DIV) = 0;
    if !(*ctx).apu.is_null() {
        gb_audio_div_reset((*ctx).apu, old, (*ctx).cgb_double_speed != 0);
    }
    if falling {
        gb_timer_increment(ctx);
    }
}
unsafe fn timer_write_counter(ctx: *mut GBContext, value: u8) {
    if u32::from((*ctx).tima_reload_pending) & u32::from(RELOADING) == 0 {
        *(*ctx).io.add(TIMA) = value;
        (*ctx).tima_reload_pending = 0;
    }
}
unsafe fn timer_write_modulo(ctx: *mut GBContext, value: u8) {
    *(*ctx).io.add(TMA) = value;
    if u32::from((*ctx).tima_reload_pending) & u32::from(RELOADING) != 0 {
        *(*ctx).io.add(TIMA) = value;
    }
}
unsafe extern "C" fn gb_timer_write_tac(ctx: *mut GBContext, value: u8) {
    let old = *(*ctx).io.add(TAC);

    let was_high = timer_input(ctx, old);
    let high = timer_input(ctx, value);
    let mask = gb_timer_mask(value);
    let enable_on_fall = old & ENABLE == 0
        && value & ENABLE != 0
        && (u32::from((*ctx).div_counter).wrapping_sub(1) as u16) & mask != 0
        && (*ctx).div_counter & mask == 0;
    let cgb_disable =
        i32::from(gb_is_cgb_hardware(ctx)) != 0 && old & ENABLE != 0 && value & ENABLE == 0;
    if (i32::from(was_high) != 0 && !high && !cgb_disable) || i32::from(enable_on_fall) != 0 {
        gb_timer_increment(ctx);
    }
    *(*ctx).io.add(TAC) = value;
}
