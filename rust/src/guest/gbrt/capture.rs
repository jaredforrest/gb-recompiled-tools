unsafe extern "C" fn gbrt_capture_core_state(
    ctx: *const GBContext,
    state: *mut GBSavestateCoreState,
) {
    if ctx.is_null() || state.is_null() {
        return;
    }
    memset(
        state as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<GBSavestateCoreState>() as size_t,
    );
    capture_registers(ctx, state);
    (*state).ime_pending = (*ctx).ime_pending;
    (*state).halted = (*ctx).halted;
    (*state).stopped = (*ctx).control.bytes.stopped;
    (*state).stop_mode_active = (*ctx).stop_mode_active;
    (*state).halt_bug = (*ctx).halt_bug;
    (*state).single_step_mode = (*ctx).control.bytes.single_step_mode;
    (*state).cgb_double_speed = (*ctx).cgb_double_speed;
    (*state).cgb_system_cycle_remainder = (*ctx).cgb_system_cycle_remainder;
    (*state).config = (*ctx).config;
    memcpy(
        &raw mut (*state).save_id as *mut ::core::ffi::c_char as *mut ::core::ffi::c_void,
        &raw const (*ctx).save_id as *const ::core::ffi::c_char as *const ::core::ffi::c_void,
        ::core::mem::size_of::<[::core::ffi::c_char; 64]>() as size_t,
    );
    (*state).rom_bank = (*ctx).rom_bank;
    (*state).ram_bank = (*ctx).ram_bank;
    (*state).wram_bank = (*ctx).wram_bank;
    (*state).vram_bank = (*ctx).vram_bank;
    (*state).mbc_type = (*ctx).mbc_type;
    (*state).ram_enabled = (*ctx).ram_enabled;
    (*state).mbc_mode = (*ctx).mbc_mode;
    (*state).rom_bank_low = (*ctx).rom_bank_low;
    (*state).rom_bank_upper = (*ctx).rom_bank_upper;
    (*state).mbc1_multicart = (*ctx).mbc1_multicart;
    (*state).rtc_mode = (*ctx).rtc_mode;
    (*state).rtc_reg = (*ctx).rtc_reg;
    (*state).last_joypad = (*ctx).last_joypad;
    (*state).used_dispatch_fallback = (*ctx).used_dispatch_fallback;
    (*state).dispatch_fallback_bank = (*ctx).dispatch_fallback_bank;
    (*state).has_unimplemented_interpreter_opcode = (*ctx).has_unimplemented_interpreter_opcode;
    (*state).last_unimplemented_opcode = (*ctx).last_unimplemented_opcode;
    (*state).last_unimplemented_bank = (*ctx).last_unimplemented_bank;
    (*state).frame_first_fallback_bank = (*ctx).frame_first_fallback_bank;
    (*state).frame_last_fallback_bank = (*ctx).frame_last_fallback_bank;
    (*state).dispatch_fallback_addr = (*ctx).dispatch_fallback_addr;
    (*state).frame_first_fallback_addr = (*ctx).frame_first_fallback_addr;
    (*state).frame_last_fallback_addr = (*ctx).frame_last_fallback_addr;
    (*state).div_counter = (*ctx).div_counter;
    (*state).tima_reload_pending = (*ctx).tima_reload_pending;
    capture_devices(ctx, state);
    capture_performance(ctx, state);
}

