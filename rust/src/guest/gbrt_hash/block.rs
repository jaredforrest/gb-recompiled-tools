const K: [uint32_t; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0xfc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x6ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

#[inline]
unsafe fn message_schedule(padded: *const u8, offset: usize) -> [u32; 64] {
    let mut w = [0u32; 64];
    let mut index_0: size_t = 0 as size_t;
    while index_0 < 16 as size_t {
        let position: size_t = offset.wrapping_add(index_0.wrapping_mul(4 as size_t));
        w[index_0 as usize] = (*padded.offset(position as isize) as uint32_t)
            << 24 as ::core::ffi::c_uint
            | (*padded.offset(position.wrapping_add(1 as size_t) as isize) as uint32_t)
                << 16 as ::core::ffi::c_uint
            | (*padded.offset(position.wrapping_add(2 as size_t) as isize) as uint32_t)
                << 8 as ::core::ffi::c_uint
            | *padded.offset(position.wrapping_add(3 as size_t) as isize) as uint32_t;
        index_0 = index_0.wrapping_add(1);
    }
    let mut index_1: size_t = 16 as size_t;
    while index_1 < 64 as size_t {
        let s0: uint32_t = rotate_right(
            w[index_1.wrapping_sub(15 as size_t) as usize],
            7 as ::core::ffi::c_uint,
        ) as uint32_t
            ^ rotate_right(
                w[index_1.wrapping_sub(15 as size_t) as usize],
                18 as ::core::ffi::c_uint,
            ) as uint32_t
            ^ w[index_1.wrapping_sub(15 as size_t) as usize] >> 3 as ::core::ffi::c_uint;
        let s1: uint32_t = rotate_right(
            w[index_1.wrapping_sub(2 as size_t) as usize],
            17 as ::core::ffi::c_uint,
        ) as uint32_t
            ^ rotate_right(
                w[index_1.wrapping_sub(2 as size_t) as usize],
                19 as ::core::ffi::c_uint,
            ) as uint32_t
            ^ w[index_1.wrapping_sub(2 as size_t) as usize] >> 10 as ::core::ffi::c_uint;
        w[index_1 as usize] = w[index_1.wrapping_sub(16 as size_t) as usize]
            .wrapping_add(s0)
            .wrapping_add(w[index_1.wrapping_sub(7 as size_t) as usize])
            .wrapping_add(s1);
        index_1 = index_1.wrapping_add(1);
    }
    w
}

#[inline]
unsafe fn compress_block(h: &mut [u32; 8], w: &[u32; 64]) {
    let mut a: uint32_t = h[0];
    let mut b: uint32_t = h[1];
    let mut c: uint32_t = h[2];
    let mut d: uint32_t = h[3];
    let mut e: uint32_t = h[4];
    let mut f: uint32_t = h[5];
    let mut g: uint32_t = h[6];
    let mut hh: uint32_t = h[7];
    let mut index_2: size_t = 0 as size_t;
    while index_2 < 64 as size_t {
        let s1_0: uint32_t = rotate_right(e, 6 as ::core::ffi::c_uint) as uint32_t
            ^ rotate_right(e, 11 as ::core::ffi::c_uint) as uint32_t
            ^ rotate_right(e, 25 as ::core::ffi::c_uint) as uint32_t;
        let choose: uint32_t = e & f ^ !e & g;
        let temp1: uint32_t = hh
            .wrapping_add(s1_0)
            .wrapping_add(choose)
            .wrapping_add(K[index_2 as usize])
            .wrapping_add(w[index_2 as usize]);
        let s0_0: uint32_t = rotate_right(a, 2 as ::core::ffi::c_uint) as uint32_t
            ^ rotate_right(a, 13 as ::core::ffi::c_uint) as uint32_t
            ^ rotate_right(a, 22 as ::core::ffi::c_uint) as uint32_t;
        let majority: uint32_t = a & b ^ a & c ^ b & c;
        let temp2: uint32_t = s0_0.wrapping_add(majority);
        hh = g;
        g = f;
        f = e;
        e = d.wrapping_add(temp1);
        d = c;
        c = b;
        b = a;
        a = temp1.wrapping_add(temp2);
        index_2 = index_2.wrapping_add(1);
    }
    h[0] = h[0].wrapping_add(a);
    h[1] = h[1].wrapping_add(b);
    h[2] = h[2].wrapping_add(c);
    h[3] = h[3].wrapping_add(d);
    h[4] = h[4].wrapping_add(e);
    h[5] = h[5].wrapping_add(f);
    h[6] = h[6].wrapping_add(g);
    h[7] = h[7].wrapping_add(hh);
}
