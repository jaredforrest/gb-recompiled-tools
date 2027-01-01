include!("transfer_loops/span.rs");
#[no_mangle]
pub unsafe extern "C" fn global_transfer(c: *mut GBContext, kind: u32, slot: u32) {
    if transfer_blocked(c) {
        return;
    }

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
    let Some((a, b, start)) = transfer_sources(c, kind, n) else {
        return;
    };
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
    if touches_external_ram(c, start, kind) {
        repeat_stage = 0;
    }
    if kind == INTERLEAVE {
        interleave_bytes(c, (n, start), (dst, a, count), b, slot);
    } else {
        transfer_bytes(c, (n, start), (dst, a, count), kind);
    };
}
const CLEAR: u32 = 1;
const INTERLEAVE: u32 = 2;

#[inline]
unsafe fn transfer_blocked(c: *mut GBContext) -> bool {
    s3_cpu.owner != c
        || i32::from((*c).wram_bank) != 1
        || (*c).safe_ticks == 0
        || i32::from((*c).ime_pending) != 0
        || i32::from((*c).dma.active) != 0
        || i32::from((*c).dma.pending) != 0
}

#[inline]
unsafe fn transfer_sources(
    c: *mut GBContext,
    kind: u32,
    n: u32,
) -> Option<(*const u8, *const u8, u32)> {
    let mut a: *const u8 = core::ptr::null();
    let mut b: *const u8 = core::ptr::null();
    let mut start = (*c).hl.word as u32;
    if kind == 0 {
        a = span_read(c, (*c).de.word as u32, n);
        if a.is_null() {
            return None;
        }
    } else if kind == INTERLEAVE {
        if ((*c).de.word as u32).wrapping_add(1) < 2u32.wrapping_mul(n)
            || ((*c).bc.word as u32).wrapping_add(1) < 2u32.wrapping_mul(n)
            || start.wrapping_add(1) < 4u32.wrapping_mul(n)
        {
            return None;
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
            return None;
        }
        start = start.wrapping_add(1).wrapping_sub(4u32.wrapping_mul(n));
    }
    Some((a, b, start))
}

#[inline]
unsafe fn touches_external_ram(c: *mut GBContext, start: u32, kind: u32) -> bool {
    start >> 13 == 5
        || kind != CLEAR && i32::from((*c).de.word) >> 13 == 5
        || kind == INTERLEAVE && i32::from((*c).bc.word) >> 13 == 5
}
