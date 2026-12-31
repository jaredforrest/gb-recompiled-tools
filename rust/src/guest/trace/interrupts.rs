#[no_mangle]
pub unsafe extern "C" fn gbrt_log_stat_irq_check(
    ctx: *mut GBContext,
    reason: *const ::core::ffi::c_char,
    ly: u8,
    mode: u8,
    stat: u8,
    source_state_mask: u8,
    source_enable_mask: u8,
    active_source_mask: u8,
    previous_line_state: bool,
    current_line_state: bool,
) {
    let frame_index: u64 = if !ctx.is_null() {
        (*ctx).completed_frames.wrapping_add(1)
    } else {
        0
    };
    if !gbrt_ppu_trace_enabled_for_frame(ctx, frame_index) {
        return;
    }
    fprintf(
        (*ctx).ppu_trace_file as *mut ::core::ffi::c_void,
        b"[STAT-CHECK] frame=%llu cyc=%u pc=%04X bank=%u ly=%u mode=%u stat=%02X if=%02X \
            ie=%02X reason=%s state=%X enable=%X active=%X prev=%u line=%u\n\0"
            as *const u8 as *const ::core::ffi::c_char,
        frame_index as ::core::ffi::c_ulonglong,
        (*ctx).frame_cycles,
        (*ctx).pc as i32,
        gb_resolve_rom_bank(ctx, (*ctx).pc) as u32,
        ly as i32,
        mode as i32,
        stat as i32,
        *(*ctx).io.add(0xf) as i32,
        *(*ctx).io.add(0x80) as i32,
        if !reason.is_null() {
            reason
        } else {
            b"-\0" as *const u8 as *const ::core::ffi::c_char
        },
        source_state_mask as i32,
        source_enable_mask as i32,
        active_source_mask as i32,
        if previous_line_state as i32 != 0 {
            1
        } else {
            0
        },
        if current_line_state as i32 != 0 {
            1
        } else {
            0
        },
    );
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_log_stat_irq_request(
    ctx: *mut GBContext,
    reason: *const ::core::ffi::c_char,
    ly: u8,
    mode: u8,
    stat: u8,
    active_source_mask: u8,
    if_before: u8,
    if_after: u8,
) {
    let frame_index: u64 = if !ctx.is_null() {
        (*ctx).completed_frames.wrapping_add(1)
    } else {
        0
    };
    if !gbrt_ppu_trace_enabled_for_frame(ctx, frame_index) {
        return;
    }
    fprintf(
        (*ctx).ppu_trace_file as *mut ::core::ffi::c_void,
        b"[STAT-REQ] frame=%llu cyc=%u pc=%04X bank=%u ly=%u mode=%u stat=%02X reason=%s \
            active=%X if_before=%02X if_after=%02X\n\0"
            as *const u8 as *const ::core::ffi::c_char,
        frame_index as ::core::ffi::c_ulonglong,
        (*ctx).frame_cycles,
        (*ctx).pc as i32,
        gb_resolve_rom_bank(ctx, (*ctx).pc) as u32,
        ly as i32,
        mode as i32,
        stat as i32,
        if !reason.is_null() {
            reason
        } else {
            b"-\0" as *const u8 as *const ::core::ffi::c_char
        },
        active_source_mask as i32,
        if_before as i32,
        if_after as i32,
    );
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_log_interrupt_service(
    ctx: *mut GBContext,
    name: *const ::core::ffi::c_char,
    vector: u16,
    if_before: u8,
    ie_reg: u8,
    interrupt_bit: u8,
    pc_before: u16,
    sp_before: u16,
) {
    let frame_index: u64 = if !ctx.is_null() {
        (*ctx).completed_frames.wrapping_add(1)
    } else {
        0
    };
    if !gbrt_ppu_trace_enabled_for_frame(ctx, frame_index) {
        return;
    }
    fprintf(
        (*ctx).ppu_trace_file as *mut ::core::ffi::c_void,
        b"[IRQ-SVC] frame=%llu cyc=%u pc=%04X bank=%u sp=%04X vec=%04X name=%s bit=%02X \
            if_before=%02X ie=%02X\n\0"
            as *const u8 as *const ::core::ffi::c_char,
        frame_index as ::core::ffi::c_ulonglong,
        (*ctx).frame_cycles,
        pc_before as i32,
        gb_resolve_rom_bank(ctx, pc_before) as u32,
        sp_before as i32,
        vector as i32,
        if !name.is_null() {
            name
        } else {
            b"-\0" as *const u8 as *const ::core::ffi::c_char
        },
        interrupt_bit as i32,
        if_before as i32,
        ie_reg as i32,
    );
}
