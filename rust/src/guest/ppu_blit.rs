#[inline]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
unsafe fn blit_tiles(
    surface: Surface,
    words: *const u16,
    dst: u32,
    mut skip: u32,
    mut len: u32,
    left: u32,
    right: u32,
) {
    if len == 0 {
        return;
    }
    if flat_pixels(surface.pixels.add(dst as usize), surface.bgp, len) {
        return;
    }
    let n: u32 = if len == 160 {
        21
    } else {
        skip.wrapping_add(len).wrapping_add(7).wrapping_div(8)
    };
    let entry = strip_entry(surface);
    let tag: u32 = n << 8 | surface.bgp as u32;
    let mut out: *mut u8 = surface.pixels.offset(dst as isize);
    let mut origin: u32 = (*entry).start;
    if (*entry).tag != tag || !same_strip((&raw const (*entry).words).cast(), words, n as usize) {
        let (start, lo, hi) = changed_strip(entry, words, tag, n, origin);
        origin = start;
        (*entry).start = origin;
        (*entry).tag = tag;
        memcpy(
            &raw mut (*entry).words as *mut u16 as *mut ::core::ffi::c_void,
            words as *const ::core::ffi::c_void,
            (n as usize).wrapping_mul(2),
        );
        decode_strip(surface, entry, words, origin, lo, hi);
    }
    if len == 160 && left == 0 && right == 160 {
        copy_view(
            out,
            (&raw const (*entry).shades).cast(),
            (origin * 8 + skip) as usize,
        );
        return;
    }
    let temp_0: *const u8 =
        (&raw mut (*entry).shades as *mut u8).offset(origin.wrapping_mul(8) as isize);
    if len == 160 {
        skip = skip.wrapping_add(left);
        out = out.offset(left as isize);
        len = right.wrapping_sub(left);
    }
    memcpy(
        out as *mut ::core::ffi::c_void,
        temp_0.offset(skip as isize) as *const ::core::ffi::c_void,
        len as usize,
    );
}

#[inline(always)]
unsafe fn strip_entry(surface: Surface) -> *mut Strip {
    let idx: u32 = ((surface.ly as i32 + surface.scy as i32) % 144) as u32;
    let cache: *mut Strip = strip_mem[idx.wrapping_div(12) as usize] as *mut Strip;
    if cache.is_null() {
        abort();
    }
    let entry: *mut Strip = cache.offset(idx.wrapping_rem(12) as isize) as *mut Strip;
    entry
}

#[inline(always)]
unsafe fn changed_strip(
    entry: *mut Strip,
    words: *const u16,
    tag: u32,
    n: u32,
    mut origin: u32,
) -> (u32, u32, u32) {
    let mut lo: u32 = 0;
    let mut hi: u32 = n;
    if n == 21
        && (*entry).tag == tag
        && memcmp(
            (&raw mut (*entry).words as *mut u16).add(1) as *const ::core::ffi::c_void,
            words as *const ::core::ffi::c_void,
            40,
        ) == 0
    {
        if origin == 2 {
            memmove(
                &raw mut (*entry).shades as *mut u8 as *mut ::core::ffi::c_void,
                (&raw mut (*entry).shades as *mut u8).add(24) as *const ::core::ffi::c_void,
                160,
            );
            origin = 0;
        } else {
            origin = origin.wrapping_add(1);
        }
        lo = 20;
    } else if n == 21
        && (*entry).tag == tag
        && memcmp(
            &raw mut (*entry).words as *mut u16 as *const ::core::ffi::c_void,
            words.add(1) as *const ::core::ffi::c_void,
            40,
        ) == 0
    {
        if origin == 0 {
            memmove(
                (&raw mut (*entry).shades as *mut u8).add(24) as *mut ::core::ffi::c_void,
                &raw mut (*entry).shades as *mut u8 as *const ::core::ffi::c_void,
                160,
            );
            origin = 2;
        } else {
            origin = origin.wrapping_sub(1);
        }
        hi = 1;
    } else if (*entry).tag == tag {
        (lo, hi) = trim_strip(entry, words, n);
    } else {
        origin = 1;
    }
    (origin, lo, hi)
}

#[inline(always)]
unsafe fn trim_strip(entry: *mut Strip, words: *const u16, n: u32) -> (u32, u32) {
    let mut lo: u32 = 0;
    let mut hi: u32 = n;
    while lo < hi && *words.offset(lo as isize) as i32 == (*entry).words[lo as usize] as i32 {
        lo = lo.wrapping_add(1);
    }
    while hi > lo
        && *words.offset(hi.wrapping_sub(1) as isize) as i32
            == (*entry).words[hi.wrapping_sub(1) as usize] as i32
    {
        hi = hi.wrapping_sub(1);
    }
    (lo, hi)
}

#[inline(always)]
unsafe fn decode_strip(
    surface: Surface,
    entry: *mut Strip,
    words: *const u16,
    origin: u32,
    lo: u32,
    hi: u32,
) {
    let temp: *mut u8 =
        (&raw mut (*entry).shades as *mut u8).offset(origin.wrapping_mul(8) as isize);
    let table: *const Quartet = quartets(surface.bgp as u32);
    let mut i: u32 = lo;
    while i < hi {
        let bits: u32 = *words.offset(i as isize) as u32;
        let a: *const Quartet = table.offset((bits >> 4 & 15 | bits >> 8 & 240) as isize);
        let b: *const Quartet = table.offset((bits & 15 | bits >> 4 & 240) as isize);
        let q: *mut Word =
            temp.offset(i.wrapping_mul(8) as isize) as *mut ::core::ffi::c_void as *mut Word;
        *q.add(0) = (*a).shades as Word;
        *q.add(1) = (*b).shades as Word;
        i = i.wrapping_add(1);
    }
}
