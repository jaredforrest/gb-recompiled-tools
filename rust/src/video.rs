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
            // SAFETY: The two spans cover five mask words and operate on separate full-frame buffers.
            unsafe {
                for (a, b) in [(0, 2), (2, 5)] {
                    ink_rows::<false>(src.as_ptr(), dst.as_mut_ptr(), mask.as_ptr(), a, b);
                }
            }
            let mut fast = [0x5a; 5760];
            // SAFETY: Five mask words bound the 144 rows. The 5760-byte output cannot alias the input.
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

/// Give the display worker the first 7/16 of dirty rows. The producer is
/// already running, so it keeps the larger half. Both halves are disjoint
/// even when the boundary falls inside a mask word.
pub fn split_rows(mut rows: [u32; 5]) -> Option<([u32; 5], [u32; 5])> {
    rows[4] &= 0xffff;
    let total: u32 = rows.iter().map(|m| m.count_ones()).sum();
    if total < 64 {
        return None;
    }
    let mut left = total * 7 / 16;
    let mut worker = [0; 5];
    for (part, mask) in worker.iter_mut().zip(&mut rows) {
        let count = mask.count_ones();
        if count <= left {
            *part = core::mem::take(mask);
            left -= count;
        } else {
            if *mask == u32::MAX {
                *part = (1 << left) - 1;
                *mask ^= *part;
            } else {
                let original = *mask;
                for _ in 0..left {
                    *mask &= *mask - 1;
                }
                *part = original ^ *mask;
            }
            break;
        }
        if left == 0 {
            break;
        }
    }
    Some((worker, rows))
}

#[test]
fn partition_sparse_and_dense_rows() {
    let mut seed = 1u32;
    for i in 0usize..10000 {
        let mut rows = core::array::from_fn(|_| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            seed
        });
        if i < 145 {
            rows = core::array::from_fn(|g| {
                let n = i.saturating_sub(g * 32).min(32);
                ((1u64 << n) - 1) as u32
            });
        }
        rows[4] &= 0xffff;
        let total: u32 = rows.iter().map(|v| v.count_ones()).sum();
        let result = split_rows(rows);
        assert_eq!(result.is_some(), total >= 64);
        if let Some((a, b)) = result {
            assert_eq!(
                a.iter().map(|v| v.count_ones()).sum::<u32>(),
                total * 7 / 16
            );
            for g in 0..5 {
                assert_eq!(a[g] & b[g], 0);
                assert_eq!(a[g] | b[g], rows[g]);
            }
        }
    }
}
