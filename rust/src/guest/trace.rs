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
use super::ppu::Scanline;
pub(super) unsafe fn gbrt_log_ppu_scanline(ctx: *mut GBContext, event: Scanline) {
    let Scanline {
        ly,
        mode,
        lcdc,
        stat,
        scx,
        scy,
        wx,
        wy,
        bgp,
        obp0,
        obp1,
        window_line,
        window_triggered,
    } = event;
    let frame_index: u64 = if !ctx.is_null() {
        (*ctx).completed_frames.wrapping_add(1)
    } else {
        0
    };

    if !gbrt_ppu_trace_enabled_for_frame(ctx, frame_index) {
        return;
    }
    let (visible, irq, dots, blank, sprites) = scanline_details((*ctx).ppu.cast(), mode);
    fprintf(
        (*ctx).ppu_trace_file as *mut ::core::ffi::c_void,
        b"[PPU-LINE] frame=%llu cyc=%u ly=%u mode=%u visible_mode=%u irq_mode=%u \
            mode3_dots=%u hblank_dots=%u sprites=%u lcdc=%02X stat=%02X scx=%u scy=%u wx=%u wy=%u \
            bgp=%02X obp0=%02X obp1=%02X window_line=%u window_triggered=%u\n\0"
            as *const u8 as *const ::core::ffi::c_char,
        frame_index as ::core::ffi::c_ulonglong,
        (*ctx).frame_cycles,
        ly as i32,
        mode as i32,
visible as i32, irq as i32, dots, blank, sprites,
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
i32::from(window_triggered),
    );
}
use super::ppu::RegisterWrite;
pub(super) unsafe fn gbrt_log_ppu_register_write(ctx: *mut GBContext, event: RegisterWrite) {
    let RegisterWrite {
        addr,
        old_value,
        new_value,
        ly,
        mode,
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
include!("trace/interrupts.rs");

#[inline]
unsafe fn scanline_details(ppu: *const GBPPU, mode: u8) -> (u8, u8, u32, u32, u32) {
    if ppu.is_null() {
        return (mode, mode, 0, 0, 0);
    }
    (
        (*ppu).visible_mode,
        (*ppu).stat_irq_mode,
        (*ppu).mode3_length as u32,
        (*ppu).hblank_length as u32,
        (*ppu).visible_sprite_count as u32,
    )
}
