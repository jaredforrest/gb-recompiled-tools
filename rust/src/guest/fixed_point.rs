// Only repeat a complete, unchanged CPU and RAM snapshot within the same device window. A commit invalidates the sample.
#[no_mangle]
pub unsafe extern "C" fn try_fixed_point(c: *mut GBContext) {
    const TRACK_PC: u32 = 1;
    const COMPARE_STATE: u32 = 2;
    const FINISHED: u32 = 3;
    static mut prev: TraceSnapshot = TraceSnapshot {
        pc: 0,
        bank: 0,
        raw: 0,
        regs: [0; 10],
        remaining: 0,
        high: [0; 127],
        padding: 0,
        low: [0; 8192],
    };
    if repeat_blocked(c) {
        repeat_stage = 0;
        return;
    }
    if repeat_stage == 0
        || prev.pc as i32 != i32::from((*c).pc)
        || prev.bank as i32 != i32::from((*c).rom_bank)
        || prev.raw as i32 != i32::from((*c).rom_bank_low)
    {
        prev.pc = (*c).pc;
        prev.bank = (*c).rom_bank;
        prev.raw = (*c).rom_bank_low as u16;
        repeat_stage = TRACK_PC;
        return;
    }
    let regs: [u16; 10] = [
        (*c).af.word,
        (*c).bc.word,
        (*c).de.word,
        (*c).hl.word,
        (*c).sp,
        (*c).f_z as u16,
        (*c).f_n as u16,
        (*c).f_h as u16,
        (*c).f_c as u16,
        (*c).ime as u16,
    ];
    if repeat_stage == TRACK_PC {
        track_repeat_state(c, &raw mut prev, regs);
        repeat_stage = COMPARE_STATE;
    } else if repeat_stage == COMPARE_STATE {
        repeat_stage = FINISHED;
        repeat_unchanged_state(c, &raw mut prev, regs);
    }
}

#[inline]
unsafe fn repeat_blocked(c: *mut GBContext) -> bool {
    s3_cpu.owner != c
        || s3_cpu.vram_safe as i32 != 0
        || (*c).safe_ticks < 8192
        || i32::from((*c).rtc_mode) != 0
        || i32::from((*c).wram_bank) != 1
        || i32::from((*c).ime_pending) != 0
        || i32::from((*c).halted) != 0
        || i32::from((*c).control.stop_or_step) != 0
        || i32::from((*c).halt_bug) != 0
        || i32::from((*c).stop_mode_active) != 0
        || i32::from((*c).dma.active) != 0
        || i32::from((*c).dma.pending) != 0
        || i32::from((*c).frame_done) != 0
}

#[inline]
unsafe fn repeat_unchanged_state(c: *mut GBContext, prev: *mut TraceSnapshot, regs: [u16; 10]) {
    if (*prev).remaining <= (*c).safe_ticks
        || memcmp(
            (&raw mut (*prev).regs).cast(),
            (&raw const regs).cast(),
            ::core::mem::size_of::<[u16; 10]>() as size_t,
        ) != 0
        || memcmp(
            (&raw mut (*prev).high).cast(),
            (*c).hram as *const ::core::ffi::c_void,
            ::core::mem::size_of::<[u8; 127]>() as size_t,
        ) != 0
        || memcmp(
            (&raw mut (*prev).low).cast(),
            (*c).wram as *const ::core::ffi::c_void,
            ::core::mem::size_of::<[u8; 8192]>() as size_t,
        ) != 0
    {
        return;
    }
    let period = (*prev).remaining.wrapping_sub((*c).safe_ticks);
    let span = ((*c).safe_ticks)
        .wrapping_sub(1)
        .wrapping_div(period)
        .wrapping_mul(period);
    if span != 0 {
        s3_take(c, span);
    }
}

#[inline]
unsafe fn track_repeat_state(c: *mut GBContext, prev: *mut TraceSnapshot, regs: [u16; 10]) {
    memcpy(
        (&raw mut (*prev).regs).cast(),
        (&raw const regs).cast(),
        ::core::mem::size_of::<[u16; 10]>() as size_t,
    );
    memcpy(
        (&raw mut (*prev).high).cast(),
        (*c).hram as *const ::core::ffi::c_void,
        ::core::mem::size_of::<[u8; 127]>() as size_t,
    );
    memcpy(
        (&raw mut (*prev).low).cast(),
        (*c).wram as *const ::core::ffi::c_void,
        ::core::mem::size_of::<[u8; 8192]>() as size_t,
    );
    (*prev).remaining = (*c).safe_ticks;
}
