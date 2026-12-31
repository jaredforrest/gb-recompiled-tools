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
unsafe extern "C" fn rotate_right(mut value: uint32_t, mut count: ::core::ffi::c_uint) -> uint32_t {
    return value >> count | value << (32 as ::core::ffi::c_uint).wrapping_sub(count);
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_sha256(
    mut data: *const uint8_t,
    mut size: size_t,
    mut digest: *mut uint8_t,
) {
    let mut h = INITIAL_HASH;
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
        *padded.offset(padded_size.wrapping_sub(1 as size_t).wrapping_sub(index) as isize) =
            (bit_size >> index.wrapping_mul(8 as size_t)) as uint8_t;
        index = index.wrapping_add(1);
    }
    let mut offset: size_t = 0 as size_t;
    while offset < padded_size {
        let words = message_schedule(padded, offset);
        compress_block(&mut h, &words);
        offset = (offset as ::core::ffi::c_uint).wrapping_add(64 as ::core::ffi::c_uint) as size_t
            as size_t;
    }
    free(padded as *mut ::core::ffi::c_void);
    for (i, word) in h.into_iter().enumerate() {
        digest
            .add(i * 4)
            .cast::<[u8; 4]>()
            .write(word.to_be_bytes());
    }
}
include!("gbrt_hash/hex.rs");
include!("gbrt_hash/block.rs");

const INITIAL_HASH: [uint32_t; 8] = [
    0x6a09e667 as ::core::ffi::c_uint,
    0xbb67ae85 as ::core::ffi::c_uint,
    0x3c6ef372 as ::core::ffi::c_uint,
    0xa54ff53a as ::core::ffi::c_uint,
    0x510e527f as ::core::ffi::c_uint,
    0x9b05688c as ::core::ffi::c_uint,
    0x1f83d9ab as ::core::ffi::c_uint,
    0x5be0cd19 as ::core::ffi::c_uint,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_digest_vectors() {
        for (message, expected) in [
            ("", "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"),
            ("abc", "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"),
            (
                "abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq",
                "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
            ),
        ] {
            let mut digest = [0; 32];
            // SAFETY: The input length is in bytes. The separate output holds all 32 digest bytes.
            unsafe { gbrt_sha256(message.as_ptr(), message.len(), digest.as_mut_ptr()) };
            let actual: String = digest.iter().map(|b| format!("{b:02x}")).collect();
            assert_eq!(actual, expected);
        }
    }
}
