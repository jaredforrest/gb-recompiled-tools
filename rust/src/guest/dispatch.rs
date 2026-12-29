// Native dispatch misses and interpreter handoff. Flush deferred work before observing guest counters.

extern "C" {
    fn gb_dispatch(ctx: *mut GBContext, addr: u16);
    fn gb_dispatch_call(ctx: *mut GBContext, addr: u16);
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_note_dispatch_fallback(ctx: *mut GBContext, bank: u16, addr: u16) {
    if ctx.is_null() {
        return;
    }
    if !gbrt_dispatch_fallback_tracking_enabled {
        return;
    }
    if (*ctx).frame_dispatch_fallbacks == 0 {
        (*ctx).frame_first_fallback_bank = bank;
        (*ctx).frame_first_fallback_addr = addr;
    }
    (*ctx).used_dispatch_fallback = 1;
    (*ctx).dispatch_fallback_bank = bank;
    (*ctx).dispatch_fallback_addr = addr;
    (*ctx).frame_last_fallback_bank = bank;
    (*ctx).frame_last_fallback_addr = addr;
    (*ctx).frame_dispatch_fallbacks = (*ctx).frame_dispatch_fallbacks.wrapping_add(1);
    (*ctx).total_dispatch_fallbacks = (*ctx).total_dispatch_fallbacks.wrapping_add(1);
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_dispatch_fallback_reason_name(
    reason: GBDispatchFallbackReason,
) -> *const ::core::ffi::c_char {
    match reason as u32 {
        1 => return b"address_not_compiled\0" as *const u8 as *const ::core::ffi::c_char,
        2 => return b"bank_not_compiled\0" as *const u8 as *const ::core::ffi::c_char,
        3 => return b"page_not_compiled\0" as *const u8 as *const ::core::ffi::c_char,
        4 => return b"writable_hram\0" as *const u8 as *const ::core::ffi::c_char,
        _ => return b"unknown\0" as *const u8 as *const ::core::ffi::c_char,
    };
}
unsafe extern "C" fn gbrt_find_or_allocate_dispatch_fallback_site(
    ctx: *mut GBContext,
    bank: u16,
    addr: u16,
    reason: GBDispatchFallbackReason,
    compiled_bank_variants: u16,
) -> *mut GBDispatchFallbackSite {
    let mut i: u16 = 0;
    while (i as i32) < (*ctx).dispatch_fallback_site_count as i32 {
        let site: *mut GBDispatchFallbackSite =
            (&raw mut (*ctx).dispatch_fallback_sites as *mut GBDispatchFallbackSite)
                .offset(i as isize) as *mut GBDispatchFallbackSite;
        if (*site).bank == bank && (*site).addr == addr && (*site).reason == reason {
            return site;
        }
        i = i.wrapping_add(1);
    }
    if (*ctx).dispatch_fallback_site_count as i32 >= 256 {
        (*ctx).dispatch_fallback_sites_dropped =
            (*ctx).dispatch_fallback_sites_dropped.wrapping_add(1);
        return ::core::ptr::null_mut::<GBDispatchFallbackSite>();
    }
    let site_index = (*ctx).dispatch_fallback_site_count;
    (*ctx).dispatch_fallback_site_count = (*ctx).dispatch_fallback_site_count.wrapping_add(1);
    let new_site: *mut GBDispatchFallbackSite =
        (&raw mut (*ctx).dispatch_fallback_sites as *mut GBDispatchFallbackSite)
            .offset(site_index as isize) as *mut GBDispatchFallbackSite;
    memset(
        new_site as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<GBDispatchFallbackSite>() as size_t,
    );
    (*new_site).valid = 1;
    (*new_site).reason = reason;
    (*new_site).bank = bank;
    (*new_site).addr = addr;
    (*new_site).compiled_bank_variants = compiled_bank_variants;
    (*new_site).first_frame = (*ctx).completed_frames.wrapping_add(1);
    (*new_site).last_frame = (*new_site).first_frame;
    return new_site;
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_execute_dispatch_fallback(
    ctx: *mut GBContext,
    bank: u16,
    addr: u16,
    reason: GBDispatchFallbackReason,
    compiled_bank_variants: u16,
) {
    extern "C" {
        #[link_name = "extra_rom"]
        fn extra_rom(_: *mut GBContext, _: u32, _: u32) -> i32;
    }
    if !ctx.is_null()
        && s3_cpu.owner == ctx
        && (*ctx).safe_ticks != 0
        && (*ctx).pc == addr
        && (addr as i32) < 0x8000
        && (*ctx).dma.active == 0
        && (*ctx).dma.pending == 0
        && gb_resolve_rom_bank(ctx, addr) == bank
        && extra_rom(ctx, bank as u32, addr as u32) != 0
    {
        return;
    }
    if ctx.is_null() {
        return;
    }
    // Commit deferred work before measuring the interpreter session.
    s3_leave(ctx);
    let instructions_before: u64 = (*ctx).total_interpreter_instructions;
    let cycles_before: u32 = (*ctx).cycles;
    gbrt_note_dispatch_fallback(ctx, bank, addr);
    let site = if gbrt_dispatch_fallback_tracking_enabled {
        gbrt_find_or_allocate_dispatch_fallback_site(
            ctx,
            bank,
            addr,
            reason,
            compiled_bank_variants,
        )
    } else {
        core::ptr::null_mut()
    };
    gb_interpret(ctx, addr);
    if !site.is_null() {
        (*site).entries = (*site).entries.wrapping_add(1);
        (*site).instructions = (*site).instructions.wrapping_add(
            (*ctx)
                .total_interpreter_instructions
                .wrapping_sub(instructions_before),
        );
        (*site).cycles = (*site)
            .cycles
            .wrapping_add((*ctx).cycles.wrapping_sub(cycles_before) as u64);
        (*site).last_frame = (*ctx).completed_frames.wrapping_add(1);
    }
}
