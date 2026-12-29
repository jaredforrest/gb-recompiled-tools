unsafe extern "C" fn gbrt_load_ppu_trace_config() {
    if gbrt_ppu_trace_config_loaded {
        return;
    }
    gbrt_ppu_trace_config_loaded = true;
    let trace_path: *const ::core::ffi::c_char =
        getenv(b"GBRT_PPU_TRACE\0" as *const u8 as *const ::core::ffi::c_char);
    if !trace_path.is_null() && *trace_path.add(0) as i32 != '\0' as i32 {
        gbrt_ppu_trace_filename = strdup(trace_path);
    }
    let frame_spec: *const ::core::ffi::c_char =
        getenv(b"GBRT_PPU_TRACE_FRAMES\0" as *const u8 as *const ::core::ffi::c_char);
    if frame_spec.is_null() || *frame_spec.add(0) as i32 == '\0' as i32 {
        return;
    }
    let spec_copy: *mut ::core::ffi::c_char = strdup(frame_spec);
    if spec_copy.is_null() {
        return;
    }
    let dash: *mut ::core::ffi::c_char = strchr(spec_copy, '-' as i32);
    if !dash.is_null() {
        *dash = '\0' as i32 as ::core::ffi::c_char;
        gbrt_ppu_trace_start_frame = strtoull(
            spec_copy,
            ::core::ptr::null_mut::<*mut ::core::ffi::c_char>(),
            10,
        ) as u64;
        gbrt_ppu_trace_end_frame = strtoull(
            dash.add(1),
            ::core::ptr::null_mut::<*mut ::core::ffi::c_char>(),
            10,
        ) as u64;
    } else {
        gbrt_ppu_trace_start_frame = strtoull(
            spec_copy,
            ::core::ptr::null_mut::<*mut ::core::ffi::c_char>(),
            10,
        ) as u64;
        gbrt_ppu_trace_end_frame = gbrt_ppu_trace_start_frame;
    }
    free(spec_copy as *mut ::core::ffi::c_void);
}
unsafe extern "C" fn gbrt_ppu_trace_enabled_for_frame(
    ctx: *const GBContext,
    frame_index: u64,
) -> bool {
    if ctx.is_null() || (*ctx).ppu_trace_file.is_null() || gbrt_ppu_trace_filename.is_null() {
        return false;
    }
    if gbrt_ppu_trace_start_frame == 0 && gbrt_ppu_trace_end_frame == 0 {
        return true;
    }
    return frame_index >= gbrt_ppu_trace_start_frame && frame_index <= gbrt_ppu_trace_end_frame;
}
unsafe extern "C" fn gbrt_log_oam_write(
    ctx: *mut GBContext,
    addr: u16,
    value: u8,
    accepted: u8,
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
        b"[OAM-WRITE] frame=%llu cyc=%u pc=%04X bank=%u ly=%u mode=%u addr=%04X val=%02X accepted=%u reason=%s\n\0"
            as *const u8 as *const ::core::ffi::c_char,
        frame_index as ::core::ffi::c_ulonglong,
        (*ctx).frame_cycles,
        (*ctx).pc as i32,
        gb_resolve_rom_bank(ctx, (*ctx).pc) as u32,
        *(*ctx).io.add(0x44) as i32,
        *(*ctx).io.add(0x41) as i32
            & 0x3,
        addr as i32,
        value as i32,
        accepted as i32,
        if !reason.is_null() {
            reason
        } else {
            b"-\0" as *const u8 as *const ::core::ffi::c_char
        },
    );
}
unsafe extern "C" fn gbrt_log_dma_start(ctx: *mut GBContext, source_high: u8) {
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
        b"[DMA-START] frame=%llu cyc=%u pc=%04X bank=%u ly=%u mode=%u src=%02X00\n\0" as *const u8
            as *const ::core::ffi::c_char,
        frame_index as ::core::ffi::c_ulonglong,
        (*ctx).frame_cycles,
        (*ctx).pc as i32,
        gb_resolve_rom_bank(ctx, (*ctx).pc) as u32,
        *(*ctx).io.add(0x44) as i32,
        *(*ctx).io.add(0x41) as i32 & 0x3,
        source_high as i32,
    );
}
unsafe extern "C" fn gbrt_log_vram_write(
    ctx: *mut GBContext,
    addr: u16,
    value: u8,
    accepted: u8,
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
        b"[VRAM-WRITE] frame=%llu cyc=%u pc=%04X bank=%u ly=%u mode=%u addr=%04X val=%02X accepted=%u reason=%s\n\0"
            as *const u8 as *const ::core::ffi::c_char,
        frame_index as ::core::ffi::c_ulonglong,
        (*ctx).frame_cycles,
        (*ctx).pc as i32,
        gb_resolve_rom_bank(ctx, (*ctx).pc) as u32,
        *(*ctx).io.add(0x44) as i32,
        *(*ctx).io.add(0x41) as i32
            & 0x3,
        addr as i32,
        value as i32,
        accepted as i32,
        if !reason.is_null() {
            reason
        } else {
            b"-\0" as *const u8 as *const ::core::ffi::c_char
        },
    );
}
