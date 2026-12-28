//! Parallel 160 x 144 DMG display packing. Each worker owns disjoint rows.
/// # Safety
/// Source contains 23040 aligned bytes, destination contains 5760 writable bytes.
/// Masks contain five aligned words. The caller exclusively owns its output rows.
#[no_mangle]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
pub unsafe extern "C" fn ink_rows(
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
                    ink_rows(src.as_ptr(), dst.as_mut_ptr(), mask.as_ptr(), a, b);
                }
            }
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
