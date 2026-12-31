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

unsafe fn trace_oam(
    ctx: *const GBContext,
    address: u16,
    row: size_t,
    row_valid: bool,
    write: bool,
) {
    if !gbrt_trace_enabled {
        return;
    }
    let p = if ctx.is_null() {
        core::ptr::null()
    } else {
        (*ctx).ppu as *const GBPPU
    };
    fprintf(
        stderr,
        b"[OAM-BUG] access=%s addr=%04X model=%u ly=%u mode=%u visible=%u \
         startup=%u dot=%u row=%s%zu cycles=%u pc=%04X\n\0".as_ptr().cast(),
if write {c"write".as_ptr()} else {c"read".as_ptr()},
address as i32, if ctx.is_null(){0}else{(*ctx).config.model as u32},
if p.is_null(){0}else{(*p).ly as u32},
if p.is_null(){0}else{(*p).mode as u32},
if p.is_null(){0}else{(*p).visible_mode as u32},
if p.is_null(){0}else{(*p).lcd_startup_phase as u32},
if p.is_null(){0}else{(*p).mode_cycles as u32},
if row_valid{c"".as_ptr()}else{c"none/".as_ptr()},row,
if ctx.is_null(){0}else{(*ctx).cycles},
if ctx.is_null(){0}else{(*ctx).pc as u32});
}
unsafe extern "C" fn gbrt_trigger_oam_bug_write(ctx: *mut GBContext, address: u16) {
    if (address as i32) < 0xfe00 || address as i32 >= 0xff00 {
        return;
    }
    commit_at!(ctx, app::barriers::OAM_WRITE);
    let mut row: size_t = 0;
    let row_valid: bool = gbrt_dmg_accessed_oam_row(ctx, &raw mut row) as bool;
    trace_oam(ctx, address, row, row_valid, true);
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
include!("oam_access_read.rs");
