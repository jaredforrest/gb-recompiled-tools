//! Parallel 160 x 144 DMG display packing. Each worker owns disjoint rows.
/// # Safety
/// Source contains 23040 aligned bytes, destination contains 5760 writable bytes.
/// Masks contain five aligned words. The caller exclusively owns its output rows.
#[inline(never)]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
pub unsafe fn ink_rows<const FAST: bool>(
    src: *const u32,
    dst: *mut u8,
    masks: *const u32,
    first: u32,
    end: u32,
) {
    for group in first..end.min(5) {
        let mut mask = *masks.add(group as usize);
        if group == 4 {
            mask &= 0xffff;
        }
        while mask != 0 {
            let bit = mask.trailing_zeros();
            let n = (mask >> bit).trailing_ones();
            let start = (group * 32 + bit) as usize * 40;
            let stop = start + n as usize * 40;
            mask = if bit + n == 32 {
                0
            } else {
                mask & (u32::MAX << (bit + n))
            };
            if FAST {
                pack_run(src.add(start), dst.add(start), stop - start);
                continue;
            }
            let mut i = start;
            while i < stop {
                for j in 0..4 {
                    let shades = *src.add(i + j);
                    *dst.add(i + j) = (shades.wrapping_mul(0x01041040) >> 24) as u8;
                }
                i += 4;
            }
        }
    }
}

// A run contains a multiple of 40 output bytes. Keeping the two cursors
// separate lets Xtensa use immediate offsets instead of adjusting addresses
// for every byte. Keep this loop out of the mask scanner's register set.
#[inline(never)]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
unsafe fn pack_run(mut src: *const u32, mut dst: *mut u8, mut len: usize) {
    debug_assert_eq!(len % 8, 0);
    while len != 0 {
        for i in 0..8 {
            *dst.add(i) = ((*src.add(i)).wrapping_mul(0x01041040) >> 24) as u8;
        }
        src = src.add(8);
        dst = dst.add(8);
        len -= 8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_quartets_and_split_masks() {
        let mut src = [0u32; 5760];
        for (i, s) in src.iter_mut().enumerate() {
            *s = u32::from_le_bytes(core::array::from_fn(|j| ((i >> (2 * j)) & 3) as u8));
        }
        for m in [0, u32::MAX, 0x7fffffff, 0x80000000, 0xa55555aa] {
            let mut dst = [0x5a; 5760];
            let mask = [m; 5];
            unsafe {
                for (a, b) in [(0, 2), (2, 5)] {
                    ink_rows::<false>(src.as_ptr(), dst.as_mut_ptr(), mask.as_ptr(), a, b);
                }
            }
            let mut fast = [0x5a; 5760];
            unsafe {
                ink_rows::<true>(src.as_ptr(), fast.as_mut_ptr(), mask.as_ptr(), 0, 5);
            }
            assert_eq!(fast, dst);
            for (i, v) in dst.into_iter().enumerate() {
                assert_eq!(
                    v,
                    if m & (1 << ((i / 40) % 32)) != 0 {
                        i as u8
                    } else {
                        0x5a
                    }
                );
            }
        }
    }
}
