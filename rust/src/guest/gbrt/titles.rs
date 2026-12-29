unsafe extern "C" fn gb_cart_type_has_battery(type_0: u8) -> bool {
    match type_0 as i32 {
        3 | 6 | 9 | 13 | 15 | 16 | 19 | 27 | 30 | 34 | 255 => {
            return true;
        }
        _ => {}
    }
    return false;
}
unsafe extern "C" fn gb_cart_type_has_rtc(type_0: u8) -> bool {
    match type_0 as i32 {
        15 | 16 => return true,
        _ => {}
    }
    return false;
}
unsafe extern "C" fn gb_context_get_rom_title(
    ctx: *const GBContext,
    title: *mut ::core::ffi::c_char,
) {
    memset(title as *mut ::core::ffi::c_void, 0, 17);
    if ctx.is_null() || (*ctx).rom.is_null() || (*ctx).rom_size <= 0x143 {
        strcpy(
            title as *mut ::core::ffi::c_char,
            b"UNKNOWN_GAME\0" as *const u8 as *const ::core::ffi::c_char,
        );
        return;
    }
    memcpy(
        title as *mut ::core::ffi::c_void,
        (*ctx).rom.add(0x134) as *mut u8 as *const ::core::ffi::c_void,
        16,
    );
    let mut i: i32 = 0;
    while i < 16 {
        if *title.offset(i as isize) as i32 == 0
            || (*title.offset(i as isize) as i32) < 32
            || *title.offset(i as isize) as i32 > 126
        {
            *title.offset(i as isize) = 0 as ::core::ffi::c_char;
        }
        i += 1;
    }
    if *title.add(0) as i32 == 0 {
        strcpy(
            title as *mut ::core::ffi::c_char,
            b"UNKNOWN_GAME\0" as *const u8 as *const ::core::ffi::c_char,
        );
    }
}
unsafe extern "C" fn gb_context_get_save_id(
    ctx: *const GBContext,
    save_id: *mut ::core::ffi::c_char,
) {
    if save_id.is_null() {
        return;
    }
    memset(save_id as *mut ::core::ffi::c_void, 0, 64);
    if !ctx.is_null() && (*ctx).save_id[0] as i32 != 0 {
        snprintf(
            save_id as *mut ::core::ffi::c_char,
            64,
            b"%s\0" as *const u8 as *const ::core::ffi::c_char,
            &raw const (*ctx).save_id as *const ::core::ffi::c_char,
        );
        return;
    }
    let mut title: [::core::ffi::c_char; 17] = [0; 17];
    gb_context_get_rom_title(ctx, &raw mut title as *mut ::core::ffi::c_char);
    snprintf(
        save_id as *mut ::core::ffi::c_char,
        64,
        b"%s\0" as *const u8 as *const ::core::ffi::c_char,
        &raw mut title as *mut ::core::ffi::c_char,
    );
}
unsafe extern "C" fn gb_save_id_differs_from_legacy_title(
    ctx: *const GBContext,
    save_id: *const ::core::ffi::c_char,
) -> bool {
    let mut legacy_title: [::core::ffi::c_char; 17] = [0; 17];
    gb_context_get_rom_title(ctx, &raw mut legacy_title as *mut ::core::ffi::c_char);
    return strcmp(save_id, &raw mut legacy_title as *mut ::core::ffi::c_char) != 0;
}
