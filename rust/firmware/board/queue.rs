// Single producer and single consumer. The consumer copies into stable
// panel history before releasing slots. No display pointer into the queue
// survives a release, including when a grayscale update spans several scans.
const N: usize = 3;
const PERIOD: i64 = 33334;
#[repr(align(4))]
struct Packed([[u8; BYTES]; N]);
static mut IMAGES: Packed = Packed([[0; BYTES]; N]);
static mut TIMES: [(i64, i64); N] = [(0, 0); N];
static mut STALE: [[u32; 5]; N] = [[0; 5]; N];
// 0 means free, LOCK means exclusively held by the consumer or producer.
// A positive timestamp identifies the first eligible display slot.
const LOCK: u32 = u32::MAX;
static TAG: [AtomicU32; N] = [const { AtomicU32::new(0) }; N];
static mut LAST_SLOT: u32 = 0;
static mut MERGED: u32 = 0;

static PANEL_CALLS: AtomicU32 = AtomicU32::new(0);
static PANEL_US: AtomicU32 = AtomicU32::new(0);
static PANEL_MAX: AtomicU32 = AtomicU32::new(0);
static PANEL_LONG: AtomicU32 = AtomicU32::new(0);
static SLOTS: AtomicU32 = AtomicU32::new(0);
static SKIPPED: AtomicU32 = AtomicU32::new(0);
static SELECTED: AtomicU32 = AtomicU32::new(0);
static AGE_MS: AtomicU32 = AtomicU32::new(0);
static WAKE_PEAK: AtomicU32 = AtomicU32::new(0);
// Group publications by their first eligible slot. Only the newest
// publication in a group needs to be ready at that instant.
static mut TARGET: i64 = 0;
static mut LATE_IMAGE: bool = false;
static mut MISSED: u32 = 0;

unsafe fn record_image() {
    if DUE + VIDEO_US > TARGET {
        MISSED += u32::from(LATE_IMAGE);
        let rounds = (DUE - EPOCH + PERIOD - 1) / PERIOD;
        TARGET = EPOCH + VIDEO_US + rounds * PERIOD;
    }
    LATE_IMAGE = esp_timer_get_time() > TARGET;
}

static mut FULL: u32 = 0;
static mut DEPTH: u32 = 0;

#[no_mangle]
unsafe extern "C" fn board_present(src: *const u8) {
    #[cfg(floor_probe)]
    if stage() < 4 { return; }
    use super::super::ppu::ink_changed;
    let slot = ((DUE - EPOCH + PERIOD - 1) / PERIOD) as u32;
    let i = reserve(slot);
    for g in 0..5 {
        for j in 0..N {
            STALE[j][g] |= ink_changed[g];
        }
        ink_changed[g] = 0;
    }
    assert_eq!(src as usize & 3, 0);
    pack(src.cast(), addr_of_mut!(IMAGES.0[i]).cast(), &STALE[i]);
    STALE[i] = [0; 5];
    TIMES[i] = (DUE + VIDEO_US, POLL);
    TAG[i].store(slot, Release);
    record_image();
}

// Coalesce frames aimed at the same display deadline. If the physical
// panel falls behind, replace the oldest unclaimed slot. Never queue a
// stale screenshot in front of a more recent eligible image.
unsafe fn reserve(slot: u32) -> usize {
    loop {
        let mut oldest = LOCK;
        let mut index = 0;
        let mut depth = 0;
        for (i, t) in TAG.iter().enumerate() {
            let stamp = t.load(Acquire);
            depth += u32::from(stamp != 0);
            if stamp == slot || (oldest != slot && stamp < oldest) {
                oldest = stamp;
                index = i;
            }
        }
        if oldest == LOCK
            || TAG[index]
                .compare_exchange(oldest, LOCK, AcqRel, Acquire)
                .is_err()
        {
            continue;
        }
        DEPTH = DEPTH.max(depth + u32::from(oldest == 0));
        MERGED += u32::from(oldest == slot);
        if oldest != 0 && oldest != slot {
            FULL += 1;
        }
        return index;
    }
}

unsafe fn claim(target: u32) -> Option<usize> {
    let mut best = LAST_SLOT;
    let mut index = 0;
    for (i, t) in TAG.iter().enumerate() {
        let stamp = t.load(Acquire);
        if stamp > best && stamp <= target {
            best = stamp;
            index = i;
        }
    }
    if best == LAST_SLOT
        || TAG[index]
            .compare_exchange(best, LOCK, AcqRel, Acquire)
            .is_err()
    {
        return None;
    }
    LAST_SLOT = best;
    for t in &TAG {
        let old = t.load(Acquire);
        if old > 0 && old < best {
            let _ = t.compare_exchange(old, 0, AcqRel, Acquire);
        }
    }
    Some(index)
}

unsafe fn next_image(target: i64, previous: *mut u8) -> bool {
    let slot = ((target - EPOCH - VIDEO_US) / PERIOD) as u32;
    let Some(index) = claim(slot) else {
        return false;
    };
    let age = esp_timer_get_time() - TIMES[index].1;
    SELECTED.fetch_add(1, Relaxed);
    AGE_MS.fetch_add((age / 1000) as u32, Relaxed);
    let image = addr_of_mut!(IMAGES.0[index]).cast::<u8>();
    let changed = UPDATES.load(Relaxed) == 0
        || core::slice::from_raw_parts(previous, BYTES)
            != core::slice::from_raw_parts(image, BYTES);
    if changed {
        core::ptr::copy_nonoverlapping(image, previous, BYTES);
        UPDATES.fetch_add(1, Relaxed);
    }
    TAG[index].store(0, Release);
    changed
}

unsafe fn timed_panel(dev: Handle, panel: *mut u8, previous: *mut u8) {
    while CLOCK_READY.load(Acquire) == 0 {
        vTaskDelay(1);
    }
    let mut next = EPOCH + VIDEO_US + PERIOD;
    let mut service = EPOCH;
    loop {
        if esp_timer_get_time() - service >= 500000 {
            vTaskDelay(1);
            service = esp_timer_get_time();
        }
        fast_display_wait_slot(dev, next);
        let now = esp_timer_get_time();
        let mut changed = false;
        if now >= next {
            let skipped = (now - next) / PERIOD;
            WAKE_PEAK.fetch_max((now - next) as u32, Relaxed);
            SKIPPED.fetch_add(skipped as u32, Relaxed);
            SLOTS.fetch_add(1, Relaxed);
            next += skipped * PERIOD;
            changed = next_image(next, previous);
            if changed {
                fast_display_set_gray_game(previous);
            }
            next += PERIOD;
        }
        if changed || fast_display_pending(dev) != 0 {
            let start = esp_timer_get_time();
            assert_eq!(fast_display_update(dev, panel), 0);
            let elapsed = (esp_timer_get_time() - start) as u32;
            PANEL_US.fetch_add(elapsed, Relaxed);
            PANEL_MAX.fetch_max(elapsed, Relaxed);
            PANEL_LONG.fetch_add(u32::from(elapsed > PERIOD as u32), Relaxed);
            PANEL_CALLS.fetch_add(1, Relaxed);
        }
    }
}
