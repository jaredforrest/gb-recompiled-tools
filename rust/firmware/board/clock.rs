// Only the emulation task writes the guest clock. Release publishes the
// immutable epoch to the panel task. All offsets are in microseconds.
static CLOCK_READY: AtomicU32 = AtomicU32::new(0);
static mut EPOCH: i64 = 0;
static mut CLOCK: Option<crate::replay::Pacer> = None;
static mut DUE: i64 = 0;
static mut POLL: i64 = 0;
static mut LATE_SLICES: u32 = 0;
static mut WORST: i64 = 0;
static mut LATE_AUDIO: u32 = 0;
static mut AUDIO_COUNT: i64 = 0;
static mut FIRST_WRITE: i64 = 0;
static mut PREFILL: [[i16; 512]; 4] = [[0; 512]; 4];
static mut HELD: usize = 0;
extern "C" {
    fn game_audio_submit(samples: *const i16, count: usize);
}
pub(crate) unsafe fn start_clock(epoch: i64) {
    EPOCH = epoch;
    CLOCK = Some(crate::replay::Pacer::new(epoch));
    CLOCK_READY.store(1, Release);
}
pub(crate) unsafe fn timestamp(delta: u32, poll: i64) {
    POLL = poll;
    let Some(clock) = (*(&raw mut CLOCK)).as_mut() else {
        panic!("timestamp requires start_clock");
    };
    DUE = clock.advance(delta);
}
pub(crate) unsafe fn note_finish(complete: i64) {
    let lag = complete - DUE;
    WORST = WORST.max(lag);
    LATE_SLICES += u32::from(lag > VIDEO_US);
}

unsafe fn send_block(src: *const i16) {
    let now = esp_timer_get_time();
    if AUDIO_COUNT == 0 {
        FIRST_WRITE = now - EPOCH;
    }
    LATE_AUDIO += u32::from(now > EPOCH + AUDIO_US + AUDIO_COUNT * 16384);
    AUDIO_COUNT += 1;
    game_audio_submit(src, 512);
}

// Give the driver up to one tick of startup margin. Only split the
// producer sleep when it would otherwise cross the first block deadline.
pub(crate) unsafe fn prefill_until(deadline: i64) {
    if HELD == 0 || deadline < EPOCH + AUDIO_US - 1000 {
        return;
    }
    let wait = EPOCH + AUDIO_US - 1000 - esp_timer_get_time();
    if wait > 1000 {
        vTaskDelay((wait / 1000) as u32);
    }
    while esp_timer_get_time() < EPOCH + AUDIO_US - 1000 {
        core::hint::spin_loop();
    }
    service_audio();
}

pub(crate) unsafe fn service_audio() {
    if HELD == 0 || esp_timer_get_time() < EPOCH + AUDIO_US - 1000 {
        return;
    }
    for i in 0..HELD {
        send_block(addr_of_mut!(PREFILL[i]).cast());
    }
    HELD = 0;
}

#[no_mangle]
unsafe extern "C" fn timed_audio_submit(src: *const i16, count: usize) {
    assert_eq!(count, 512);
    #[cfg(floor_probe)]
    if stage() < 4 { return; }
    if AUDIO_COUNT == 0 {
        service_audio();
        if esp_timer_get_time() < EPOCH + AUDIO_US - 1000 {
            assert!(HELD < 4);
            core::ptr::copy_nonoverlapping(src, addr_of_mut!(PREFILL[HELD]).cast(), 512);
            HELD += 1;
            return;
        }
        // The clock may cross the release time during the preceding check.
        service_audio();
    }
    send_block(src);
}
unsafe fn playout_report() {
    #[cfg(driver_stats)]
    {
        extern "C" {
            static submitted: AtomicU32;
            static played: AtomicU32;
            static dropped: AtomicU32;
        }
        printf(
            b"DRIVER submitted=%u written=%u dropped=%u\n\0"
                .as_ptr()
                .cast(),
            submitted.load(Relaxed),
            played.load(Relaxed),
            dropped.load(Relaxed),
        );
    }
    printf(
        b"TARGET late=%u merged=%u\n\0".as_ptr().cast(),
        MISSED + u32::from(LATE_IMAGE),
        MERGED,
    );
    printf(
        b"PLAYOUT video_us=%lld audio_us=%lld peak_us=%lld late_slices=%u full=%u depth=%u\n\0"
            .as_ptr()
            .cast(),
        VIDEO_US,
        AUDIO_US,
        WORST,
        LATE_SLICES,
        FULL,
        DEPTH,
    );
    printf(
        b"SOUND blocks=%lld first_us=%lld late_submit=%u\n\0"
            .as_ptr()
            .cast(),
        AUDIO_COUNT,
        FIRST_WRITE,
        LATE_AUDIO,
    );
    report_panel();
}

#[inline(always)]
unsafe fn report_panel() {
    printf(
        b"PANEL calls=%u total_us=%u max_us=%u over_period=%u\n\0"
            .as_ptr()
            .cast(),
        PANEL_CALLS.load(Relaxed),
        PANEL_US.load(Relaxed),
        PANEL_MAX.load(Relaxed),
        PANEL_LONG.load(Relaxed),
    );
    printf(
        b"SLOTS count=%u skipped=%u selected=%u peak_wake_us=%u age_ms=%u\n\0"
            .as_ptr()
            .cast(),
        SLOTS.load(Relaxed),
        SKIPPED.load(Relaxed),
        SELECTED.load(Relaxed),
        WAKE_PEAK.load(Relaxed),
        AGE_MS.load(Relaxed),
    );
}
