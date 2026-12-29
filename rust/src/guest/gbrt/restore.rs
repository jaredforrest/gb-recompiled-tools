unsafe extern "C" fn gbrt_restore_core_state(
    ctx: *mut GBContext,
    state: *const GBSavestateCoreState,
) {
    if ctx.is_null() || state.is_null() {
        return;
    }
    (*ctx).af.word = (*state).af;
    (*ctx).bc.word = (*state).bc;
    (*ctx).de.word = (*state).de;
    (*ctx).hl.word = (*state).hl;
    (*ctx).sp = (*state).sp;
    (*ctx).pc = (*state).pc;
    (*ctx).f_z = (*state).f_z;
    (*ctx).f_n = (*state).f_n;
    (*ctx).f_h = (*state).f_h;
    (*ctx).f_c = (*state).f_c;
    (*ctx).ime = (*state).ime;
    (*ctx).ime_pending = (*state).ime_pending;
    (*ctx).halted = (*state).halted;
    (*ctx).control.bytes.stopped = (*state).stopped;
    (*ctx).stop_mode_active = (*state).stop_mode_active;
    (*ctx).halt_bug = (*state).halt_bug;
    (*ctx).control.bytes.single_step_mode = (*state).single_step_mode;
    (*ctx).cgb_double_speed = (*state).cgb_double_speed;
    (*ctx).cgb_system_cycle_remainder = (*state).cgb_system_cycle_remainder;
    (*ctx).config = (*state).config;
    memcpy(
        &raw mut (*ctx).save_id as *mut ::core::ffi::c_char as *mut ::core::ffi::c_void,
        &raw const (*state).save_id as *const ::core::ffi::c_char as *const ::core::ffi::c_void,
        ::core::mem::size_of::<[::core::ffi::c_char; 64]>() as size_t,
    );
    (*ctx).rom_bank = (*state).rom_bank;
    (*ctx).ram_bank = (*state).ram_bank;
    (*ctx).wram_bank = (*state).wram_bank;
    (*ctx).vram_bank = (*state).vram_bank;
    (*ctx).mbc_type = (*state).mbc_type;
    (*ctx).ram_enabled = (*state).ram_enabled;
    (*ctx).mbc_mode = (*state).mbc_mode;
    (*ctx).rom_bank_low = (*state).rom_bank_low;
    (*ctx).rom_bank_upper = (*state).rom_bank_upper;
    (*ctx).mbc1_multicart = (*state).mbc1_multicart;
    (*ctx).rtc_mode = (*state).rtc_mode;
    (*ctx).rtc_reg = (*state).rtc_reg;
    (*ctx).last_joypad = (*state).last_joypad;
    (*ctx).used_dispatch_fallback = (*state).used_dispatch_fallback;
    (*ctx).dispatch_fallback_bank = (*state).dispatch_fallback_bank;
    (*ctx).has_unimplemented_interpreter_opcode = (*state).has_unimplemented_interpreter_opcode;
    (*ctx).last_unimplemented_opcode = (*state).last_unimplemented_opcode;
    (*ctx).last_unimplemented_bank = (*state).last_unimplemented_bank;
    (*ctx).frame_first_fallback_bank = (*state).frame_first_fallback_bank;
    (*ctx).frame_last_fallback_bank = (*state).frame_last_fallback_bank;
    (*ctx).dispatch_fallback_addr = (*state).dispatch_fallback_addr;
    (*ctx).frame_first_fallback_addr = (*state).frame_first_fallback_addr;
    (*ctx).frame_last_fallback_addr = (*state).frame_last_fallback_addr;
    (*ctx).div_counter = (*state).div_counter;
    (*ctx).tima_reload_pending = (*state).tima_reload_pending;
    restore_devices(ctx, state);
    restore_performance(ctx, state);
}

#[inline]
unsafe fn restore_performance(ctx: *mut GBContext, state: *const GBSavestateCoreState) {
    (*ctx).cycles = (*state).cycles;
    (*ctx).total_cycles = (*state).total_cycles;
    (*ctx).frame_cycles = (*state).frame_cycles;
    (*ctx).last_sync_cycles = (*state).last_sync_cycles;
    (*ctx).run_cycle_budget = (*state).run_cycle_budget;
    (*ctx).run_cycle_budget_start = (*state).run_cycle_budget_start;
    (*ctx).frame_done = (*state).frame_done;
    (*ctx).lcd_off_active = (*state).lcd_off_active;
    (*ctx).lcd_off_start_cycles = (*state).lcd_off_start_cycles;
    (*ctx).lcd_off_start_frame_cycles = (*state).lcd_off_start_frame_cycles;
    (*ctx).frame_lcd_off_cycles = (*state).frame_lcd_off_cycles;
    (*ctx).frame_lcd_transition_count = (*state).frame_lcd_transition_count;
    (*ctx).frame_lcd_off_span_count = (*state).frame_lcd_off_span_count;
    (*ctx).last_lcd_off_span_cycles = (*state).last_lcd_off_span_cycles;
    (*ctx).total_lcd_off_cycles = (*state).total_lcd_off_cycles;
    (*ctx).total_lcd_transition_count = (*state).total_lcd_transition_count;
    (*ctx).total_lcd_off_span_count = (*state).total_lcd_off_span_count;
    (*ctx).frame_dispatch_fallbacks = (*state).frame_dispatch_fallbacks;
    (*ctx).total_dispatch_fallbacks = (*state).total_dispatch_fallbacks;
    (*ctx).total_interpreter_entries = (*state).total_interpreter_entries;
    (*ctx).total_interpreter_instructions = (*state).total_interpreter_instructions;
    (*ctx).total_interpreter_cycles = (*state).total_interpreter_cycles;
    (*ctx).frame_interpreter_instructions = (*state).frame_interpreter_instructions;
    (*ctx).frame_interpreter_cycles = (*state).frame_interpreter_cycles;
    (*ctx).last_unimplemented_addr = (*state).last_unimplemented_addr;
    memcpy(
        &raw mut (*ctx).interpreter_hotspots as *mut GBInterpreterHotspot
            as *mut ::core::ffi::c_void,
        &raw const (*state).interpreter_hotspots as *const GBInterpreterHotspot
            as *const ::core::ffi::c_void,
        ::core::mem::size_of::<[GBInterpreterHotspot; 16]>() as size_t,
    );
    (*ctx).completed_frames = (*state).completed_frames;
}

#[inline]
unsafe fn restore_devices(ctx: *mut GBContext, state: *const GBSavestateCoreState) {
    memcpy(
        &raw mut (*ctx).dma as *mut ::core::ffi::c_void,
        &raw const (*state).dma as *const ::core::ffi::c_void,
        ::core::mem::size_of::<DmaState>() as size_t,
    );
    memcpy(
        &raw mut (*ctx).hdma as *mut ::core::ffi::c_void,
        &raw const (*state).hdma as *const ::core::ffi::c_void,
        ::core::mem::size_of::<HdmaState>() as size_t,
    );
    memcpy(
        &raw mut (*ctx).serial_transfer as *mut ::core::ffi::c_void,
        &raw const (*state).serial_transfer as *const ::core::ffi::c_void,
        ::core::mem::size_of::<SerialTransfer>() as size_t,
    );
    memcpy(
        &raw mut (*ctx).rtc as *mut ::core::ffi::c_void,
        &raw const (*state).rtc as *const ::core::ffi::c_void,
        ::core::mem::size_of::<RtcState>() as size_t,
    );
}