#[inline]
unsafe fn capture_performance(ctx: *const GBContext, state: *mut GBSavestateCoreState) {
    (*state).cycles = (*ctx).cycles;
    (*state).total_cycles = (*ctx).total_cycles;
    (*state).frame_cycles = (*ctx).frame_cycles;
    (*state).last_sync_cycles = (*ctx).last_sync_cycles;
    (*state).run_cycle_budget = (*ctx).run_cycle_budget;
    (*state).run_cycle_budget_start = (*ctx).run_cycle_budget_start;
    (*state).frame_done = (*ctx).frame_done;
    (*state).lcd_off_active = (*ctx).lcd_off_active;
    (*state).lcd_off_start_cycles = (*ctx).lcd_off_start_cycles;
    (*state).lcd_off_start_frame_cycles = (*ctx).lcd_off_start_frame_cycles;
    (*state).frame_lcd_off_cycles = (*ctx).frame_lcd_off_cycles;
    (*state).frame_lcd_transition_count = (*ctx).frame_lcd_transition_count;
    (*state).frame_lcd_off_span_count = (*ctx).frame_lcd_off_span_count;
    (*state).last_lcd_off_span_cycles = (*ctx).last_lcd_off_span_cycles;
    (*state).total_lcd_off_cycles = (*ctx).total_lcd_off_cycles;
    (*state).total_lcd_transition_count = (*ctx).total_lcd_transition_count;
    (*state).total_lcd_off_span_count = (*ctx).total_lcd_off_span_count;
    (*state).frame_dispatch_fallbacks = (*ctx).frame_dispatch_fallbacks;
    (*state).total_dispatch_fallbacks = (*ctx).total_dispatch_fallbacks;
    (*state).total_interpreter_entries = (*ctx).total_interpreter_entries;
    (*state).total_interpreter_instructions = (*ctx).total_interpreter_instructions;
    (*state).total_interpreter_cycles = (*ctx).total_interpreter_cycles;
    (*state).frame_interpreter_instructions = (*ctx).frame_interpreter_instructions;
    (*state).frame_interpreter_cycles = (*ctx).frame_interpreter_cycles;
    (*state).last_unimplemented_addr = (*ctx).last_unimplemented_addr;
    memcpy(
        &raw mut (*state).interpreter_hotspots as *mut GBInterpreterHotspot
            as *mut ::core::ffi::c_void,
        &raw const (*ctx).interpreter_hotspots as *const GBInterpreterHotspot
            as *const ::core::ffi::c_void,
        ::core::mem::size_of::<[GBInterpreterHotspot; 16]>() as size_t,
    );
    (*state).completed_frames = (*ctx).completed_frames;
}

#[inline]
unsafe fn capture_devices(ctx: *const GBContext, state: *mut GBSavestateCoreState) {
    memcpy(
        &raw mut (*state).dma as *mut ::core::ffi::c_void,
        &raw const (*ctx).dma as *const ::core::ffi::c_void,
        ::core::mem::size_of::<DmaState>() as size_t,
    );
    memcpy(
        &raw mut (*state).hdma as *mut ::core::ffi::c_void,
        &raw const (*ctx).hdma as *const ::core::ffi::c_void,
        ::core::mem::size_of::<HdmaState>() as size_t,
    );
    memcpy(
        &raw mut (*state).serial_transfer as *mut ::core::ffi::c_void,
        &raw const (*ctx).serial_transfer as *const ::core::ffi::c_void,
        ::core::mem::size_of::<SerialTransfer>() as size_t,
    );
    memcpy(
        &raw mut (*state).rtc as *mut ::core::ffi::c_void,
        &raw const (*ctx).rtc as *const ::core::ffi::c_void,
        ::core::mem::size_of::<RtcState>() as size_t,
    );
}

#[inline]
unsafe fn capture_registers(ctx: *const GBContext, state: *mut GBSavestateCoreState) {
    (*state).af = (*ctx).af.word;
    (*state).bc = (*ctx).bc.word;
    (*state).de = (*ctx).de.word;
    (*state).hl = (*ctx).hl.word;
    (*state).sp = (*ctx).sp;
    (*state).pc = (*ctx).pc;
    (*state).f_z = (*ctx).f_z;
    (*state).f_n = (*ctx).f_n;
    (*state).f_h = (*ctx).f_h;
    (*state).f_c = (*ctx).f_c;
    (*state).ime = (*ctx).ime;
}
