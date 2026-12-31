use super::state::AudioStats;
extern "C" {
    fn printf(_: *const ::core::ffi::c_char, ...) -> ::core::ffi::c_int;
    fn snprintf(
        _: *mut ::core::ffi::c_char,
        _: size_t,
        _: *const ::core::ffi::c_char,
        ...
    ) -> ::core::ffi::c_int;
    fn memset(
        _: *mut ::core::ffi::c_void,
        _: ::core::ffi::c_int,
        _: size_t,
    ) -> *mut ::core::ffi::c_void;
}
pub type size_t = usize;
pub type uint64_t = u64;
pub type uint32_t = u32;
#[no_mangle]
pub static mut g_audio_stats: AudioStats = AudioStats {
    samples_generated: 0 as uint32_t,
    samples_queued: 0,
    samples_dropped: 0,
    buffer_fill_samples: 0,
    buffer_capacity_samples: 0,
    buffer_high_water_samples: 0,
    buffer_latency_ms: 0.,
    device_sample_rate: 0,
    last_reset_time_ms: 0,
    sample_rate_actual: 0.,
    last_samples_generated: 0,
    last_samples_queued: 0,
    last_samples_dropped: 0,
    last_buffer_underruns: 0,
    total_samples_generated: 0,
    total_samples_queued: 0,
    total_samples_dropped: 0,
    total_buffer_underruns: 0,
    enabled: false,
    log_to_console: false,
};
static mut g_stats_buffer: [::core::ffi::c_char; 512] = [0; 512];
#[no_mangle]
pub unsafe extern "C" fn audio_stats_init() {
    memset(
        &raw mut g_audio_stats as *mut ::core::ffi::c_void,
        0 as ::core::ffi::c_int,
        ::core::mem::size_of::<AudioStats>() as size_t,
    );
    g_audio_stats.enabled = 1 as ::core::ffi::c_int != 0;
    g_audio_stats.log_to_console = 0 as ::core::ffi::c_int != 0;
}
#[no_mangle]
pub unsafe extern "C" fn audio_stats_set_log_to_console(mut enabled: bool) {
    g_audio_stats.log_to_console = enabled;
}
#[no_mangle]
pub unsafe extern "C" fn audio_stats_tick(mut current_time_ms: uint64_t) {
    if !g_audio_stats.enabled {
        return;
    }
    if g_audio_stats.last_reset_time_ms == 0 as uint64_t {
        g_audio_stats.last_reset_time_ms = current_time_ms;
        return;
    }
    let mut elapsed: uint64_t = current_time_ms
        .wrapping_sub(g_audio_stats.last_reset_time_ms);
    if elapsed >= 1000 as uint64_t {
        if elapsed > 0 as uint64_t {
            g_audio_stats.sample_rate_actual = g_audio_stats.samples_generated
                as ::core::ffi::c_float * 1000.0f32 / elapsed as ::core::ffi::c_float;
        }
        g_audio_stats.last_samples_generated = g_audio_stats.samples_generated;
        g_audio_stats.last_samples_queued = g_audio_stats.samples_queued;
        g_audio_stats.last_samples_dropped = g_audio_stats.samples_dropped;
        if g_audio_stats.log_to_console {
            audio_stats_print();
        }
        g_audio_stats.samples_generated = 0 as uint32_t;
        g_audio_stats.samples_queued = 0 as uint32_t;
        g_audio_stats.samples_dropped = 0 as uint32_t;
        g_audio_stats.last_buffer_underruns = 0 as uint32_t;
        g_audio_stats.last_reset_time_ms = current_time_ms;
    }
}
#[no_mangle]
pub unsafe extern "C" fn audio_stats_update_buffer(
    mut fill_samples: uint32_t,
    mut capacity_samples: uint32_t,
    mut sample_rate: uint32_t,
) {
    g_audio_stats.buffer_fill_samples = fill_samples;
    g_audio_stats.buffer_capacity_samples = capacity_samples;
    g_audio_stats.device_sample_rate = sample_rate;
    if sample_rate > 0 as uint32_t {
        g_audio_stats.buffer_latency_ms = fill_samples as ::core::ffi::c_float
            * 1000.0f32 / sample_rate as ::core::ffi::c_float;
    }
    if fill_samples > g_audio_stats.buffer_high_water_samples {
        g_audio_stats.buffer_high_water_samples = fill_samples;
    }
}
#[no_mangle]
pub unsafe extern "C" fn audio_stats_print() {
    printf(
        b"[AUDIO] Rate: %.0f Hz (expected: 44100) | Generated: %u | Queued: %u | Dropped: \
            %u | Buffer: %u/%u samples (%.1f ms) | Underruns: %u\n\0"
            as *const u8 as *const ::core::ffi::c_char,
        g_audio_stats.sample_rate_actual as ::core::ffi::c_double,
        g_audio_stats.last_samples_generated,
        g_audio_stats.last_samples_queued,
        g_audio_stats.last_samples_dropped,
        g_audio_stats.buffer_fill_samples,
        g_audio_stats.buffer_capacity_samples,
        g_audio_stats.buffer_latency_ms as ::core::ffi::c_double,
        g_audio_stats.last_buffer_underruns,
    );
    if g_audio_stats.last_samples_dropped > 0 as uint32_t {
        let mut drop_percent: ::core::ffi::c_float = 100.0f32
            * g_audio_stats.last_samples_dropped as ::core::ffi::c_float
            / g_audio_stats.last_samples_generated.wrapping_add(1 as uint32_t)
                as ::core::ffi::c_float;
        printf(
            b"[AUDIO] WARNING: %.1f%% samples dropped!\n\0" as *const u8
                as *const ::core::ffi::c_char,
            drop_percent as ::core::ffi::c_double,
        );
    }
    if g_audio_stats.buffer_latency_ms < 10.0f32 {
        printf(
            b"[AUDIO] WARNING: Low buffer (%.1f ms) - risk of underrun!\n\0" as *const u8
                as *const ::core::ffi::c_char,
            g_audio_stats.buffer_latency_ms as ::core::ffi::c_double,
        );
    }
}
#[no_mangle]
pub unsafe extern "C" fn audio_stats_get_summary() -> *const ::core::ffi::c_char {
    let mut drop_percent: ::core::ffi::c_float = 0.0f32;
    if g_audio_stats.last_samples_generated > 0 as uint32_t {
        drop_percent = 100.0f32
            * g_audio_stats.last_samples_dropped as ::core::ffi::c_float
            / g_audio_stats.last_samples_generated as ::core::ffi::c_float;
    }
    let mut status: *const ::core::ffi::c_char = b"OK\0" as *const u8
        as *const ::core::ffi::c_char;
    if g_audio_stats.last_samples_dropped > 0 as uint32_t {
        status = b"DROPS!\0" as *const u8 as *const ::core::ffi::c_char;
    } else if g_audio_stats.last_buffer_underruns > 0 as uint32_t {
        status = b"XRUN\0" as *const u8 as *const ::core::ffi::c_char;
    } else if g_audio_stats.buffer_latency_ms < 15.0f32 {
        status = b"LOW BUF\0" as *const u8 as *const ::core::ffi::c_char;
    }
    snprintf(
        &raw mut g_stats_buffer as *mut ::core::ffi::c_char,
        ::core::mem::size_of::<[::core::ffi::c_char; 512]>() as size_t,
        b"Audio: %.0f Hz | Buf: %.0f ms | Fill: %u/%u | %s\nDropped: %llu | Underruns: \
            %llu | Drop Rate: %.2f%%\0"
            as *const u8 as *const ::core::ffi::c_char,
        g_audio_stats.sample_rate_actual as ::core::ffi::c_double,
        g_audio_stats.buffer_latency_ms as ::core::ffi::c_double,
        g_audio_stats.buffer_fill_samples,
        g_audio_stats.buffer_capacity_samples,
        status,
        g_audio_stats.total_samples_dropped as ::core::ffi::c_ulonglong,
        g_audio_stats.total_buffer_underruns as ::core::ffi::c_ulonglong,
        drop_percent as ::core::ffi::c_double,
    );
    return &raw mut g_stats_buffer as *mut ::core::ffi::c_char;
}
