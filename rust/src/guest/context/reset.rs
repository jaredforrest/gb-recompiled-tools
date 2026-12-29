#[no_mangle]
pub unsafe extern "C" fn gb_context_reset(ctx: *mut GBContext, skip_bootrom: bool) {
    if ctx.is_null() {
        return;
    }
    if !(*ctx).apu.is_null() {
        gb_audio_reset((*ctx).apu);
    }
    if !gb_is_cgb_hardware(ctx) {
        (*ctx).config.cgb_compatibility_mode = false;
    }
    reset_execution(ctx);
    reset_counters(ctx);
    (*ctx).rtc_mode = 0;
    (*ctx).rtc_reg = 0;
    (*ctx).ram_enabled = 0;
    (*ctx).mbc_mode = 0;
    (*ctx).rom_bank_low = 1;
    (*ctx).rom_bank_upper = 0;
    (*ctx).rom_bank = 1;
    (*ctx).ram_bank = 0;
    (*ctx).wram_bank = 1;
    (*ctx).vram_bank = 0;
    memset(
        (*ctx).io as *mut ::core::ffi::c_void,
        0,
        (0x80 + 1) as size_t,
    );
    if skip_bootrom {
        boot_registers(ctx);
        boot_ports(ctx);
    }
    if !(*ctx).ppu.is_null() {
        ppu_reset((*ctx).ppu as *mut GBPPU, ctx);
        // Skip to the final four dots of line 153 for the DMG boot handoff.
        // Advance only the display. DIV and CPU time are already initialized.
        if skip_bootrom && (*ctx).config.model == GB_MODEL_DMG {
            ppu_tick((*ctx).ppu.cast(), ctx, 4096);
        }
    }
}

#[inline]
unsafe fn reset_execution(ctx: *mut GBContext) {
    (*ctx).dma.active = 0;
    (*ctx).dma.pending = 0;
    (*ctx).dma.source_high = 0;
    (*ctx).dma.active_source_high = 0;
    (*ctx).dma.progress = 0;
    (*ctx).dma.cycles_remaining = 0;
    (*ctx).dma.startup_delay = 0;
    memset(
        &raw mut (*ctx).hdma as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<HdmaState>() as size_t,
    );
    (*ctx).halt_bug = 0;
    (*ctx).ime = 0;
    (*ctx).ime_pending = 0;
    (*ctx).halted = 0;
    (*ctx).control.bytes.stopped = 0;
    (*ctx).stop_mode_active = 0;
    (*ctx).control.bytes.single_step_mode = 0;
    (*ctx).cgb_double_speed = 0;
    (*ctx).cgb_system_cycle_remainder = 0;
    (*ctx).audio_pending_cpu_cycles = 0;
    (*ctx).audio_cycles_until_event = 0;
    (*ctx).audio_pending_old_div = 0;
    (*ctx).audio_pending_system_cycle_remainder = 0;
    (*ctx).audio_pending_double_speed = 0;
    memset(
        &raw mut (*ctx).serial_transfer as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<SerialTransfer>() as size_t,
    );
}

#[inline]
unsafe fn reset_counters(ctx: *mut GBContext) {
    (*ctx).last_joypad = 0xff;
    (*ctx).used_dispatch_fallback = 0;
    (*ctx).dispatch_fallback_bank = 0;
    (*ctx).dispatch_fallback_addr = 0;
    (*ctx).completed_frames = 0;
    (*ctx).frame_dispatch_fallbacks = 0;
    (*ctx).total_dispatch_fallbacks = 0;
    (*ctx).frame_first_fallback_bank = 0;
    (*ctx).frame_first_fallback_addr = 0;
    (*ctx).frame_last_fallback_bank = 0;
    (*ctx).frame_last_fallback_addr = 0;
    (*ctx).total_interpreter_entries = 0;
    (*ctx).total_interpreter_instructions = 0;
    (*ctx).total_interpreter_cycles = 0;
    (*ctx).frame_interpreter_instructions = 0;
    (*ctx).frame_interpreter_cycles = 0;
    (*ctx).has_unimplemented_interpreter_opcode = 0;
    (*ctx).last_unimplemented_opcode = 0;
    (*ctx).last_unimplemented_bank = 0;
    (*ctx).last_unimplemented_addr = 0;
    memset(
        &raw mut (*ctx).interpreter_hotspots as *mut GBInterpreterHotspot
            as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<[GBInterpreterHotspot; 16]>() as size_t,
    );
    memset(
        &raw mut (*ctx).dispatch_fallback_sites as *mut GBDispatchFallbackSite
            as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<[GBDispatchFallbackSite; 256]>() as size_t,
    );
    (*ctx).dispatch_fallback_site_count = 0;
    (*ctx).dispatch_fallback_sites_dropped = 0;
    (*ctx).lcd_off_active = 0;
    (*ctx).lcd_off_start_cycles = 0;
    (*ctx).lcd_off_start_frame_cycles = 0;
    (*ctx).frame_lcd_off_cycles = 0;
    (*ctx).frame_lcd_transition_count = 0;
    (*ctx).frame_lcd_off_span_count = 0;
    (*ctx).last_lcd_off_span_cycles = 0;
    (*ctx).total_lcd_off_cycles = 0;
    (*ctx).total_lcd_transition_count = 0;
    (*ctx).total_lcd_off_span_count = 0;
    gbrt_reset_performance_counters(ctx);
}
