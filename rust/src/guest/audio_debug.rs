static mut g_audio_debug_enabled: bool = false;
static mut g_audio_debug_trace_enabled: bool = false;
static mut g_debug_audio_file: *mut ::core::ffi::c_void =
    ::core::ptr::null::<::core::ffi::c_void>() as *mut ::core::ffi::c_void;
static mut g_debug_audio_trace_file: *mut ::core::ffi::c_void =
    ::core::ptr::null::<::core::ffi::c_void>() as *mut ::core::ffi::c_void;
static mut g_debug_sample_count: i32 = 0;
static mut g_debug_capture_limit_samples: i32 = 44100 * 10;
static mut g_debug_audio_buffer: [i16; 4096] = [0; 4096];
static mut g_debug_audio_buffer_count: i32 = 0;
static mut g_debug_trace_total_samples: u64 = 0;
static mut g_debug_trace_window_samples: u32 = 0;
static mut g_debug_trace_window_nonzero: u32 = 0;
static mut g_debug_trace_window_channel_nonzero: [u32; 4] = [0, 0, 0, 0];
static mut g_debug_trace_window_peak: i32 = 0;
static mut g_debug_trace_first_nonzero_logged: bool = false;
unsafe extern "C" fn audio_debug_capture_flush() {
    if g_debug_audio_file.is_null() || g_debug_audio_buffer_count == 0 {
        return;
    }
    fwrite(
        &raw mut g_debug_audio_buffer as *mut i16 as *const ::core::ffi::c_void,
        ::core::mem::size_of::<i16>() as usize,
        (g_debug_audio_buffer_count as usize).wrapping_mul(2),
        g_debug_audio_file,
    );
    g_debug_audio_buffer_count = 0;
}
unsafe extern "C" fn audio_debug_capture_reset() {
    audio_debug_capture_flush();
    if !g_debug_audio_file.is_null() {
        fclose(g_debug_audio_file);
        g_debug_audio_file =
            ::core::ptr::null_mut::<::core::ffi::c_void>() as *mut ::core::ffi::c_void;
    }
    g_debug_sample_count = 0;
    g_debug_audio_buffer_count = 0;
    g_debug_trace_total_samples = 0;
    g_debug_trace_window_samples = 0;
    g_debug_trace_window_nonzero = 0;
    memset(
        &raw mut g_debug_trace_window_channel_nonzero as *mut u32 as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<[u32; 4]>() as usize,
    );
    g_debug_trace_window_peak = 0;
    g_debug_trace_first_nonzero_logged = false;
    if !g_debug_audio_trace_file.is_null() {
        fclose(g_debug_audio_trace_file);
        g_debug_audio_trace_file =
            ::core::ptr::null_mut::<::core::ffi::c_void>() as *mut ::core::ffi::c_void;
    }
}
#[no_mangle]
pub unsafe extern "C" fn gb_audio_set_debug(enabled: bool) {
    if enabled as i32 != g_audio_debug_enabled as i32 {
        audio_debug_capture_reset();
    }
    g_audio_debug_enabled = enabled;
    if enabled {
        printf(
            b"[AUDIO] Debug audio capture enabled\n\0" as *const u8 as *const ::core::ffi::c_char,
        );
    }
}
#[no_mangle]
pub unsafe extern "C" fn gb_audio_set_debug_capture_seconds(seconds: u32) {
    if seconds == 0 {
        g_debug_capture_limit_samples = 44100 * 10;
    } else {
        let mut sample_limit: u64 = (seconds as u64).wrapping_mul(44100);
        if sample_limit > 0x7fffffff {
            sample_limit = 0x7fffffff as ::core::ffi::c_ulonglong as u64;
        }
        g_debug_capture_limit_samples = sample_limit as i32;
    };
}
#[no_mangle]
pub unsafe extern "C" fn gb_audio_set_debug_trace(enabled: bool) {
    if enabled as i32 != g_audio_debug_trace_enabled as i32 {
        audio_debug_capture_reset();
    }
    g_audio_debug_trace_enabled = enabled;
    if enabled {
        printf(b"[AUDIO] Debug audio trace enabled\n\0" as *const u8 as *const ::core::ffi::c_char);
    }
}
unsafe extern "C" fn audio_debug_dump_state(
    ctx: *mut GBContext,
    apu: *mut GBAudio,
    reason: *const ::core::ffi::c_char,
) {
    if !g_audio_debug_trace_enabled {
        return;
    }
}
