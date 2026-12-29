static mut dmg_rows: [DmgTileRow; 128] = [DmgTileRow {
    key: 0,
    shades: [0; 8],
}; 128];
#[inline]
unsafe extern "C" fn dmg_decode(p: *const GBPPU, lo: u32, hi: u32) -> *mut DmgTileRow {
    let key: u32 = 0x1000000 | (((*p).bgp as i32) << 16) as u32 | hi << 8 | lo;
    let row: *mut DmgTileRow = (&raw mut dmg_rows as *mut DmgTileRow)
        .offset(((lo ^ hi.wrapping_mul(37) ^ lo >> 4 ^ hi >> 3) & 127) as isize)
        as *mut DmgTileRow;
    if (*row).key != key as u32 {
        static mut lut: [PaletteEntry; 256] = [PaletteEntry {
            palette: 0,
            shades: [0; 4],
        }; 256];
        let mut k: u32 = 0;
        while k < 8 {
            let idx: u32 = lo >> k & 15 | (hi >> k & 15) << 4;
            if lut[idx as usize].palette != 256u32.wrapping_add((*p).bgp as u32) {
                let mut b: u32 = 0;
                while b < 4 {
                    let raw: u32 = idx >> b & 1 | idx >> b.wrapping_add(3) & 2;
                    let shade: u8 = apply_palette(raw as u8, (*p).bgp);
                    lut[idx as usize].shades[3u32.wrapping_sub(b) as usize] = shade;
                    b = b.wrapping_add(1);
                }
                lut[idx as usize].palette = 256u32.wrapping_add((*p).bgp as u32);
            }
            memcpy(
                (&raw mut (*row).shades as *mut u8)
                    .add(4)
                    .offset(-(k as isize)) as *mut ::core::ffi::c_void,
                &raw mut (*(&raw mut lut as *mut PaletteEntry).offset(idx as isize)).shades
                    as *mut u8 as *const ::core::ffi::c_void,
                4,
            );
            k = k.wrapping_add(4);
        }
        (*row).key = key as u32;
    }
    return row;
}
#[inline]
unsafe fn flat_pixels(dst: *mut u8, bgp: u8, len: u32) -> bool {
    let shade = bgp & 3;
    if bgp != shade * 85 {
        return false;
    }
    core::ptr::write_bytes(dst, shade, len as usize);
    true
}

#[derive(Clone, Copy)]
struct Surface {
    pixels: *mut u8,
    ly: u8,
    scy: u8,
    bgp: u8,
}
impl Surface {
    #[inline(always)]
    unsafe fn live(p: *mut GBPPU) -> Self {
        Self {
            pixels: (&raw mut (*p).framebuffer).cast(),
            ly: (*p).ly,
            scy: (*p).scy,
            bgp: (*p).bgp,
        }
    }
}

#[inline]
unsafe extern "C" fn quartets(pal: u32) -> *const Quartet {
    static mut table: [Quartet; 256] = [Quartet { shades: 0 }; 256];
    static mut tag: u32 = 0;
    if tag != pal.wrapping_add(1) {
        tag = pal.wrapping_add(1);
        let mut i: u32 = 0;
        while i < 256 {
            let a: u32 = pal >> (i >> 2 & 2 | i >> 5 & 4) & 3;
            let b: u32 = pal >> (i >> 1 & 2 | i >> 4 & 4) & 3;
            let c: u32 = pal >> (i & 2 | i >> 3 & 4) & 3;
            let d: u32 = pal >> (i << 1 & 2 | i >> 2 & 4) & 3;
            table[i as usize] = Quartet {
                shades: a as u32 | (b as u32) << 8 | (c as u32) << 16 | (d as u32) << 24,
            };
            i = i.wrapping_add(1);
        }
    }
    return &raw mut table as *mut Quartet;
}
#[no_mangle]
pub static mut use_local: bool = false;
#[no_mangle]
pub static mut strip_mem: [*mut ::core::ffi::c_void; 12] =
    [::core::ptr::null::<::core::ffi::c_void>() as *mut ::core::ffi::c_void; 12];
// The strip holds 184 pixels, aligned to a word. The viewport begins
// at 0..=23 and spans 160 bytes. Joining adjacent words avoids unaligned
// loads on fine scroll, with at most one extra word read inside the strip.
#[inline(always)]
unsafe fn copy_scrolled<const SHIFT: u32>(out: *mut u32, src: *const u32) {
    let mut carry = src.read();
    // Eight words share address arithmetic and the loop branch on Xtensa.
    for block in 0..5 {
        let base = block * 8;
        macro_rules! emit {
            ($i:literal) => {{
                let next = src.add(base + $i + 1).read();
                out.add(base + $i)
                    .write((carry >> SHIFT) | (next << (32 - SHIFT)));
                carry = next;
            }};
        }
        emit!(0);
        emit!(1);
        emit!(2);
        emit!(3);
        emit!(4);
        emit!(5);
        emit!(6);
        emit!(7);
    }
}

#[inline(never)]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
unsafe fn copy_view(out: *mut u8, strip: *const u8, offset: usize) {
    debug_assert!(offset <= 23);
    if cfg!(target_endian = "little") && out.cast::<u32>().is_aligned() {
        let dst = out.cast::<u32>();
        let src = strip.cast::<u32>().add(offset / 4);
        match offset & 3 {
            1 => copy_scrolled::<8>(dst, src),
            2 => copy_scrolled::<16>(dst, src),
            3 => copy_scrolled::<24>(dst, src),
            _ => core::ptr::copy_nonoverlapping(src, dst, 40),
        }
    } else {
        core::ptr::copy_nonoverlapping(strip.add(offset), out, 160);
    }
}

// Compare a full strip exactly. The final halfword must be checked
// separately, as the word after it belongs to the next field.
#[inline(always)]
unsafe fn same_strip(a: *const u16, b: *const u16, n: usize) -> bool {
    if n != 21 || !b.cast::<u32>().is_aligned() {
        return memcmp(a.cast(), b.cast(), 2 * n) == 0;
    }
    // Strip.words starts immediately after the aligned u32 tag.
    debug_assert!(a.cast::<u32>().is_aligned());
    if *a.add(20) != *b.add(20) {
        return false;
    }
    for i in 0..10 {
        if a.cast::<u32>().add(i).read() != b.cast::<u32>().add(i).read() {
            return false;
        }
    }
    true
}
