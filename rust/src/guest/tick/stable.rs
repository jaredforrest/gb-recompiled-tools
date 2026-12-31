// Cache only properties of a synchronous DMG run. The cartridge header
// and instrumentation settings are immutable until gb_run_cycles returns.
// Save and restore the previous owner around nested calls.
static mut CLOCK_OWNER: *mut GBContext = core::ptr::null_mut();

#[inline]
unsafe fn begin_clock(c: *mut GBContext) -> *mut GBContext {
    let previous = CLOCK_OWNER;
    CLOCK_OWNER = core::ptr::null_mut();
    if (*c).config.model == GB_MODEL_DMG && quiet_interval(c)
        && !(*c).rom.is_null() && (*c).rom_size > 0x147
        && !gb_cart_type_has_rtc(*(*c).rom.add(0x147))
        && capture_audio(c) != 0
    {
        CLOCK_OWNER = c;
    }
    previous
}

// A quiet tick still charges the exact CPU budget, timer and audio phase.
// The LCD runs synchronously across any edge. Keep dynamic guards here
// because a guest bus write can change each one during a run.
#[inline(always)]
unsafe fn clock_tick(c: *mut GBContext, n: u32) -> bool {
    #[cfg(audio_prefix)]
    if AUDIO_PREFIX != 0 { return false; }
    if CLOCK_OWNER != c || n == 0 || n >= 4096 || halt_has_pending_work(c)
        || (*c).hdma.cpu_stall_cycles != 0 || (*c).cgb_double_speed != 0
    {
        return false;
    }
    (*c).cgb_system_cycle_remainder = 0;
    gb_add_cycles(c, n);
    let div = (*c).div_counter;
    (*c).div_counter = div.wrapping_add(n as u16);
    *(*c).io.add(DIV) = ((*c).div_counter >> 8) as u8;
    gb_sync(c);
    stop_on_frame_or_interrupt(c);
    if (*c).audio_pending_cpu_cycles != 0 && (*c).audio_pending_double_speed == 0
        && n < (*c).audio_cycles_until_event && !(*c).apu.is_null()
    {
        (*c).audio_pending_cpu_cycles = (*c).audio_pending_cpu_cycles.wrapping_add(n);
        (*c).audio_cycles_until_event -= n;
    } else {
        advance_tick_audio(c, div, n, n, 0);
    }
    if (*c).ime_pending != 0 {
        (*c).ime = 1;
        (*c).ime_pending = 0;
    }
    true
}
