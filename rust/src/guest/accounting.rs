// CPU fallback, frame and LCD transition counters.

#[no_mangle]
pub unsafe extern "C" fn gbrt_performance_counters_available() -> bool {
    return false;
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_reset_performance_counters(ctx: *mut GBContext) {
    if ctx.is_null() {
        return;
    }
    memset(
        &raw mut (*ctx).performance_counters as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<GBPerformanceCounters>() as size_t,
    );
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_report_performance_counters(ctx: *mut GBContext) {
    if ctx.is_null() {
        return;
    }
    gbrt_audio_sync(ctx);
    fprintf(
        stderr,
        b"[PERF-COUNTERS] available=0 tick_commits=%llu tick_cycles=%llu generated_safepoints=%llu direct_transitions=%llu indirect_dispatches=%llu generic_reads=%llu specialized_reads=%llu generic_writes=%llu specialized_writes=%llu interpreter_fallbacks=%llu ppu_tick_calls=%llu ppu_dots=%llu ppu_draw_dots=%llu ppu_rendered_pixels=%llu ppu_stable_spans=%llu ppu_stable_span_dots=%llu audio_samples=%llu\n\0"
            as *const u8 as *const ::core::ffi::c_char,
        (*ctx).performance_counters.tick_commits as ::core::ffi::c_ulonglong,
        (*ctx).performance_counters.tick_cycles as ::core::ffi::c_ulonglong,
        (*ctx).performance_counters.generated_safepoints as ::core::ffi::c_ulonglong,
        (*ctx).performance_counters.generated_direct_transitions
            as ::core::ffi::c_ulonglong,
        (*ctx).performance_counters.generated_indirect_dispatches
            as ::core::ffi::c_ulonglong,
        (*ctx).performance_counters.generated_generic_reads as ::core::ffi::c_ulonglong,
        (*ctx).performance_counters.generated_specialized_reads
            as ::core::ffi::c_ulonglong,
        (*ctx).performance_counters.generated_generic_writes as ::core::ffi::c_ulonglong,
        (*ctx).performance_counters.generated_specialized_writes
            as ::core::ffi::c_ulonglong,
        (*ctx).performance_counters.interpreter_fallbacks as ::core::ffi::c_ulonglong,
        (*ctx).performance_counters.ppu_tick_calls as ::core::ffi::c_ulonglong,
        (*ctx).performance_counters.ppu_dots as ::core::ffi::c_ulonglong,
        (*ctx).performance_counters.ppu_draw_dots as ::core::ffi::c_ulonglong,
        (*ctx).performance_counters.ppu_rendered_pixels as ::core::ffi::c_ulonglong,
        (*ctx).performance_counters.ppu_stable_spans as ::core::ffi::c_ulonglong,
        (*ctx).performance_counters.ppu_stable_span_dots as ::core::ffi::c_ulonglong,
        (*ctx).performance_counters.audio_samples as ::core::ffi::c_ulonglong,
    );
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_note_interpreter_session(
    ctx: *mut GBContext,
    bank: u16,
    addr: u16,
    instructions: u32,
    cycles: u32,
) {
    if ctx.is_null() {
        return;
    }
    (*ctx).total_interpreter_entries = (*ctx).total_interpreter_entries.wrapping_add(1);
    (*ctx).total_interpreter_instructions = (*ctx)
        .total_interpreter_instructions
        .wrapping_add(instructions as u64);
    (*ctx).total_interpreter_cycles = (*ctx).total_interpreter_cycles.wrapping_add(cycles as u64);
    (*ctx).frame_interpreter_instructions = (*ctx)
        .frame_interpreter_instructions
        .wrapping_add(instructions as u64);
    (*ctx).frame_interpreter_cycles = (*ctx).frame_interpreter_cycles.wrapping_add(cycles as u64);
    let slot: size_t = gbrt_find_or_allocate_interpreter_hotspot(ctx, bank, addr);
    let hotspot: *mut GBInterpreterHotspot =
        (&raw mut (*ctx).interpreter_hotspots as *mut GBInterpreterHotspot).offset(slot as isize)
            as *mut GBInterpreterHotspot;
    (*hotspot).entries = (*hotspot).entries.wrapping_add(1);
    (*hotspot).instructions = (*hotspot).instructions.wrapping_add(instructions as u64);
    (*hotspot).cycles = (*hotspot).cycles.wrapping_add(cycles as u64);
    (*hotspot).last_frame = (*ctx).completed_frames.wrapping_add(1);
    gbrt_sort_interpreter_hotspots(ctx);
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_note_unimplemented_interpreter_opcode(
    ctx: *mut GBContext,
    bank: u16,
    addr: u16,
    opcode: u8,
) {
    if ctx.is_null() {
        return;
    }
    (*ctx).has_unimplemented_interpreter_opcode = 1;
    (*ctx).last_unimplemented_opcode = opcode;
    (*ctx).last_unimplemented_bank = bank;
    (*ctx).last_unimplemented_addr = addr;
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_note_lcd_transition(
    ctx: *mut GBContext,
    lcd_enabled: bool,
    old_lcdc: u8,
    new_lcdc: u8,
    ly: u8,
    mode: u8,
) {
    if ctx.is_null() {
        return;
    }
    (*ctx).frame_lcd_transition_count = (*ctx).frame_lcd_transition_count.wrapping_add(1);
    (*ctx).total_lcd_transition_count = (*ctx).total_lcd_transition_count.wrapping_add(1);
    if !lcd_enabled {
        begin_lcd_off(ctx, old_lcdc, new_lcdc, ly, mode);
        return;
    }
    if (*ctx).lcd_off_active != 0 {
        let span_cycles: u32 = (*ctx).cycles.wrapping_sub((*ctx).lcd_off_start_cycles);
        let span_frame_cycles: u32 = (*ctx)
            .frame_cycles
            .wrapping_sub((*ctx).lcd_off_start_frame_cycles);
        (*ctx).lcd_off_active = 0;
        (*ctx).last_lcd_off_span_cycles = span_cycles;
        (*ctx).frame_lcd_off_span_count = (*ctx).frame_lcd_off_span_count.wrapping_add(1);
        (*ctx).total_lcd_off_span_count = (*ctx).total_lcd_off_span_count.wrapping_add(1);
        if gbrt_log_lcd_transitions {
            fprintf(
                stderr,
                b"[LCD] ON cyc=%u frame_cycles=%u ly=%u mode=%s old=%02X new=%02X span_cycles=%u span_frame_cycles=%u frame_lcd_off_cycles=%u span_index=%llu\n\0"
                    as *const u8 as *const ::core::ffi::c_char,
                (*ctx).cycles,
                (*ctx).frame_cycles,
                ly as u32,
                ppu_mode_name(mode as i32),
                old_lcdc as u32,
                new_lcdc as u32,
                span_cycles,
                span_frame_cycles,
                (*ctx).frame_lcd_off_cycles,
                (*ctx).total_lcd_off_span_count as ::core::ffi::c_ulonglong,
            );
        }
    } else if gbrt_log_lcd_transitions {
        fprintf(
            stderr,
            b"[LCD] ON cyc=%u frame_cycles=%u ly=%u mode=%s old=%02X new=%02X span_cycles=0 span_frame_cycles=0 frame_lcd_off_cycles=%u span_index=%llu\n\0"
                as *const u8 as *const ::core::ffi::c_char,
            (*ctx).cycles,
            (*ctx).frame_cycles,
            ly as u32,
            ppu_mode_name(mode as i32),
            old_lcdc as u32,
            new_lcdc as u32,
            (*ctx).frame_lcd_off_cycles,
            (*ctx).total_lcd_off_span_count as ::core::ffi::c_ulonglong,
        );
    }
}

#[inline]
unsafe fn begin_lcd_off(ctx: *mut GBContext, old_lcdc: u8, new_lcdc: u8, ly: u8, mode: u8) {
    (*ctx).lcd_off_active = 1;
    (*ctx).lcd_off_start_cycles = (*ctx).cycles;
    (*ctx).lcd_off_start_frame_cycles = (*ctx).frame_cycles;
    if gbrt_log_lcd_transitions {
        fprintf(
            stderr,
            b"[LCD] OFF cyc=%u frame_cycles=%u ly=%u mode=%s old=%02X new=%02X transition=%llu\n\0"
                as *const u8 as *const ::core::ffi::c_char,
            (*ctx).cycles,
            (*ctx).frame_cycles,
            ly as u32,
            ppu_mode_name(mode as i32),
            old_lcdc as u32,
            new_lcdc as u32,
            (*ctx).total_lcd_transition_count as ::core::ffi::c_ulonglong,
        );
    }
}
