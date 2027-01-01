#[no_mangle]
pub unsafe extern "C" fn gb_loop_poll(c: *mut GBContext) {
    if s3_cpu.owner == c {
        s3_poll_ly(c);
    }
}
#[no_mangle]
pub unsafe extern "C" fn gb_loop_stride(c: *mut GBContext) {
    if s3_cpu.owner != c || i32::from((*c).wram_bank) != 1 {
        return;
    }
    while i32::from((*c).hl.bytes().l) != i32::from((*c).af.bytes().a)
        && ((*c).hl.word as u32).wrapping_sub(0xc000) < 8192
        && s3_take(c, 40)
    {
        *(*c)
            .wram
            .offset((i32::from((*c).hl.word) - 0xc000) as isize) = (*c).bc.bytes().b;
        (*c).f_z = 0;
        gb_add16(c, (*c).de.word);
    }
}
unsafe extern "C" fn loop_ram(c: *mut GBContext, addr: u32, n: *mut u32) -> *mut u8 {
    if (*c).ram_enabled == 0
        || i32::from((*c).rtc_mode) != 0
        || (*c).eram.is_null()
        || (*c).eram_size == 0
        || i32::from((*c).mbc_type) != 0x13
    {
        return core::ptr::null_mut();
    }
    let pos = gb_eram_index(c, addr as u16) as u32;
    if *n > 0xc000u32.wrapping_sub(addr) {
        *n = 0xc000u32.wrapping_sub(addr);
    }
    if *n as usize > (*c).eram_size.wrapping_sub(pos as size_t) {
        *n = (*c).eram_size.wrapping_sub(pos as size_t) as u32;
    }
    repeat_stage = 0;
    return (*c).eram.offset(pos as isize);
}
unsafe extern "C" fn loop_copy(c: *mut GBContext, wide: i32) {
    let ticks: u32 = (if wide != 0 { 52 } else { 40 }) as u32;
    if s3_cpu.owner != c || (*c).safe_ticks <= ticks || i32::from((*c).wram_bank) != 1 {
        return;
    }
    let count: u32 = (if wide != 0 {
        i32::from((*c).bc.word)
    } else {
        i32::from((*c).bc.bytes().c)
    }) as u32;
    let from = (*c).hl.word as u32;
    let to = (*c).de.word as u32;
    if count < 2 || wide != 0 && count >= 0xfe00 {
        return;
    }
    let mut n = (*c).safe_ticks.wrapping_sub(1).wrapping_div(ticks);
    if n >= count {
        n = count.wrapping_sub(1);
    }
    let Some((src, n)) = copy_src(c, from, n) else {
        return;
    };
    let Some((dst, n)) = copy_dst(c, to, n) else {
        return;
    };
    if !s3_take(c, ticks.wrapping_mul(n)) {
        return;
    }
    copy_span(c, to, from, n, (dst, src));
    (*c).de.word = ((*c).de.word as u32).wrapping_add(n) as u16;
    (*c).hl.word = ((*c).hl.word as u32).wrapping_add(n) as u16;
    if wide != 0 {
        (*c).bc.word = ((*c).bc.word as u32).wrapping_sub(n) as u16;
        (*c).af.bytes_mut().a = (*c).bc.bytes().c;
        gb_or8(c, (*c).bc.bytes().b);
    } else {
        (*c).af.bytes_mut().a = *dst.offset(n.wrapping_sub(1) as isize);
        (*c).bc.bytes_mut().c = gb_dec8(c, count.wrapping_sub(n).wrapping_add(1) as u8);
    };
}
#[no_mangle]
pub unsafe extern "C" fn gb_loop_copy8(c: *mut GBContext) {
    loop_copy(c, 0);
}
#[no_mangle]
pub unsafe extern "C" fn gb_loop_copy16(c: *mut GBContext) {
    loop_copy(c, 1);
}

#[inline]
unsafe fn copy_src(c: *mut GBContext, from: u32, mut n: u32) -> Option<(*const u8, u32)> {
    let src: *const u8;
    if from < 0x8000 {
        let offset = from & 16383;
        if n > 16384u32.wrapping_sub(offset) {
            n = 16384u32.wrapping_sub(offset);
        }
        let base = (gb_resolve_rom_bank(c, from as u16) as u32)
            .wrapping_mul(16384)
            .wrapping_add(offset);
        if (base as size_t).wrapping_add(n as size_t) > (*c).rom_size {
            return None;
        }
        src = (*c).rom.offset(base as isize);
    } else if from >= 0xa000 && from < 0xc000 {
        src = loop_ram(c, from, &raw mut n);
        if src.is_null() {
            return None;
        }
    } else if from >= 0xc000 && from < 0xe000 {
        if n > 0xe000u32.wrapping_sub(from) {
            n = 0xe000u32.wrapping_sub(from);
        }
        src = (*c).wram.offset(from.wrapping_sub(0xc000) as isize);
    } else {
        return None;
    }
    Some((src, n))
}

#[inline]
unsafe fn copy_dst(c: *mut GBContext, to: u32, mut n: u32) -> Option<(*mut u8, u32)> {
    let dst: *mut u8;
    // Forward copies can consume bytes written earlier in the same loop.
    // Only disjoint WRAM writes can bypass per-byte stores.
    if to >= 0xc000 && to < 0xe000 {
        if n > 0xe000u32.wrapping_sub(to) {
            n = 0xe000u32.wrapping_sub(to);
        }
        dst = (*c).wram.offset(to.wrapping_sub(0xc000) as isize);
    } else if to >= 0xa000 && to < 0xc000 {
        dst = loop_ram(c, to, &raw mut n);
        if dst.is_null() {
            return None;
        }
    } else if to >= 0x8000 && to < 0xa000 && s3_cpu.vram_safe as i32 != 0 && (*c).vram_bank == 0 {
        if n > 0xa000u32.wrapping_sub(to) {
            n = 0xa000u32.wrapping_sub(to);
        }
        dst = (*c).vram.offset(to.wrapping_sub(0x8000) as isize);
    } else {
        return None;
    }
    Some((dst, n))
}

#[inline]
unsafe fn copy_span(c: *mut GBContext, to: u32, from: u32, n: u32, (dst, src): (*mut u8, *const u8)) {
    // Forward copies can consume bytes written earlier in the same loop.
    // Only disjoint WRAM writes can bypass per-byte stores.
    if to >= 0xc000 && (from.wrapping_add(n) <= to || to.wrapping_add(n) <= from) {
        memcpy(
            dst as *mut ::core::ffi::c_void,
            src as *const ::core::ffi::c_void,
            n as size_t,
        );
    } else {
        let mut i: u32 = 0;
        while i < n {
            let value = *src.offset(i as isize);
            if to < 0xa000 && *dst.offset(i as isize) as i32 != value as i32 {
                video_changed(c, to.wrapping_sub(0x8000).wrapping_add(i));
            }
            *dst.offset(i as isize) = value;
            i = i.wrapping_add(1);
        }
    }
}
