unsafe extern "C" fn gb_context_try_load_rtc(ctx: *mut GBContext) -> bool {
    if ctx.is_null()
        || (*ctx).rom.is_null()
        || (*ctx).rom_size <= 0x149
        || (*ctx).callbacks.load_rtc_data.is_none()
    {
        return false;
    }
    if !gb_cart_type_has_rtc(*(*ctx).rom.add(0x147)) {
        return false;
    }
    if (*ctx).config.ignore_rtc_persistence {
        printf(
            b"[GBRT] RTC persistence load explicitly ignored\n\0" as *const u8
                as *const ::core::ffi::c_char,
        );
        return false;
    }
    let mut serialized: [u8; 40] = [0; 40];

    let mut save_id: [::core::ffi::c_char; 64] = [0; 64];
    gb_context_get_save_id(ctx, &raw mut save_id as *mut ::core::ffi::c_char);
    let mut legacy_title: [::core::ffi::c_char; 17] = [0; 17];
    let mut loaded_id: *const ::core::ffi::c_char = &raw mut save_id as *mut ::core::ffi::c_char;

    let mut loaded: bool = (*ctx)
        .callbacks
        .load_rtc_data
        .expect("non-null function pointer")(
        ctx,
        &raw mut save_id as *mut ::core::ffi::c_char,
        &raw mut serialized as *mut u8 as *mut ::core::ffi::c_void,
        ::core::mem::size_of::<[u8; 40]>() as size_t,
    );
    if !loaded
        && (*ctx).save_id[0] as i32 != 0
        && gb_save_id_differs_from_legacy_title(ctx, &raw mut save_id as *mut ::core::ffi::c_char)
            as i32
            != 0
    {
        gb_context_get_rom_title(ctx, &raw mut legacy_title as *mut ::core::ffi::c_char);
        loaded = (*ctx)
            .callbacks
            .load_rtc_data
            .expect("non-null function pointer")(
            ctx,
            &raw mut legacy_title as *mut ::core::ffi::c_char,
            &raw mut serialized as *mut u8 as *mut ::core::ffi::c_void,
            ::core::mem::size_of::<[u8; 40]>() as size_t,
        );
        if loaded {
            loaded_id = &raw mut legacy_title as *mut ::core::ffi::c_char;
        }
    }
    if !loaded {
        return false;
    }

    restore_rtc(ctx, serialized, loaded_id, loaded_id != save_id.as_ptr())
}

#[inline]
unsafe fn restore_rtc(
    ctx: *mut GBContext,
    serialized: [u8; 40],
    loaded_id: *const core::ffi::c_char,
    legacy: bool,
) -> bool {
    let mut persisted: GBRTCPersistedState = core::mem::zeroed();
    let mut persisted_version: u32 = 0;
    if !gbrt_decode_rtc_persistence(
        serialized.as_ptr(),
        &raw mut persisted,
        &raw mut persisted_version,
    ) {
        (*ctx).persistence_load_failed = true;
        fprintf(
            stderr,
            b"[GBRT] Rejected RTC data for '%s': unsupported magic or version; automatic persistence overwrite suppressed\n\0"
                as *const u8 as *const ::core::ffi::c_char,
            loaded_id,
        );
        return false;
    }
    (*ctx).rtc.s = persisted.s;
    (*ctx).rtc.m = persisted.m;
    (*ctx).rtc.h = persisted.h;
    (*ctx).rtc.dl = persisted.dl;
    (*ctx).rtc.dh = persisted.dh;
    (*ctx).rtc.latched_s = persisted.latched_s;
    (*ctx).rtc.latched_m = persisted.latched_m;
    (*ctx).rtc.latched_h = persisted.latched_h;
    (*ctx).rtc.latched_dl = persisted.latched_dl;
    (*ctx).rtc.latched_dh = persisted.latched_dh;
    (*ctx).rtc.latch_state = persisted.latch_state;
    (*ctx).rtc.last_time = persisted.cycle_remainder.wrapping_rem(4194304);
    (*ctx).rtc.active = (*ctx).rtc.dh as u32 & 0x40 == 0;
    let now_u64: u64 = gb_context_current_unix_time(ctx);
    if (*ctx).rtc.active as i32 != 0 && persisted.saved_unix_time > 0 && now_u64 > 0 {
        if now_u64 > persisted.saved_unix_time {
            gb_rtc_advance_seconds(ctx, now_u64.wrapping_sub(persisted.saved_unix_time));
        }
    }
    if legacy {
        printf(
            b"[GBRT] Loaded RTC data for '%s' via legacy title fallback\n\0" as *const u8
                as *const ::core::ffi::c_char,
            loaded_id,
        );
    } else {
        printf(
            b"[GBRT] Loaded RTC data for '%s' (serialization v%u)\n\0" as *const u8
                as *const ::core::ffi::c_char,
            loaded_id,
            persisted_version,
        );
    }
    return true;
}
