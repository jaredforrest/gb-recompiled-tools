#[inline(always)]
unsafe fn audio_trace(
    ctx: *mut GBContext,
    apu: *mut GBAudio,
    left: i16,
    right: i16,
    channels: [i32; 4],
) {
    let nonzero: bool = left as i32 != 0 || right as i32 != 0;
    let mut peak: i32 = abs(left as i32) as i32;
    if abs(right as i32) as i32 > peak {
        peak = abs(right as i32) as i32;
    }
    g_debug_trace_total_samples = g_debug_trace_total_samples.wrapping_add(1);
    g_debug_trace_window_samples = g_debug_trace_window_samples.wrapping_add(1);
    if nonzero {
        g_debug_trace_window_nonzero = g_debug_trace_window_nonzero.wrapping_add(1);
    }
    for (i, sample) in channels.into_iter().enumerate() {
        if sample != 0 {
            g_debug_trace_window_channel_nonzero[i] =
                g_debug_trace_window_channel_nonzero[i].wrapping_add(1);
        }
    }
    if peak > g_debug_trace_window_peak {
        g_debug_trace_window_peak = peak;
    }
    if nonzero as i32 != 0 && !g_debug_trace_first_nonzero_logged {
        g_debug_trace_first_nonzero_logged = true;
        audio_debug_dump_state(
            ctx,
            apu,
            b"first-nonzero\0" as *const u8 as *const ::core::ffi::c_char,
        );
    }
    if g_debug_trace_window_samples >= 44100 {
        let second_index: u64 = g_debug_trace_total_samples.wrapping_div(44100);
        audio_debug_dump_state(
            ctx,
            apu,
            b"second-summary\0" as *const u8 as *const ::core::ffi::c_char,
        );
        g_debug_trace_window_samples = 0;
        g_debug_trace_window_nonzero = 0;
        memset(
            &raw mut g_debug_trace_window_channel_nonzero as *mut u32 as *mut ::core::ffi::c_void,
            0,
            ::core::mem::size_of::<[u32; 4]>() as usize,
        );
        g_debug_trace_window_peak = 0;
    }
}

#[inline(always)]
unsafe fn audio_capture(left: i16, right: i16) {
    if g_audio_debug_enabled as i32 != 0 && g_debug_sample_count < g_debug_capture_limit_samples {
        if g_debug_audio_file.is_null() {
            g_debug_audio_file = fopen(
                b"debug_audio.raw\0" as *const u8 as *const ::core::ffi::c_char,
                b"wb\0" as *const u8 as *const ::core::ffi::c_char,
            );
        }
        if !g_debug_audio_file.is_null() {
            g_debug_audio_buffer[(g_debug_audio_buffer_count * 2) as usize] = left;
            g_debug_audio_buffer[(g_debug_audio_buffer_count * 2 + 1) as usize] = right;
            g_debug_audio_buffer_count += 1;
            g_debug_sample_count += 1;
            if g_debug_audio_buffer_count >= 2048 {
                audio_debug_capture_flush();
            }
            if g_debug_sample_count >= g_debug_capture_limit_samples {
                audio_debug_capture_flush();
                printf(
                    b"[AUDIO] Debug capture complete. Wrote %d samples to debug_audio.raw\n\0"
                        as *const u8 as *const ::core::ffi::c_char,
                    g_debug_sample_count,
                );
                fclose(g_debug_audio_file);
                g_debug_audio_file =
                    ::core::ptr::null_mut::<::core::ffi::c_void>() as *mut ::core::ffi::c_void;
                g_debug_audio_buffer_count = 0;
            }
        }
    }
}
