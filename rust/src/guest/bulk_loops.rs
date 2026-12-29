// s3_enter restricts the active window to a 64-bank MBC3 cartridge. Never cross a ROM window or the end of WRAM.
unsafe extern "C" fn bulk_source(c: *mut GBContext, a: u32, n: u32) -> *const u8 {
    if a < 0x8000 && (a & 16383).wrapping_add(n) <= 16384 {
        let b = (i32::from((*c).rom_bank_low) & 127) as u32;
        let bank: u32 = if a < 0x4000 {
            0
        } else if b != 0 {
            b & 63
        } else {
            1
        };
        return (*c)
            .rom
            .offset((bank << 14) as isize)
            .offset((a & 16383) as isize);
    }
    if a >= 0xc000 && a.wrapping_add(n) <= 0xe000 {
        return (*c).wram.offset(a.wrapping_sub(0xc000) as isize);
    }
    return core::ptr::null();
}
#[no_mangle]
pub unsafe extern "C" fn bulk_find(c: *mut GBContext, stop: u32) {
    if s3_cpu.owner != c || i32::from((*c).wram_bank) != 1 || (*c).safe_ticks <= 28 {
        return;
    }
    let mut n = (*c).safe_ticks.wrapping_sub(1).wrapping_div(28);
    let mut room = (16384 - (i32::from((*c).hl.word) & 16383)) as u32;
    if i32::from((*c).hl.word) >= 0xc000 && (i32::from((*c).hl.word)) < 0xe000 {
        room = (0xe000 - i32::from((*c).hl.word)) as u32;
    }
    if n > room {
        n = room;
    }
    let p = bulk_source(c, (*c).hl.word as u32, n);
    if p.is_null() {
        return;
    }
    let hit: *const u8 =
        memchr(p as *const ::core::ffi::c_void, stop as i32, n as size_t) as *const u8;
    if !hit.is_null() {
        n = hit.offset_from(p) as i32 as u32;
    }
    if n != 0 && s3_take(c, 28u32.wrapping_mul(n)) {
        (*c).hl.word = ((*c).hl.word as u32).wrapping_add(n) as u16;
        (*c).af.bytes_mut().a = *p.offset(n.wrapping_sub(1) as isize);
        gb_cp8(c, stop as u8);
    }
}
#[no_mangle]
pub unsafe extern "C" fn bulk_fill(c: *mut GBContext) {
    if s3_cpu.owner != c
        || i32::from((*c).wram_bank) != 1
        || (*c).safe_ticks <= 24
        || ((*c).hl.word as u32).wrapping_sub(0xc000) >= 8192
    {
        return;
    }
    let mut n = (*c).safe_ticks.wrapping_sub(1).wrapping_div(24);
    if n >= (*c).bc.bytes().c as u32 && i32::from((*c).bc.bytes().c) != 0 {
        n = (i32::from((*c).bc.bytes().c) - 1) as u32;
    }
    if n > 255 {
        n = 255;
    }
    if n > (0xe000 - i32::from((*c).hl.word)) as u32 {
        n = (0xe000 - i32::from((*c).hl.word)) as u32;
    }
    if n != 0 && s3_take(c, 24u32.wrapping_mul(n)) {
        memset(
            (*c).wram
                .offset((i32::from((*c).hl.word) - 0xc000) as isize)
                as *mut ::core::ffi::c_void,
            i32::from((*c).af.bytes().a),
            n as size_t,
        );
        (*c).hl.word = ((*c).hl.word as u32).wrapping_add(n) as u16;
        (*c).bc.bytes_mut().c = gb_dec8(
            c,
            ((*c).bc.bytes().c as u32).wrapping_sub(n).wrapping_add(1) as u8,
        );
    }
}
#[no_mangle]
pub unsafe extern "C" fn bulk_strided(c: *mut GBContext, width: u32, extra: u32) {
    if s3_cpu.owner != c
        || i32::from((*c).wram_bank) != 1
        || ((*c).sp as u32).wrapping_sub(0xc002) > 8190
    {
        return;
    }
    // PUSH, load stride, ADD, POP, DEC and taken JR cost 64 T cycles.
    let cost = 64u32.wrapping_add(24u32.wrapping_mul(width));
    let stack = (*c).wram.offset((i32::from((*c).sp) - 0xc002) as isize);
    while i32::from((*c).bc.bytes().c) != 1
        && (*c).safe_ticks > cost
        && i32::from((*c).hl.word) >= 0xc000
        && ((*c).hl.word as u32).wrapping_add(width) <= 0xe000
    {
        let src = bulk_source(c, (*c).de.word as u32, width);
        if src.is_null()
            || (i32::from((*c).hl.word)) < i32::from((*c).sp)
                && ((*c).hl.word as u32).wrapping_add(width) > ((*c).sp as u32).wrapping_sub(2)
            || !s3_take(c, cost)
        {
            return;
        }
        *stack.add(1) = (*c).bc.bytes().b;
        *stack.add(0) = (*c).bc.bytes().c;
        let dst = (*c)
            .wram
            .offset((i32::from((*c).hl.word) - 0xc000) as isize);
        let mut i: u32 = 0;
        while i < width {
            (*c).af.bytes_mut().a = *src.offset(i as isize);
            *dst.offset(i as isize) = (*c).af.bytes().a;
            i = i.wrapping_add(1);
        }
        (*c).de.word = ((*c).de.word as u32).wrapping_add(width) as u16;
        (*c).hl.word = ((*c).hl.word as u32).wrapping_add(width.wrapping_sub(1)) as u16;
        gb_add16(c, extra as u16);
        (*c).bc.bytes_mut().b = *stack.add(1);
        (*c).bc.bytes_mut().c = gb_dec8(c, *stack.add(0));
    }
}
