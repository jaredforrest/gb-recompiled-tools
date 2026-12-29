// Optional host trace sinks for CPU and PPU events.

#[no_mangle]
pub unsafe extern "C" fn gbrt_set_trace_file(filename: *const ::core::ffi::c_char) {
    if !gbrt_trace_filename.is_null() {
        free(gbrt_trace_filename as *mut ::core::ffi::c_void);
    }
    if !filename.is_null() {
        gbrt_trace_filename = strdup(filename);
    } else {
        gbrt_trace_filename = ::core::ptr::null_mut::<::core::ffi::c_char>();
    };
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_log_trace(ctx: *mut GBContext, bank: u16, addr: u16) {
    if (*ctx).trace_entries_enabled as i32 != 0 && !(*ctx).trace_file.is_null() {
        fprintf(
            (*ctx).trace_file as *mut ::core::ffi::c_void,
            b"%d:%04x\n\0" as *const u8 as *const ::core::ffi::c_char,
            bank as i32,
            addr as i32,
        );
    }
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_log_ppu_scanline(
    ctx: *mut GBContext,
    ly: u8,
    mode: u8,
    lcdc: u8,
    stat: u8,
    scx: u8,
    scy: u8,
    wx: u8,
    wy: u8,
    bgp: u8,
    obp0: u8,
    obp1: u8,
    window_line: u8,
    window_triggered: bool,
) {
    let frame_index: u64 = if !ctx.is_null() {
        (*ctx).completed_frames.wrapping_add(1)
    } else {
        0
    };
    let ppu: *const GBPPU = if !ctx.is_null() {
        (*ctx).ppu as *const GBPPU
    } else {
        ::core::ptr::null::<GBPPU>()
    };
    if !gbrt_ppu_trace_enabled_for_frame(ctx, frame_index) {
        return;
    }
    fprintf(
        (*ctx).ppu_trace_file as *mut ::core::ffi::c_void,
        b"[PPU-LINE] frame=%llu cyc=%u ly=%u mode=%u visible_mode=%u irq_mode=%u mode3_dots=%u hblank_dots=%u sprites=%u lcdc=%02X stat=%02X scx=%u scy=%u wx=%u wy=%u bgp=%02X obp0=%02X obp1=%02X window_line=%u window_triggered=%u\n\0"
            as *const u8 as *const ::core::ffi::c_char,
        frame_index as ::core::ffi::c_ulonglong,
        (*ctx).frame_cycles,
        ly as i32,
        mode as i32,
        if !ppu.is_null() {
            (*ppu).visible_mode as i32
        } else {
            mode as i32
        },
        if !ppu.is_null() {
            (*ppu).stat_irq_mode as i32
        } else {
            mode as i32
        },
        if !ppu.is_null() {
            (*ppu).mode3_length as u32
        } else {
            0
        },
        if !ppu.is_null() {
            (*ppu).hblank_length as u32
        } else {
            0
        },
        if !ppu.is_null() {
            (*ppu).visible_sprite_count as u32
        } else {
            0
        },
        lcdc as i32,
        stat as i32,
        scx as i32,
        scy as i32,
        wx as i32,
        wy as i32,
        bgp as i32,
        obp0 as i32,
        obp1 as i32,
        window_line as i32,
        if window_triggered as i32 != 0 {
            1
        } else {
            0
        },
    );
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_log_ppu_register_write(
    ctx: *mut GBContext,
    addr: u16,
    old_value: u8,
    new_value: u8,
    ly: u8,
    mode: u8,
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
        b"[PPU-WRITE] frame=%llu cyc=%u ly=%u mode=%u addr=%04X old=%02X new=%02X\n\0" as *const u8
            as *const ::core::ffi::c_char,
        frame_index as ::core::ffi::c_ulonglong,
        (*ctx).frame_cycles,
        ly as i32,
        mode as i32,
        addr as i32,
        old_value as i32,
        new_value as i32,
    );
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_log_oam_snapshot(
    ctx: *mut GBContext,
    reason: *const ::core::ffi::c_char,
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
        b"[OAM-SNAPSHOT] frame=%llu cyc=%u pc=%04X bank=%u ly=%u mode=%u reason=%s\n\0" as *const u8
            as *const ::core::ffi::c_char,
        frame_index as ::core::ffi::c_ulonglong,
        (*ctx).frame_cycles,
        (*ctx).pc as i32,
        gb_resolve_rom_bank(ctx, (*ctx).pc) as u32,
        *(*ctx).io.add(0x44) as i32,
        *(*ctx).io.add(0x41) as i32 & 0x3,
        if !reason.is_null() {
            reason
        } else {
            b"-\0" as *const u8 as *const ::core::ffi::c_char
        },
    );
    let mut i: i32 = 0;
    while i < 40 {
        let sprite: *const u8 = (*ctx).oam.offset((i * 4) as isize);
        fprintf(
            (*ctx).ppu_trace_file as *mut ::core::ffi::c_void,
            b"[OAM] frame=%llu idx=%02d y=%02X x=%02X tile=%02X flags=%02X\n\0" as *const u8
                as *const ::core::ffi::c_char,
            frame_index as ::core::ffi::c_ulonglong,
            i,
            *sprite.add(0) as i32,
            *sprite.add(1) as i32,
            *sprite.add(2) as i32,
            *sprite.add(3) as i32,
        );
        i += 1;
    }
}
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
        b"[STAT-CHECK] frame=%llu cyc=%u pc=%04X bank=%u ly=%u mode=%u stat=%02X if=%02X ie=%02X reason=%s state=%X enable=%X active=%X prev=%u line=%u\n\0"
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
        b"[STAT-REQ] frame=%llu cyc=%u pc=%04X bank=%u ly=%u mode=%u stat=%02X reason=%s active=%X if_before=%02X if_after=%02X\n\0"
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
        b"[IRQ-SVC] frame=%llu cyc=%u pc=%04X bank=%u sp=%04X vec=%04X name=%s bit=%02X if_before=%02X ie=%02X\n\0"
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
