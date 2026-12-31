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
    commit_at!(ctx, app::barriers::OAM_READ);
    let mut row: size_t = 0;
    let row_valid: bool = gbrt_dmg_accessed_oam_row(ctx, &raw mut row) as bool;
    trace_oam(ctx, address, row, row_valid, false);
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
        oam_read_complex(ctx, row);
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

#[inline(always)]
unsafe fn oam_read_complex(ctx: *mut GBContext, row: size_t) {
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
}
