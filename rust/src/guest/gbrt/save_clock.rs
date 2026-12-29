unsafe extern "C" fn gb_context_save_rtc(ctx: *mut GBContext) -> bool {
    if ctx.is_null()
        || (*ctx).rom.is_null()
        || (*ctx).rom_size <= 0x149
        || (*ctx).callbacks.save_rtc_data.is_none()
    {
        return false;
    }
    if !gb_cart_type_has_rtc(*(*ctx).rom.add(0x147)) {
        return false;
    }
    let mut persisted: GBRTCPersistedState = core::mem::zeroed();
    persisted.saved_unix_time = gb_context_current_unix_time(ctx);
    persisted.cycle_remainder = (*ctx).rtc.last_time;
    persisted.s = (*ctx).rtc.s;
    persisted.m = (*ctx).rtc.m;
    persisted.h = (*ctx).rtc.h;
    persisted.dl = (*ctx).rtc.dl;
    persisted.dh = (*ctx).rtc.dh;
    persisted.latched_s = (*ctx).rtc.latched_s;
    persisted.latched_m = (*ctx).rtc.latched_m;
    persisted.latched_h = (*ctx).rtc.latched_h;
    persisted.latched_dl = (*ctx).rtc.latched_dl;
    persisted.latched_dh = (*ctx).rtc.latched_dh;
    persisted.latch_state = (*ctx).rtc.latch_state;
    let mut serialized: [u8; 40] = [0; 40];
    gbrt_encode_rtc_persistence(&raw mut serialized as *mut u8, &raw mut persisted);
    let mut save_id: [::core::ffi::c_char; 64] = [0; 64];
    gb_context_get_save_id(ctx, &raw mut save_id as *mut ::core::ffi::c_char);
    let result: bool = (*ctx)
        .callbacks
        .save_rtc_data
        .expect("non-null function pointer")(
        ctx,
        &raw mut save_id as *mut ::core::ffi::c_char,
        &raw mut serialized as *mut u8 as *const ::core::ffi::c_void,
        ::core::mem::size_of::<[u8; 40]>() as size_t,
    );
    if result {
        printf(
            b"[GBRT] Saved RTC data for '%s' (serialization v%u)\n\0" as *const u8
                as *const ::core::ffi::c_char,
            &raw mut save_id as *mut ::core::ffi::c_char,
            2,
        );
    } else {
        printf(
            b"[GBRT] Failed to save RTC data for '%s'\n\0" as *const u8
                as *const ::core::ffi::c_char,
            &raw mut save_id as *mut ::core::ffi::c_char,
        );
    }
    return result;
}
