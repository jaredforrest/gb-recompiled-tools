// DMG OAM corruption during CPU bus accesses.

unsafe extern "C" fn gbrt_load_oam_word(oam: *const u8, offset: size_t) -> u16 {
    return (*oam.offset(offset as isize) as i32
        | (*oam.offset(offset.wrapping_add(1) as isize) as u16 as i32) << 8) as u16;
}
unsafe extern "C" fn gbrt_store_oam_word(oam: *mut u8, offset: size_t, value: u16) {
    *oam.offset(offset as isize) = value as u8;
    *oam.offset(offset.wrapping_add(1) as isize) = (value as i32 >> 8) as u8;
}
unsafe extern "C" fn gbrt_dmg_accessed_oam_row(
    ctx: *const GBContext,
    row_out: *mut size_t,
) -> bool {
    if ctx.is_null()
        || (*ctx).ppu.is_null()
        || row_out.is_null()
        || gb_is_cgb_hardware(ctx) as i32 != 0
    {
        return false;
    }
    let ppu: *const GBPPU = (*ctx).ppu as *const GBPPU;
    let normal_oam_scan: bool = (*ppu).mode as u32 == PPU_MODE_OAM as i32 as u32;
    let lcd_startup_oam_scan: bool =
        (*ppu).mode as u32 == PPU_MODE_HBLANK as i32 as u32 && (*ppu).lcd_startup_phase as u32 == 1;
    if (*ppu).lcdc as i32 & 0x80 == 0
        || !normal_oam_scan && !lcd_startup_oam_scan
        || (*ppu).ly as i32 >= 144
    {
        return false;
    }
    let mut row: size_t = 0;
    if normal_oam_scan {
        row = 8usize.wrapping_add((*ppu).mode_cycles.wrapping_div(4).wrapping_mul(8) as size_t);
    } else {
        if (*ppu).mode_cycles < 6 {
            return false;
        }
        row = 8usize.wrapping_add(
            (*ppu)
                .mode_cycles
                .wrapping_sub(6)
                .wrapping_div(4)
                .wrapping_mul(8) as size_t,
        );
    }
    if row >= 0xa0 {
        return false;
    }
    *row_out = row;
    return true;
}
unsafe extern "C" fn gbrt_trigger_oam_bug_write(ctx: *mut GBContext, address: u16) {
    if (address as i32) < 0xfe00 || address as i32 >= 0xff00 {
        return;
    }
    s3_commit(ctx);
    let mut row: size_t = 0;
    let row_valid: bool = gbrt_dmg_accessed_oam_row(ctx, &raw mut row) as bool;
    if gbrt_trace_enabled {
        let ppu: *const GBPPU = if !ctx.is_null() && !(*ctx).ppu.is_null() {
            (*ctx).ppu as *const GBPPU
        } else {
            ::core::ptr::null::<GBPPU>()
        };
        fprintf(
            stderr,
            b"[OAM-BUG] access=write addr=%04X model=%u ly=%u mode=%u visible=%u startup=%u dot=%u row=%s%zu cycles=%u pc=%04X\n\0"
                as *const u8 as *const ::core::ffi::c_char,
            address as i32,
            if !ctx.is_null() {
                (*ctx).config.model as u32
            } else {
                0
            },
            if !ppu.is_null() {
                (*ppu).ly as u32
            } else {
                0
            },
            if !ppu.is_null() {
                (*ppu).mode as u32
            } else {
                0
            },
            if !ppu.is_null() {
                (*ppu).visible_mode as u32
            } else {
                0
            },
            if !ppu.is_null() {
                (*ppu).lcd_startup_phase as u32
            } else {
                0
            },
            if !ppu.is_null() {
                (*ppu).mode_cycles as u32
            } else {
                0
            },
            if row_valid as i32 != 0 {
                b"\0" as *const u8 as *const ::core::ffi::c_char
            } else {
                b"none/\0" as *const u8 as *const ::core::ffi::c_char
            },
            row,
            if !ctx.is_null() { (*ctx).cycles } else { 0 },
            if !ctx.is_null() {
                (*ctx).pc as u32
            } else {
                0
            },
        );
    }
    if !row_valid {
        return;
    }
    super::ppu::invalidate_objects();
    let current: u16 = gbrt_load_oam_word((*ctx).oam, row) as u16;
    let previous_first: u16 = gbrt_load_oam_word((*ctx).oam, row.wrapping_sub(8)) as u16;
    let previous_third: u16 = gbrt_load_oam_word((*ctx).oam, row.wrapping_sub(4)) as u16;
    let glitched: u16 = ((current as i32 ^ previous_third as i32)
        & (previous_first as i32 ^ previous_third as i32)
        ^ previous_third as i32) as u16;
    gbrt_store_oam_word((*ctx).oam, row, glitched);
    memcpy(
        (*ctx).oam.offset(row as isize).add(2) as *mut ::core::ffi::c_void,
        (*ctx).oam.offset(row as isize).offset(-(6 as isize)) as *const ::core::ffi::c_void,
        6,
    );
}
unsafe extern "C" fn gbrt_oam_read_secondary(a: u16, b: u16, c: u16, d: u16) -> u16 {
    return (b as i32 & (a as i32 | c as i32 | d as i32) | a as i32 & c as i32 & d as i32) as u16;
}
unsafe extern "C" fn gbrt_oam_read_tertiary(
    a: u16,
    b: u16,
    c: u16,
    d: u16,
    e: u16,
    variant: u32,
) -> u16 {
    if variant == 1 {
        return (c as i32 | a as i32 & b as i32 & d as i32 & e as i32) as u16;
    }
    if variant == 2 {
        return (c as i32 & (a as i32 | b as i32 | d as i32 | e as i32)
            | a as i32 & b as i32 & d as i32 & e as i32) as u16;
    }
    return (c as i32 & (a as i32 | b as i32 | d as i32 | e as i32) | b as i32 & d as i32 & e as i32)
        as u16;
}
unsafe extern "C" fn gbrt_oam_read_quaternary_dmg(
    b: u16,
    c: u16,
    d: u16,
    e: u16,
    f: u16,
    g: u16,
    h: u16,
) -> u16 {
    return (e as i32
        & (h as i32 | g as i32 | !(d as i32) as u16 as i32 & f as i32 | c as i32 | b as i32)
        | c as i32 & g as i32 & h as i32) as u16;
}
unsafe extern "C" fn gbrt_trigger_oam_bug_read(ctx: *mut GBContext, address: u16) {
    if (address as i32) < 0xfe00 || address as i32 >= 0xff00 {
        return;
    }
    s3_commit(ctx);
    let mut row: size_t = 0;
    let row_valid: bool = gbrt_dmg_accessed_oam_row(ctx, &raw mut row) as bool;
    if gbrt_trace_enabled {
        let ppu: *const GBPPU = if !ctx.is_null() && !(*ctx).ppu.is_null() {
            (*ctx).ppu as *const GBPPU
        } else {
            ::core::ptr::null::<GBPPU>()
        };
        fprintf(
            stderr,
            b"[OAM-BUG] access=read addr=%04X model=%u ly=%u mode=%u visible=%u startup=%u dot=%u row=%s%zu cycles=%u pc=%04X\n\0"
                as *const u8 as *const ::core::ffi::c_char,
            address as i32,
            if !ctx.is_null() {
                (*ctx).config.model as u32
            } else {
                0
            },
            if !ppu.is_null() {
                (*ppu).ly as u32
            } else {
                0
            },
            if !ppu.is_null() {
                (*ppu).mode as u32
            } else {
                0
            },
            if !ppu.is_null() {
                (*ppu).visible_mode as u32
            } else {
                0
            },
            if !ppu.is_null() {
                (*ppu).lcd_startup_phase as u32
            } else {
                0
            },
            if !ppu.is_null() {
                (*ppu).mode_cycles as u32
            } else {
                0
            },
            if row_valid as i32 != 0 {
                b"\0" as *const u8 as *const ::core::ffi::c_char
            } else {
                b"none/\0" as *const u8 as *const ::core::ffi::c_char
            },
            row,
            if !ctx.is_null() { (*ctx).cycles } else { 0 },
            if !ctx.is_null() {
                (*ctx).pc as u32
            } else {
                0
            },
        );
    }
    if !row_valid {
        return;
    }
    super::ppu::invalidate_objects();
    if row & 0x18 == 0x10 {
        gbrt_store_oam_word(
            (*ctx).oam,
            row.wrapping_sub(8),
            gbrt_oam_read_secondary(
                gbrt_load_oam_word((*ctx).oam, row.wrapping_sub(16)),
                gbrt_load_oam_word((*ctx).oam, row.wrapping_sub(8)),
                gbrt_load_oam_word((*ctx).oam, row),
                gbrt_load_oam_word((*ctx).oam, row.wrapping_sub(4)),
            ),
        );
        if row < 0x98 {
            memcpy(
                (*ctx).oam.offset(row as isize).offset(-(16 as isize)) as *mut ::core::ffi::c_void,
                (*ctx).oam.offset(row as isize).offset(-(8 as isize)) as *const ::core::ffi::c_void,
                8,
            );
        }
    } else if row & 0x18 == 0 {
        let mut variant: u32 = 1;
        if row == 0x20 {
            variant = 2;
        } else if row == 0x60 {
            variant = 3;
        }
        let mut glitched: u16 = 0;
        if row == 0x40 {
            glitched = gbrt_oam_read_quaternary_dmg(
                gbrt_load_oam_word((*ctx).oam, row),
                gbrt_load_oam_word((*ctx).oam, row.wrapping_sub(4)),
                gbrt_load_oam_word((*ctx).oam, row.wrapping_sub(6)),
                gbrt_load_oam_word((*ctx).oam, row.wrapping_sub(8)),
                gbrt_load_oam_word((*ctx).oam, row.wrapping_sub(14)),
                gbrt_load_oam_word((*ctx).oam, row.wrapping_sub(16)),
                gbrt_load_oam_word((*ctx).oam, row.wrapping_sub(32)),
            );
        } else {
            glitched = gbrt_oam_read_tertiary(
                gbrt_load_oam_word((*ctx).oam, row),
                gbrt_load_oam_word((*ctx).oam, row.wrapping_sub(4)),
                gbrt_load_oam_word((*ctx).oam, row.wrapping_sub(8)),
                gbrt_load_oam_word((*ctx).oam, row.wrapping_sub(16)),
                gbrt_load_oam_word((*ctx).oam, row.wrapping_sub(32)),
                variant,
            );
        }
        gbrt_store_oam_word((*ctx).oam, row.wrapping_sub(8), glitched);
        if row < 0x98 {
            memcpy(
                (*ctx).oam.offset(row as isize).offset(-(16 as isize)) as *mut ::core::ffi::c_void,
                (*ctx).oam.offset(row as isize).offset(-(8 as isize)) as *const ::core::ffi::c_void,
                8,
            );
            memcpy(
                (*ctx).oam.offset(row as isize).offset(-(32 as isize)) as *mut ::core::ffi::c_void,
                (*ctx).oam.offset(row as isize).offset(-(8 as isize)) as *const ::core::ffi::c_void,
                8,
            );
        }
    } else {
        let glitched_0: u16 = (gbrt_load_oam_word((*ctx).oam, row.wrapping_sub(8)) as i32
            | gbrt_load_oam_word((*ctx).oam, row) as i32
                & gbrt_load_oam_word((*ctx).oam, row.wrapping_sub(4)) as i32)
            as u16;
        gbrt_store_oam_word((*ctx).oam, row.wrapping_sub(8), glitched_0);
        gbrt_store_oam_word((*ctx).oam, row, glitched_0);
    }
    memcpy(
        (*ctx).oam.offset(row as isize) as *mut ::core::ffi::c_void,
        (*ctx).oam.offset(row as isize).offset(-(8 as isize)) as *const ::core::ffi::c_void,
        8,
    );
    if row == 0x80 {
        memcpy(
            (*ctx).oam as *mut ::core::ffi::c_void,
            (*ctx).oam.offset(row as isize) as *const ::core::ffi::c_void,
            8,
        );
    }
}
