#[inline(always)]
unsafe fn paint_sprite(
    layout: TransferLayout,
    s: *const u8,
    left_0: i32,
    right_0: u32,
    mut occupied: u32,
) -> u32 {
    let k = layout.k;
    let flags: u32 = *s.add(1) as u32;
    let pal: u32 = (if flags & 0x10 != 0 {
        (*k).obp1 as i32
    } else {
        (*k).obp0 as i32
    }) as u32;
    let mut lo: u32 = *s.add(2) as u32;
    let mut hi: u32 = *s.add(3) as u32;
    if flags & 0x20 == 0 {
        (lo, hi) = reverse_planes(lo, hi);
    }
    let mut mask: u32 = (lo | hi) & !occupied;
    occupied |= mask;
    if left_0 < 0 {
        mask &= (255) << -left_0;
    }
    if right_0 > 160 {
        mask &= 255 >> right_0.wrapping_sub(160);
    }
    if flags & 0x80 == 0 && left_0 >= 0 && right_0 <= 160 && mask != 0 {
        paint_opaque(layout, left_0, mask, (lo, hi), pal);
    } else {
        paint_clipped(layout, left_0, mask, (lo, hi), (pal, flags));
    }
    occupied
}

#[inline(always)]
unsafe fn reverse_planes(mut lo: u32, mut hi: u32) -> (u32, u32) {
    static mut reverse: [u8; 256] = [
        0, 128, 64, 192, 32, 160, 96, 224, 16, 144, 80, 208, 48, 176, 112, 240, 8, 136, 72, 200,
        40, 168, 104, 232, 24, 152, 88, 216, 56, 184, 120, 248, 4, 132, 68, 196, 36, 164, 100, 228,
        20, 148, 84, 212, 52, 180, 116, 244, 12, 140, 76, 204, 44, 172, 108, 236, 28, 156, 92, 220,
        60, 188, 124, 252, 2, 130, 66, 194, 34, 162, 98, 226, 18, 146, 82, 210, 50, 178, 114, 242,
        10, 138, 74, 202, 42, 170, 106, 234, 26, 154, 90, 218, 58, 186, 122, 250, 6, 134, 70, 198,
        38, 166, 102, 230, 22, 150, 86, 214, 54, 182, 118, 246, 14, 142, 78, 206, 46, 174, 110,
        238, 30, 158, 94, 222, 62, 190, 126, 254, 1, 129, 65, 193, 33, 161, 97, 225, 17, 145, 81,
        209, 49, 177, 113, 241, 9, 137, 73, 201, 41, 169, 105, 233, 25, 153, 89, 217, 57, 185, 121,
        249, 5, 133, 69, 197, 37, 165, 101, 229, 21, 149, 85, 213, 53, 181, 117, 245, 13, 141, 77,
        205, 45, 173, 109, 237, 29, 157, 93, 221, 61, 189, 125, 253, 3, 131, 67, 195, 35, 163, 99,
        227, 19, 147, 83, 211, 51, 179, 115, 243, 11, 139, 75, 203, 43, 171, 107, 235, 27, 155, 91,
        219, 59, 187, 123, 251, 7, 135, 71, 199, 39, 167, 103, 231, 23, 151, 87, 215, 55, 183, 119,
        247, 15, 143, 79, 207, 47, 175, 111, 239, 31, 159, 95, 223, 63, 191, 127, 255,
    ];
    lo = reverse[lo as usize] as u32;
    hi = reverse[hi as usize] as u32;
    (lo, hi)
}

#[inline(always)]
unsafe fn paint_opaque(layout: TransferLayout, left_0: i32, mask: u32, (lo, hi): (u32, u32), pal: u32) {
    let TransferLayout { surface, base, .. } = layout;
    static mut lanes: [u32; 16] = [
        0, 0x1, 0x100, 0x101, 0x10000, 0x10001, 0x10100, 0x10101, 0x1000000, 0x1000001, 0x1000100,
        0x1000101, 0x1010000, 0x1010001, 0x1010100, 0x1010101,
    ];
    let p1: u32 = pal >> 2 & 3;
    let p2: u32 = pal >> 4 & 3;
    let p3: u32 = pal >> 6;
    let out: *mut u8 = surface.pixels.offset(base as isize).offset(left_0 as isize);
    let mut half: u32 = 0;
    while half < 8 {
        let m: u32 = mask >> half & 15;
        if !(m == 0) {
            let l: u32 = lanes[(lo >> half & 15) as usize];
            let h: u32 = lanes[(hi >> half & 15) as usize];
            let mut value: u32 = (l & !h)
                .wrapping_mul(p1 as u32)
                .wrapping_add((h & !l).wrapping_mul(p2 as u32))
                .wrapping_add((l & h).wrapping_mul(p3 as u32));
            let write_mask: u32 = lanes[m as usize].wrapping_mul(255);
            // An opaque quartet replaces its destination outright.
            let dst = out.add(half as usize).cast::<u32>();
            if m != 15 {
                value = dst.read_unaligned() & !write_mask | value & write_mask;
            }
            dst.write_unaligned(value);
        }
        half = half.wrapping_add(4);
    }
}

#[inline(always)]
unsafe fn paint_clipped(
    layout: TransferLayout,
    left_0: i32,
    mut mask: u32,
    (lo, hi): (u32, u32),
    (pal, flags): (u32, u32),
) {
    let TransferLayout {
        surface,
        k,
        base,
        skip,
        cut,
        first,
        bg_words,
    } = layout;
    while mask != 0 {
        let b: u32 = mask.trailing_zeros() as i32 as u32;
        mask &= mask.wrapping_sub(1);
        let x: u32 = (left_0 as u32).wrapping_add(b);
        if flags & 0x80 != 0 {
            let bit_0: u32 = if x < cut {
                skip.wrapping_add(x)
            } else {
                first.wrapping_add(x).wrapping_sub(cut)
            };
            let tile_base = if x < cut { 0 } else { bg_words };
            let index = tile_base.wrapping_add(bit_0 >> 3) as usize;
            let tile_row_bytes: u32 = u32::from((*k).data[index]);
            if tile_row_bytes & 0x8080 >> (bit_0 & 7) != 0 {
                continue;
            }
        }
        let raw: u32 = lo >> b & 1 | (hi >> b & 1) << 1;
        let shade: u32 = apply_palette(raw as u8, pal as u8) as u32;
        *surface.pixels.add(base.wrapping_add(x) as usize) = shade as u8;
    }
}
