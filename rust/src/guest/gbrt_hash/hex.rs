unsafe extern "C" fn hex_value(mut value: ::core::ffi::c_char) -> ::core::ffi::c_int {
    if value as ::core::ffi::c_int >= '0' as i32 && value as ::core::ffi::c_int <= '9' as i32 {
        return value as ::core::ffi::c_int - '0' as i32;
    }
    if value as ::core::ffi::c_int >= 'a' as i32 && value as ::core::ffi::c_int <= 'f' as i32 {
        return value as ::core::ffi::c_int - 'a' as i32 + 10 as ::core::ffi::c_int;
    }
    if value as ::core::ffi::c_int >= 'A' as i32 && value as ::core::ffi::c_int <= 'F' as i32 {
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
        let high: ::core::ffi::c_int =
            hex_value(*expected_hex.offset(index.wrapping_mul(2 as size_t) as isize))
                as ::core::ffi::c_int;
        let low: ::core::ffi::c_int = hex_value(
            *expected_hex
                .offset(index.wrapping_mul(2 as size_t).wrapping_add(1 as size_t) as isize),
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
