use super::ppu::StatCheck;
pub(super) unsafe fn gbrt_log_stat_irq_check(ctx: *mut GBContext, event: StatCheck) {
    let StatCheck {
        reason,
        ly,
        mode,
        stat,
        source_state_mask,
        source_enable_mask,
        active_source_mask,
        previous_line_state,
        current_line_state,
    } = event;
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
        i32::from(previous_line_state.asserted()),
        i32::from(current_line_state.asserted()),
    );
}
use super::ppu::StatRequest;
pub(super) unsafe fn gbrt_log_stat_irq_request(ctx: *mut GBContext, event: StatRequest) {
    let StatRequest {
        reason,
        ly,
        mode,
        stat,
        active_source_mask,
        if_before,
        if_after,
    } = event;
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
struct InterruptService {
    name: *const ::core::ffi::c_char,
    vector: u16,
    if_before: u8,
    ie_reg: u8,
    interrupt_bit: u8,
    pc_before: u16,
    sp_before: u16,
}
unsafe fn gbrt_log_interrupt_service(ctx: *mut GBContext, event: InterruptService) {
    let InterruptService {
        name,
        vector,
        if_before,
        ie_reg,
        interrupt_bit,
        pc_before,
        sp_before,
    } = event;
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
