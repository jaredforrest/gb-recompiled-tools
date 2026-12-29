unsafe extern "C" fn gb_rtc_reset(ctx: *mut GBContext) {
    if ctx.is_null() {
        return;
    }
    memset(
        &raw mut (*ctx).rtc as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<RtcState>() as size_t,
    );
    (*ctx).rtc.active = true;
}
unsafe extern "C" fn gb_rtc_refresh_latch(ctx: *mut GBContext) {
    if ctx.is_null() {
        return;
    }
    (*ctx).rtc.latched_s = (*ctx).rtc.s;
    (*ctx).rtc.latched_m = (*ctx).rtc.m;
    (*ctx).rtc.latched_h = (*ctx).rtc.h;
    (*ctx).rtc.latched_dl = (*ctx).rtc.dl;
    (*ctx).rtc.latched_dh = (*ctx).rtc.dh;
}
unsafe extern "C" fn gb_context_current_unix_time(ctx: *const GBContext) -> u64 {
    if !ctx.is_null() && (*ctx).config.rtc_unix_time_override_enabled as i32 != 0 {
        return (*ctx).config.rtc_unix_time_override;
    }
    let now: time_t = time(::core::ptr::null_mut::<time_t>());
    return if now == -(1) as time_t || now < 0 as time_t {
        0
    } else {
        now as u64
    };
}
unsafe extern "C" fn gb_rtc_advance_seconds(ctx: *mut GBContext, elapsed_seconds: u64) {
    if ctx.is_null() || elapsed_seconds == 0 {
        return;
    }
    let mut total: u64 = ((*ctx).rtc.s as u64).wrapping_add(elapsed_seconds);
    (*ctx).rtc.s = total.wrapping_rem(60) as u8;
    total = ((*ctx).rtc.m as u64).wrapping_add(total.wrapping_div(60));
    (*ctx).rtc.m = total.wrapping_rem(60) as u8;
    total = ((*ctx).rtc.h as u64).wrapping_add(total.wrapping_div(60));
    (*ctx).rtc.h = total.wrapping_rem(24) as u8;
    let mut days: u64 = (((*ctx).rtc.dl as u32 | ((*ctx).rtc.dh as u32 & 0x1) << 8) as u64)
        .wrapping_add(total.wrapping_div(24));
    let mut dh: u8 = ((*ctx).rtc.dh as u32 & 0x40) as u8;
    if (*ctx).rtc.dh as u32 & 0x80 != 0 || days > 0x1ff {
        dh = (dh as u32 | 0x80) as u8;
    }
    days &= 0x1ff;
    (*ctx).rtc.dl = (days & 0xff) as u8;
    (*ctx).rtc.dh = (dh as u64 | days >> 8 & 0x1) as u8;
    (*ctx).rtc.active = (*ctx).rtc.dh as u32 & 0x40 == 0;
    gb_rtc_refresh_latch(ctx);
}
unsafe extern "C" fn gb_context_try_load_battery_ram(ctx: *mut GBContext) -> bool {
    if ctx.is_null()
        || (*ctx).rom.is_null()
        || (*ctx).rom_size <= 0x149
        || (*ctx).eram.is_null()
        || (*ctx).eram_size == 0
    {
        return false;
    }
    if (*ctx).callbacks.load_battery_ram.is_none() {
        return false;
    }
    if !gb_cart_type_has_battery(*(*ctx).rom.add(0x147)) {
        return false;
    }
    let mut save_id: [::core::ffi::c_char; 64] = [0; 64];
    gb_context_get_save_id(ctx, &raw mut save_id as *mut ::core::ffi::c_char);
    if (*ctx)
        .callbacks
        .load_battery_ram
        .expect("non-null function pointer")(
        ctx,
        &raw mut save_id as *mut ::core::ffi::c_char,
        (*ctx).eram as *mut ::core::ffi::c_void,
        (*ctx).eram_size,
    ) {
        printf(
            b"[GBRT] Loaded battery RAM for '%s'\n\0" as *const u8 as *const ::core::ffi::c_char,
            &raw mut save_id as *mut ::core::ffi::c_char,
        );
        return true;
    }
    if (*ctx).save_id[0] as i32 != 0
        && gb_save_id_differs_from_legacy_title(ctx, &raw mut save_id as *mut ::core::ffi::c_char)
            as i32
            != 0
    {
        let mut legacy_title: [::core::ffi::c_char; 17] = [0; 17];
        gb_context_get_rom_title(ctx, &raw mut legacy_title as *mut ::core::ffi::c_char);
        if (*ctx)
            .callbacks
            .load_battery_ram
            .expect("non-null function pointer")(
            ctx,
            &raw mut legacy_title as *mut ::core::ffi::c_char,
            (*ctx).eram as *mut ::core::ffi::c_void,
            (*ctx).eram_size,
        ) {
            printf(
                b"[GBRT] Loaded battery RAM for '%s' via legacy title fallback\n\0" as *const u8
                    as *const ::core::ffi::c_char,
                &raw mut legacy_title as *mut ::core::ffi::c_char,
            );
            return true;
        }
    }
    return false;
}
