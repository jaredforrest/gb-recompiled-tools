extern "C" {
    fn calloc(_: size_t, _: size_t) -> *mut ::core::ffi::c_void;
    fn free(_: *mut ::core::ffi::c_void);
    fn memset(
        _: *mut ::core::ffi::c_void,
        _: ::core::ffi::c_int,
        _: size_t,
    ) -> *mut ::core::ffi::c_void;
    fn memcpy(
        _: *mut ::core::ffi::c_void,
        _: *const ::core::ffi::c_void,
        _: size_t,
    ) -> *mut ::core::ffi::c_void;
    fn memcmp(
        _: *const ::core::ffi::c_void,
        _: *const ::core::ffi::c_void,
        _: size_t,
    ) -> ::core::ffi::c_int;
    fn strlen(_: *const ::core::ffi::c_char) -> size_t;
}
pub type size_t = usize;
pub type uint64_t = u64;
pub type uint32_t = u32;
pub type uint8_t = u8;
unsafe extern "C" fn rotate_right(
    mut value: uint32_t,
    mut count: ::core::ffi::c_uint,
) -> uint32_t {
    return value >> count | value << (32 as ::core::ffi::c_uint).wrapping_sub(count);
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_sha256(
    mut data: *const uint8_t,
    mut size: size_t,
    mut digest: *mut uint8_t,
) {
    static mut k: [uint32_t; 64] = [
        0x428a2f98 as ::core::ffi::c_uint,
        0x71374491 as ::core::ffi::c_uint,
        0xb5c0fbcf as ::core::ffi::c_uint,
        0xe9b5dba5 as ::core::ffi::c_uint,
        0x3956c25b as ::core::ffi::c_uint,
        0x59f111f1 as ::core::ffi::c_uint,
        0x923f82a4 as ::core::ffi::c_uint,
        0xab1c5ed5 as ::core::ffi::c_uint,
        0xd807aa98 as ::core::ffi::c_uint,
        0x12835b01 as ::core::ffi::c_uint,
        0x243185be as ::core::ffi::c_uint,
        0x550c7dc3 as ::core::ffi::c_uint,
        0x72be5d74 as ::core::ffi::c_uint,
        0x80deb1fe as ::core::ffi::c_uint,
        0x9bdc06a7 as ::core::ffi::c_uint,
        0xc19bf174 as ::core::ffi::c_uint,
        0xe49b69c1 as ::core::ffi::c_uint,
        0xefbe4786 as ::core::ffi::c_uint,
        0xfc19dc6 as ::core::ffi::c_uint,
        0x240ca1cc as ::core::ffi::c_uint,
        0x2de92c6f as ::core::ffi::c_uint,
        0x4a7484aa as ::core::ffi::c_uint,
        0x5cb0a9dc as ::core::ffi::c_uint,
        0x76f988da as ::core::ffi::c_uint,
        0x983e5152 as ::core::ffi::c_uint,
        0xa831c66d as ::core::ffi::c_uint,
        0xb00327c8 as ::core::ffi::c_uint,
        0xbf597fc7 as ::core::ffi::c_uint,
        0xc6e00bf3 as ::core::ffi::c_uint,
        0xd5a79147 as ::core::ffi::c_uint,
        0x6ca6351 as ::core::ffi::c_uint,
        0x14292967 as ::core::ffi::c_uint,
        0x27b70a85 as ::core::ffi::c_uint,
        0x2e1b2138 as ::core::ffi::c_uint,
        0x4d2c6dfc as ::core::ffi::c_uint,
        0x53380d13 as ::core::ffi::c_uint,
        0x650a7354 as ::core::ffi::c_uint,
        0x766a0abb as ::core::ffi::c_uint,
        0x81c2c92e as ::core::ffi::c_uint,
        0x92722c85 as ::core::ffi::c_uint,
        0xa2bfe8a1 as ::core::ffi::c_uint,
        0xa81a664b as ::core::ffi::c_uint,
        0xc24b8b70 as ::core::ffi::c_uint,
        0xc76c51a3 as ::core::ffi::c_uint,
        0xd192e819 as ::core::ffi::c_uint,
        0xd6990624 as ::core::ffi::c_uint,
        0xf40e3585 as ::core::ffi::c_uint,
        0x106aa070 as ::core::ffi::c_uint,
        0x19a4c116 as ::core::ffi::c_uint,
        0x1e376c08 as ::core::ffi::c_uint,
        0x2748774c as ::core::ffi::c_uint,
        0x34b0bcb5 as ::core::ffi::c_uint,
        0x391c0cb3 as ::core::ffi::c_uint,
        0x4ed8aa4a as ::core::ffi::c_uint,
        0x5b9cca4f as ::core::ffi::c_uint,
        0x682e6ff3 as ::core::ffi::c_uint,
        0x748f82ee as ::core::ffi::c_uint,
        0x78a5636f as ::core::ffi::c_uint,
        0x84c87814 as ::core::ffi::c_uint,
        0x8cc70208 as ::core::ffi::c_uint,
        0x90befffa as ::core::ffi::c_uint,
        0xa4506ceb as ::core::ffi::c_uint,
        0xbef9a3f7 as ::core::ffi::c_uint,
        0xc67178f2 as ::core::ffi::c_uint,
    ];
    let mut h: [uint32_t; 8] = [
        0x6a09e667 as ::core::ffi::c_uint,
        0xbb67ae85 as ::core::ffi::c_uint,
        0x3c6ef372 as ::core::ffi::c_uint,
        0xa54ff53a as ::core::ffi::c_uint,
        0x510e527f as ::core::ffi::c_uint,
        0x9b05688c as ::core::ffi::c_uint,
        0x1f83d9ab as ::core::ffi::c_uint,
        0x5be0cd19 as ::core::ffi::c_uint,
    ];
    if digest.is_null() || data.is_null() && size != 0 as size_t {
        return;
    }
    let bit_size: uint64_t = (size as uint64_t).wrapping_mul(8 as uint64_t);
    let padded_size: size_t = size
        .wrapping_add(9 as size_t)
        .wrapping_add(63 as size_t)
        .wrapping_div(64 as size_t)
        .wrapping_mul(64 as size_t);
    let mut padded: *mut uint8_t = calloc(1 as size_t, padded_size) as *mut uint8_t;
    if padded.is_null() {
        memset(
            digest as *mut ::core::ffi::c_void,
            0 as ::core::ffi::c_int,
            32 as size_t,
        );
        return;
    }
    if size != 0 as size_t {
        memcpy(
            padded as *mut ::core::ffi::c_void,
            data as *const ::core::ffi::c_void,
            size,
        );
    }
    *padded.offset(size as isize) = 0x80 as uint8_t;
    let mut index: size_t = 0 as size_t;
    while index < 8 as size_t {
        *padded
            .offset(
                padded_size.wrapping_sub(1 as size_t).wrapping_sub(index) as isize,
            ) = (bit_size >> index.wrapping_mul(8 as size_t)) as uint8_t;
        index = index.wrapping_add(1);
    }
    let mut offset: size_t = 0 as size_t;
    while offset < padded_size {
        let mut w: [uint32_t; 64] = [
            0 as ::core::ffi::c_int as uint32_t,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
        ];
        let mut index_0: size_t = 0 as size_t;
        while index_0 < 16 as size_t {
            let position: size_t = offset
                .wrapping_add(index_0.wrapping_mul(4 as size_t));
            w[index_0 as usize] = (*padded.offset(position as isize) as uint32_t)
                << 24 as ::core::ffi::c_uint
                | (*padded.offset(position.wrapping_add(1 as size_t) as isize)
                    as uint32_t) << 16 as ::core::ffi::c_uint
                | (*padded.offset(position.wrapping_add(2 as size_t) as isize)
                    as uint32_t) << 8 as ::core::ffi::c_uint
                | *padded.offset(position.wrapping_add(3 as size_t) as isize)
                    as uint32_t;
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
                ^ w[index_1.wrapping_sub(15 as size_t) as usize]
                    >> 3 as ::core::ffi::c_uint;
            let s1: uint32_t = rotate_right(
                w[index_1.wrapping_sub(2 as size_t) as usize],
                17 as ::core::ffi::c_uint,
            ) as uint32_t
                ^ rotate_right(
                    w[index_1.wrapping_sub(2 as size_t) as usize],
                    19 as ::core::ffi::c_uint,
                ) as uint32_t
                ^ w[index_1.wrapping_sub(2 as size_t) as usize]
                    >> 10 as ::core::ffi::c_uint;
            w[index_1 as usize] = w[index_1.wrapping_sub(16 as size_t) as usize]
                .wrapping_add(s0)
                .wrapping_add(w[index_1.wrapping_sub(7 as size_t) as usize])
                .wrapping_add(s1);
            index_1 = index_1.wrapping_add(1);
        }
        let mut a: uint32_t = h[0 as ::core::ffi::c_int as usize];
        let mut b: uint32_t = h[1 as ::core::ffi::c_int as usize];
        let mut c: uint32_t = h[2 as ::core::ffi::c_int as usize];
        let mut d: uint32_t = h[3 as ::core::ffi::c_int as usize];
        let mut e: uint32_t = h[4 as ::core::ffi::c_int as usize];
        let mut f: uint32_t = h[5 as ::core::ffi::c_int as usize];
        let mut g: uint32_t = h[6 as ::core::ffi::c_int as usize];
        let mut hh: uint32_t = h[7 as ::core::ffi::c_int as usize];
        let mut index_2: size_t = 0 as size_t;
        while index_2 < 64 as size_t {
            let s1_0: uint32_t = rotate_right(e, 6 as ::core::ffi::c_uint) as uint32_t
                ^ rotate_right(e, 11 as ::core::ffi::c_uint) as uint32_t
                ^ rotate_right(e, 25 as ::core::ffi::c_uint) as uint32_t;
            let choose: uint32_t = e & f ^ !e & g;
            let temp1: uint32_t = hh
                .wrapping_add(s1_0)
                .wrapping_add(choose)
                .wrapping_add(k[index_2 as usize])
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
        h[0 as ::core::ffi::c_int as usize] = h[0 as ::core::ffi::c_int as usize]
            .wrapping_add(a);
        h[1 as ::core::ffi::c_int as usize] = h[1 as ::core::ffi::c_int as usize]
            .wrapping_add(b);
        h[2 as ::core::ffi::c_int as usize] = h[2 as ::core::ffi::c_int as usize]
            .wrapping_add(c);
        h[3 as ::core::ffi::c_int as usize] = h[3 as ::core::ffi::c_int as usize]
            .wrapping_add(d);
        h[4 as ::core::ffi::c_int as usize] = h[4 as ::core::ffi::c_int as usize]
            .wrapping_add(e);
        h[5 as ::core::ffi::c_int as usize] = h[5 as ::core::ffi::c_int as usize]
            .wrapping_add(f);
        h[6 as ::core::ffi::c_int as usize] = h[6 as ::core::ffi::c_int as usize]
            .wrapping_add(g);
        h[7 as ::core::ffi::c_int as usize] = h[7 as ::core::ffi::c_int as usize]
            .wrapping_add(hh);
        offset = (offset as ::core::ffi::c_uint).wrapping_add(64 as ::core::ffi::c_uint)
            as size_t as size_t;
    }
    free(padded as *mut ::core::ffi::c_void);
    let mut index_3: size_t = 0 as size_t;
    while index_3 < 8 as size_t {
        *digest.offset(index_3.wrapping_mul(4 as size_t) as isize) = (h[index_3 as usize]
            >> 24 as ::core::ffi::c_uint) as uint8_t;
        *digest
            .offset(
                index_3.wrapping_mul(4 as size_t).wrapping_add(1 as size_t) as isize,
            ) = (h[index_3 as usize] >> 16 as ::core::ffi::c_uint) as uint8_t;
        *digest
            .offset(
                index_3.wrapping_mul(4 as size_t).wrapping_add(2 as size_t) as isize,
            ) = (h[index_3 as usize] >> 8 as ::core::ffi::c_uint) as uint8_t;
        *digest
            .offset(
                index_3.wrapping_mul(4 as size_t).wrapping_add(3 as size_t) as isize,
            ) = h[index_3 as usize] as uint8_t;
        index_3 = index_3.wrapping_add(1);
    }
}
unsafe extern "C" fn hex_value(mut value: ::core::ffi::c_char) -> ::core::ffi::c_int {
    if value as ::core::ffi::c_int >= '0' as i32
        && value as ::core::ffi::c_int <= '9' as i32
    {
        return value as ::core::ffi::c_int - '0' as i32;
    }
    if value as ::core::ffi::c_int >= 'a' as i32
        && value as ::core::ffi::c_int <= 'f' as i32
    {
        return value as ::core::ffi::c_int - 'a' as i32 + 10 as ::core::ffi::c_int;
    }
    if value as ::core::ffi::c_int >= 'A' as i32
        && value as ::core::ffi::c_int <= 'F' as i32
    {
        return value as ::core::ffi::c_int - 'A' as i32 + 10 as ::core::ffi::c_int;
    }
    return -(1 as ::core::ffi::c_int);
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_sha256_matches_hex(
    mut data: *const uint8_t,
    mut size: size_t,
    mut expected_hex: *const ::core::ffi::c_char,
) -> ::core::ffi::c_int {
    let mut expected: [uint8_t; 32] = [0; 32];
    let mut actual: [uint8_t; 32] = [0; 32];
    if expected_hex.is_null() || strlen(expected_hex) != 64 as size_t {
        return 0 as ::core::ffi::c_int;
    }
    let mut index: size_t = 0 as size_t;
    while index < 32 as size_t {
        let high: ::core::ffi::c_int = hex_value(
            *expected_hex.offset(index.wrapping_mul(2 as size_t) as isize),
        ) as ::core::ffi::c_int;
        let low: ::core::ffi::c_int = hex_value(
            *expected_hex
                .offset(
                    index.wrapping_mul(2 as size_t).wrapping_add(1 as size_t) as isize,
                ),
        ) as ::core::ffi::c_int;
        if high < 0 as ::core::ffi::c_int || low < 0 as ::core::ffi::c_int {
            return 0 as ::core::ffi::c_int;
        }
        expected[index as usize] = (high << 4 as ::core::ffi::c_int | low) as uint8_t;
        index = index.wrapping_add(1);
    }
    gbrt_sha256(data, size, &raw mut actual as *mut uint8_t);
    return (memcmp(
        &raw mut actual as *mut uint8_t as *const ::core::ffi::c_void,
        &raw mut expected as *mut uint8_t as *const ::core::ffi::c_void,
        ::core::mem::size_of::<[uint8_t; 32]>() as size_t,
    ) == 0 as ::core::ffi::c_int) as ::core::ffi::c_int;
}
