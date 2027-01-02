unsafe fn execute(ctx: *mut GBContext) {
    prepare_pins();
    start_display_audio();
    start_packing();
    replay_route(ctx);
}
unsafe fn prepare_pins() {
    assert_eq!(gpio_set_level(17, 1), 0);
    assert_eq!(gpio_set_direction(17, 2), 0);
    assert_eq!(gpio_pullup_en(17), 0);
    assert_eq!(gpio_hold_dis(17), 0);
    gpio_deep_sleep_hold_dis();
    gpio_hold_dis(6);
    rtc_gpio_deinit(0);
    for pin in [0, 18] {
        assert_eq!(gpio_set_direction(pin, 1), 0);
        assert_eq!(gpio_pullup_en(pin), 0);
    }
}
unsafe fn start_display_audio() {
    let config = Audio {
        pins: [14, 15, 38, 45, 0, 47, 48, 42],
        active_low: true,
        amp: 46,
        core: 1,
        priority: 21,
        stack: 6144,
        blocks: 4,
        descriptors: 6,
        frames: 256,
        volume: -20.0,
    };
    assert_eq!(game_audio_configure(&config), 0);
    assert_eq!(game_audio_init(31250), 0);
    game_audio_set_enabled(true);
    assert_eq!(
        xTaskCreatePinnedToCore(
            display,
            b"panel\0".as_ptr(),
            6144,
            null_mut(),
            20,
            null_mut(),
            1
        ),
        1
    );
    while READY.load(Acquire) == 0 {
        vTaskDelay(1);
    }
    #[cfg(floor_probe)]
    if stage() < 4 { check_clock(); return; }
    game_audio_set_playing(true);
    for _ in 0..300 {
        if game_audio_output_ready() {
            break;
        }
        vTaskDelay(10);
    }
    check_clock();
}
unsafe fn start_packing() {
    prepare_packets();
    PRODUCER = xTaskGetCurrentTaskHandle();
    assert_eq!(
        xTaskCreatePinnedToCore(
            pack_task,
            b"pack\0".as_ptr(),
            if cfg!(audio_worker) {
                6144
            } else if cfg!(raster_worker) {
                4096
            } else {
                2560
            },
            null_mut(),
            20,
            addr_of_mut!(WORKER),
            1
        ),
        1
    );
    READY.store(2, Release);
    while READY.load(Acquire) != 3 {
        vTaskDelay(1);
    }
}
// The generator embeds ROUTE as a constant. Reject overflow when compiling the route.
const SLICE_COUNT: usize = crate::replay::slice_count(ROUTE);
const TRACE_BYTES: usize = SLICE_COUNT * core::mem::size_of::<Slice>();
unsafe fn replay_route(ctx: *mut GBContext) {
    let count = SLICE_COUNT;
    let trace = heap_caps_malloc(TRACE_BYTES, (1 << 10) | (1 << 2));
    assert!(!trace.is_null());
    let mut len = 0;
    #[cfg(pc_sample)]
    sample::start(count);
    #[cfg(barrier_probe)]
    barriers::start(count);
    // PSRAM contains exactly count uninitialized Slice slots, owned until dump_trace.
    let slots = core::slice::from_raw_parts_mut(trace.cast(), count);
    super::super::board::ink_replay(ctx, 0, ROUTE, slots, &mut len);
    assert_eq!(len as usize, count);
    report_workers();
    #[cfg(playout)]
    {
        service_audio();
        vTaskDelay(120);
        playout_report();
    }
    game_audio_set_playing(false);
    #[cfg(barrier_probe)]
    barriers::report();
    dump_trace(trace, count);
    free(trace);
    #[cfg(pc_sample)]
    sample::export();
}
unsafe fn dump_trace(trace: Handle, count: usize) {
    // Drain only after both scripted and live playback. Keep the packed
    // little-endian Slice format used by earlier InkBoy captures.
    let data =
        core::slice::from_raw_parts(trace.cast::<u8>(), count * core::mem::size_of::<Slice>());
    let mut crc = !0u32;
    for (i, bytes) in data.chunks(256).enumerate() {
        let mut hex = [0u8; 513];
        for (&byte, pair) in bytes.iter().zip(hex.chunks_exact_mut(2)) {
            const DIGITS: &[u8] = b"0123456789abcdef";
            pair[0] = DIGITS[(byte >> 4) as usize];
            pair[1] = DIGITS[(byte & 15) as usize];
            crc ^= u32::from(byte);
            for _ in 0..8 {
                crc = (crc >> 1) ^ (0xedb88320 & 0u32.wrapping_sub(crc & 1));
            }
        }
        printf(
            b"TRACE %u %s\n\0".as_ptr().cast(),
            (i * 16) as u32,
            hex.as_ptr(),
        );
        // Bound USB bursts after measurement so a slow host can drain the trace.
        vTaskDelay(10);
    }
    printf(
        b"trace_crc=%08x count=%u\n\0".as_ptr().cast(),
        !crc,
        count as u32,
    );
}

unsafe fn report_workers() {
    #[cfg(video_events)]
    {
        let (r,l,d,w,e,b) = super::video_events::totals();
        printf(b"video_events=%u local=%u dots=%llu writes=%u epochs=%u wait=%u\n\0".as_ptr().cast(),r,l,d,w,e,b);
    }
    #[cfg(all(deadline_jobs, row_stream, raster_worker))]
    {
        let (urgent, relaxed) = super::super::ppu::raster::batches();
        printf(b"urgent_batches=%u relaxed_batches=%u\n\0".as_ptr().cast(), urgent, relaxed);
    }
    #[cfg(raster_worker)]
    {
        let (remote, local) = super::super::ppu::raster::totals();
        printf(
            b"raster_remote=%u raster_local=%u\n\0".as_ptr().cast(),
            remote,
            local,
        );
    }
    #[cfg(ppu_worker)]
    {
        let (remote, reclaimed, dots, wait) = super::super::ppu_job::totals();
        #[cfg(ppu_window)]
        printf(b"ppu_prefix_dots=%llu\n\0".as_ptr().cast(), super::super::ppu_job::PREFIX_DOTS);
        printf(b"ppu_remote=%u reclaimed=%u dots=%llu wait_ticks=%llu\n\0".as_ptr().cast(),
            remote, reclaimed, dots, wait);
    }
    #[cfg(audio_worker)]
    {
        let (remote, local, dots) = super::super::audio_job::totals();
        #[cfg(av_commands)]
        printf(b"apu_commands=%u\n\0".as_ptr().cast(), super::super::audio_job::command_count());
        printf(
            b"apu_remote=%u apu_local=%u remote_dots=%llu\n\0"
                .as_ptr()
                .cast(),
            remote,
            local,
            dots,
        );
    }
}
