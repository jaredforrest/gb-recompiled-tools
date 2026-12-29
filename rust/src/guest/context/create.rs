// Context ownership, reset and cartridge mapping. The board leases one PPU and WRAM pool.

#[no_mangle]
pub unsafe extern "C" fn gb_context_create(config: *const GBConfig) -> *mut GBContext {
    gbrt_load_ppu_trace_config();
    let ctx: *mut GBContext =
        calloc(1, ::core::mem::size_of::<GBContext>() as size_t) as *mut GBContext;
    if ctx.is_null() {
        return ::core::ptr::null_mut::<GBContext>();
    }
    (*ctx).config = if !config.is_null() {
        *config
    } else {
        gb_default_config()
    };
    if !gb_is_cgb_hardware(ctx) {
        (*ctx).config.cgb_compatibility_mode = false;
    }
    if !leased_ppu {
        memset(
            &raw mut local_wram as *mut u8 as *mut ::core::ffi::c_void,
            0,
            ::core::mem::size_of::<[u8; 32768]>() as size_t,
        );
        (*ctx).wram = &raw mut local_wram as *mut u8;
    } else {
        (*ctx).wram = calloc(1, (0x1000 * 8) as size_t) as *mut u8;
    }
    (*ctx).vram = calloc(1, (0x2000 * 2) as size_t) as *mut u8;
    (*ctx).oam = calloc(1, 0xa0) as *mut u8;
    (*ctx).hram = calloc(1, 0x7f) as *mut u8;
    (*ctx).io = calloc(1, (0x80 + 1) as size_t) as *mut u8;
    if (*ctx).wram.is_null()
        || (*ctx).vram.is_null()
        || (*ctx).oam.is_null()
        || (*ctx).hram.is_null()
        || (*ctx).io.is_null()
    {
        gb_context_destroy(ctx);
        return ::core::ptr::null_mut::<GBContext>();
    }
    create_devices(ctx);
    gb_rtc_reset(ctx);
    gb_context_reset(ctx, true);
    open_context_traces(ctx);
    return ctx;
}

#[inline]
unsafe fn create_devices(ctx: *mut GBContext) {
    let mut ppu: *mut GBPPU = ::core::ptr::null_mut::<GBPPU>();
    if !leased_ppu {
        leased_ppu = true;
        ppu = &raw mut local_ppu;
        memset(
            ppu as *mut ::core::ffi::c_void,
            0,
            ::core::mem::size_of::<GBPPU>() as size_t,
        );
    } else {
        ppu = calloc(1, ::core::mem::size_of::<GBPPU>() as size_t) as *mut GBPPU;
    }
    if !ppu.is_null() {
        ppu_init(ppu);
        (*ctx).ppu = ppu as *mut ::core::ffi::c_void;
    }
    if (*ctx).config.enable_audio {
        (*ctx).apu = gb_audio_create();
        audio_stats_init();
    }
}

#[inline]
unsafe fn open_context_traces(ctx: *mut GBContext) {
    if !gbrt_trace_filename.is_null() {
        (*ctx).trace_file = fopen(
            gbrt_trace_filename,
            b"w\0" as *const u8 as *const ::core::ffi::c_char,
        ) as *mut ::core::ffi::c_void;
        if !(*ctx).trace_file.is_null() {
            (*ctx).trace_entries_enabled = true;
            fprintf(
                stderr,
                b"[GBRT] Tracing entry points to %s\n\0" as *const u8 as *const ::core::ffi::c_char,
                gbrt_trace_filename,
            );
        }
    }
    if !gbrt_ppu_trace_filename.is_null() {
        (*ctx).ppu_trace_file = fopen(
            gbrt_ppu_trace_filename,
            b"w\0" as *const u8 as *const ::core::ffi::c_char,
        ) as *mut ::core::ffi::c_void;
        if !(*ctx).ppu_trace_file.is_null() {
            fprintf(
                stderr,
                b"[GBRT] Tracing PPU state to %s (frames %llu-%llu)\n\0" as *const u8
                    as *const ::core::ffi::c_char,
                gbrt_ppu_trace_filename,
                gbrt_ppu_trace_start_frame as ::core::ffi::c_ulonglong,
                gbrt_ppu_trace_end_frame as ::core::ffi::c_ulonglong,
            );
        }
    }
}
