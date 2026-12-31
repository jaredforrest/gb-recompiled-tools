#[inline]
unsafe fn json_registers(ctx: *const GBContext, file: *mut core::ffi::c_void) -> bool {
    let ppu: *const GBPPU = (*ctx).ppu as *const GBPPU;
    let flags: u8 = ((if (*ctx).f_z as i32 != 0 { 0x80 } else { 0 })
        | (if (*ctx).f_n as i32 != 0 { 0x40 } else { 0 })
        | (if (*ctx).f_h as i32 != 0 { 0x20 } else { 0 })
        | (if (*ctx).f_c as i32 != 0 { 0x10 } else { 0 })) as u8;
    let written: i32 = fprintf(
        file,
        b"{\n  \"a\": %u,\n  \"f\": %u,\n  \"b\": %u,\n  \"c\": %u,\n  \"d\": %u,\n  \
            \"e\": %u,\n  \"h\": %u,\n  \"l\": %u,\n  \"sp\": %u,\n  \"pc\": %u,\n  \"cycles\": %u,\n  \
            \"total_cycles\": %llu,\n  \"completed_frames\": %llu,\n  \"ly\": %u,\n  \"ppu_mode\": \
            %u,\n  \"rtc\": {\"seconds\": %u, \"minutes\": %u, \"hours\": %u, \"day_low\": %u, \
            \"day_high\": %u, \"cycle_remainder\": %llu, \"active\": %s},\n  \"hram_ff80_ff90\": [\0"
            as *const u8 as *const ::core::ffi::c_char,
        (*ctx).af.bytes().a as i32,
        flags as i32,
        (*ctx).bc.bytes().b as i32,
        (*ctx).bc.bytes().c as i32,
        (*ctx).de.bytes().d as i32,
        (*ctx).de.bytes().e as i32,
        (*ctx).hl.bytes().h as i32,
        (*ctx).hl.bytes().l as i32,
        (*ctx).sp as i32,
        (*ctx).pc as i32,
        (*ctx).cycles,
        (*ctx).total_cycles as ::core::ffi::c_ulonglong,
        (*ctx).completed_frames as ::core::ffi::c_ulonglong,
        if !ppu.is_null() {
            (*ppu).ly as i32
        } else {
            0
        },
        if !ppu.is_null() {
            (*ppu).mode as u32
        } else {
            0
        },
        (*ctx).rtc.s as i32,
        (*ctx).rtc.m as i32,
        (*ctx).rtc.h as i32,
        (*ctx).rtc.dl as i32,
        (*ctx).rtc.dh as i32,
        (*ctx).rtc.last_time as ::core::ffi::c_ulonglong,
        if (*ctx).rtc.active as i32 != 0 {
            b"true\0" as *const u8 as *const ::core::ffi::c_char
        } else {
            b"false\0" as *const u8 as *const ::core::ffi::c_char
        },
    ) as i32;
    written > 0
}

#[inline]
unsafe fn json_bytes(file: *mut core::ffi::c_void, data: *const u8, len: usize) -> bool {
    let mut success = true;
    let mut i: size_t = 0;
    while success as i32 != 0 && i < len {
        success = fprintf(
            file,
            b"%s%u\0" as *const u8 as *const ::core::ffi::c_char,
            (if i != 0 {
                b", \0" as *const u8 as *const ::core::ffi::c_char
            } else {
                b"\0" as *const u8 as *const ::core::ffi::c_char
            }),
            *data.offset(i as isize) as i32,
        ) > 0;
        i = i.wrapping_add(1);
    }
    success
}

#[inline]
unsafe fn json_memory(ctx: *const GBContext, file: *mut core::ffi::c_void) -> bool {
    let mut success = json_bytes(file, (*ctx).hram, 17);
    if success {
        success = fprintf(
            file,
            b"],\n  \"hram_ff80_fffe\": [\0" as *const u8 as *const ::core::ffi::c_char,
        ) > 0;
    }
    success = success && json_bytes(file, (*ctx).hram, 127);
    if success {
        success = fprintf(
            file,
            b"],\n  \"wram_bank_0_c000_cfff\": [\0" as *const u8 as *const ::core::ffi::c_char,
        ) > 0;
    }
    success = success && json_bytes(file, (*ctx).wram, 4096);
    if success {
        success = fprintf(
            file,
            b"],\n  \"wram_bank_1_d000_dfff\": [\0" as *const u8 as *const ::core::ffi::c_char,
        ) > 0;
    }
    success = success && json_bytes(file, (*ctx).wram.add(4096), 4096);
    if success {
        success = fprintf(
            file,
            b"],\n  \"eram_a000_a0ff\": [\0" as *const u8 as *const ::core::ffi::c_char,
        ) > 0;
    }
    success && json_bytes(file, (*ctx).eram, (*ctx).eram_size.min(256))
}
