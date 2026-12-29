// Validate entire spans before reserving time. Guest reads and writes must stay interleaved when ranges overlap.
unsafe extern "C" fn span_ram(c: *mut GBContext, addr: u32, n: u32) -> *mut u8 {
    if addr < 0x8000 || addr >= 0xe000 || (addr & 8191).wrapping_add(n) > 8192 {
        return core::ptr::null_mut();
    }
    if addr >= 0xc000 {
        return (*c).wram.offset(addr.wrapping_sub(0xc000) as isize);
    }
    if addr < 0xa000 {
        return if s3_cpu.vram_safe && (*c).vram_bank == 0 {
            (*c).vram.offset(addr.wrapping_sub(0x8000) as isize)
        } else {
            core::ptr::null_mut()
        };
    }
    if (*c).ram_enabled == 0
        || i32::from((*c).rtc_mode) != 0
        || (*c).eram.is_null()
        || (*c).eram_size == 0
        || i32::from((*c).mbc_type) != 0x13
    {
        return core::ptr::null_mut();
    }
    let pos = gb_eram_index(c, addr as u16) as u32;
    return if n as size_t <= (*c).eram_size.wrapping_sub(pos as size_t) {
        (*c).eram.offset(pos as isize)
    } else {
        core::ptr::null_mut()
    };
}
#[inline]
unsafe extern "C" fn span_read(c: *mut GBContext, a: u32, n: u32) -> *const u8 {
    return if a < 0x8000 {
        bulk_source(c, a, n)
    } else {
        span_ram(c, a, n) as *const u8
    };
}
#[inline]
unsafe extern "C" fn span_store(c: *mut GBContext, addr: u32, p: *mut u8, x: u8) {
    if addr < 0xa000 && *p != x {
        video_changed(c, addr.wrapping_sub(0x8000));
    }
    *p = x;
}
#[no_mangle]
pub unsafe extern "C" fn global_transfer(c: *mut GBContext, kind: u32, slot: u32) {
    if s3_cpu.owner != c
        || i32::from((*c).wram_bank) != 1
        || (*c).safe_ticks == 0
        || i32::from((*c).ime_pending) != 0
        || i32::from((*c).dma.active) != 0
        || i32::from((*c).dma.pending) != 0
    {
        return;
    }
    const CLEAR: u32 = 1;
    const INTERLEAVE: u32 = 2;
    let ticks: u32 = (if kind == INTERLEAVE { 136 } else { 40 }) as u32;
    let count: u32 = (if kind == INTERLEAVE {
        *(*c).hram.offset(slot as isize) as i32
    } else if kind != 0 {
        i32::from((*c).bc.word)
    } else {
        i32::from((*c).bc.bytes().c)
    }) as u32;
    if count < 2 || kind == CLEAR && count >= 0xfe00 {
        return;
    }
    let mut n = (*c).safe_ticks.wrapping_sub(1).wrapping_div(ticks);
    if n >= count {
        n = count.wrapping_sub(1);
    }
    if n == 0 {
        return;
    }
    let mut a: *const u8 = core::ptr::null();
    let mut b: *const u8 = core::ptr::null();
    let mut start = (*c).hl.word as u32;
    if kind == 0 {
        a = span_read(c, (*c).de.word as u32, n);
        if a.is_null() {
            return;
        }
    } else if kind == INTERLEAVE {
        if ((*c).de.word as u32).wrapping_add(1) < 2u32.wrapping_mul(n)
            || ((*c).bc.word as u32).wrapping_add(1) < 2u32.wrapping_mul(n)
            || start.wrapping_add(1) < 4u32.wrapping_mul(n)
        {
            return;
        }
        a = span_read(
            c,
            ((*c).de.word as u32)
                .wrapping_add(1)
                .wrapping_sub(2u32.wrapping_mul(n)),
            2u32.wrapping_mul(n),
        );
        b = span_read(
            c,
            ((*c).bc.word as u32)
                .wrapping_add(1)
                .wrapping_sub(2u32.wrapping_mul(n)),
            2u32.wrapping_mul(n),
        );
        if a.is_null() || b.is_null() {
            return;
        }
        start = start.wrapping_add(1).wrapping_sub(4u32.wrapping_mul(n));
    }
    let dst = span_ram(
        c,
        start,
        if kind == INTERLEAVE {
            4u32.wrapping_mul(n)
        } else {
            n
        },
    );
    if dst.is_null() || !s3_take(c, ticks.wrapping_mul(n)) {
        return;
    }
    if start >> 13 == 5
        || kind != CLEAR && i32::from((*c).de.word) >> 13 == 5
        || kind == INTERLEAVE && i32::from((*c).bc.word) >> 13 == 5
    {
        repeat_stage = 0;
    }
    if kind == INTERLEAVE {
        let mut i = 2u32.wrapping_mul(n);
        while i != 0 {
            let off = 2u32.wrapping_mul(i).wrapping_sub(1);
            span_store(
                c,
                start.wrapping_add(off),
                dst.offset(off as isize),
                *a.offset(i.wrapping_sub(1) as isize),
            );
            span_store(
                c,
                start.wrapping_add(off).wrapping_sub(1),
                dst.offset(off as isize).offset(-(1 as isize)),
                *b.offset(i.wrapping_sub(1) as isize),
            );
            i = i.wrapping_sub(1);
        }
        (*c).hl.word = ((*c).hl.word as u32).wrapping_sub(4u32.wrapping_mul(n)) as u16;
        (*c).de.word = ((*c).de.word as u32).wrapping_sub(2u32.wrapping_mul(n)) as u16;
        (*c).bc.word = ((*c).bc.word as u32).wrapping_sub(2u32.wrapping_mul(n)) as u16;
        let remaining = &mut *(*c).hram.offset(slot as isize);
        *remaining = gb_dec8(c, count.wrapping_sub(n).wrapping_add(1) as u8);
        (*c).af.bytes_mut().a = *remaining;
    } else {
        let mut index: u32 = 0;
        while index < n {
            span_store(
                c,
                start.wrapping_add(index),
                dst.offset(index as isize),
                (if kind != 0 {
                    0
                } else {
                    *a.offset(index as isize) as i32
                }) as u8,
            );
            index = index.wrapping_add(1);
        }
        (*c).hl.word = ((*c).hl.word as u32).wrapping_add(n) as u16;
        if kind != 0 {
            (*c).bc.word = ((*c).bc.word as u32).wrapping_sub(n) as u16;
            (*c).af.bytes_mut().a = (*c).bc.bytes().b;
            gb_or8(c, (*c).bc.bytes().c);
        } else {
            (*c).de.word = ((*c).de.word as u32).wrapping_add(n) as u16;
            (*c).af.bytes_mut().a = *dst.offset(n.wrapping_sub(1) as isize);
            (*c).bc.bytes_mut().c = gb_dec8(c, count.wrapping_sub(n).wrapping_add(1) as u8);
        }
    };
}
