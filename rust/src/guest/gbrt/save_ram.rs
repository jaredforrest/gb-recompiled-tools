#[no_mangle]
pub unsafe extern "C" fn gb_context_save_battery_snapshot(
    ctx: *mut GBContext,
    data: *const u8,
    size: size_t,
) -> bool {
    if ctx.is_null()
        || (*ctx).eram.is_null()
        || (*ctx).eram_size == 0
        || (*ctx).callbacks.save_battery_ram.is_none()
        || data.is_null()
        || size != (*ctx).eram_size
    {
        return false;
    }
    if (*ctx).persistence_load_failed {
        fprintf(
            stderr,
            b"[GBRT] Refusing to overwrite persistence after a rejected load\n\0" as *const u8
                as *const ::core::ffi::c_char,
        );
        return false;
    }
    let mut save_id: [::core::ffi::c_char; 64] = [0; 64];
    gb_context_get_save_id(ctx, &raw mut save_id as *mut ::core::ffi::c_char);
    let ram_result: bool = (*ctx)
        .callbacks
        .save_battery_ram
        .expect("non-null function pointer")(
        ctx,
        &raw mut save_id as *mut ::core::ffi::c_char,
        data as *const ::core::ffi::c_void,
        size,
    );
    if ram_result {
        printf(
            b"[GBRT] Saved battery RAM for '%s'\n\0" as *const u8 as *const ::core::ffi::c_char,
            &raw mut save_id as *mut ::core::ffi::c_char,
        );
    } else {
        printf(
            b"[GBRT] Failed to save battery RAM for '%s'\n\0" as *const u8
                as *const ::core::ffi::c_char,
            &raw mut save_id as *mut ::core::ffi::c_char,
        );
    }
    return ram_result;
}
#[no_mangle]
pub unsafe extern "C" fn gb_context_save_ram(ctx: *mut GBContext) -> bool {
    if ctx.is_null() || (*ctx).eram.is_null() || (*ctx).eram_size == 0 {
        return false;
    }
    let ram_result: bool = gb_context_save_battery_snapshot(ctx, (*ctx).eram, (*ctx).eram_size);
    let mut rtc_result: bool = true;
    if !(*ctx).rom.is_null()
        && (*ctx).rom_size > 0x147
        && gb_cart_type_has_rtc(*(*ctx).rom.add(0x147)) as i32 != 0
    {
        rtc_result = gb_context_save_rtc(ctx);
    }
    return ram_result as i32 != 0 && rtc_result as i32 != 0;
}
