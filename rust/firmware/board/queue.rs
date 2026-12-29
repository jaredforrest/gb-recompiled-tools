// Single producer and single consumer. The consumer copies into stable
// panel history before releasing slots. No display pointer into the queue
// survives a release, including when a grayscale update spans several scans.
const N: usize = 5;
const CYCLE: u32 = 2 * N as u32;
const PERIOD: i64 = 33334;
#[repr(align(4))]
struct Packed([[u8; BYTES]; N]);
static mut IMAGES: Packed = Packed([[0; BYTES]; N]);
static mut TIMES: [(i64, i64); N] = [(0, 0); N];
static mut STALE: [[u32; 5]; N] = [[0; 5]; N];
static WRITE: AtomicU32 = AtomicU32::new(0);
static READ: AtomicU32 = AtomicU32::new(0);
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
    use super::super::ppu::ink_changed;
    let write = WRITE.load(Relaxed);
    let depth = (write + CYCLE - READ.load(Acquire)) % CYCLE;
    if depth >= N as u32 {
        // Keep the dirty mask for the next frame. Never block guest time
        // or overwrite an image currently being read by the panel.
        FULL += 1;
        return;
    }
    let i = write as usize % N;
    DEPTH = DEPTH.max(depth + 1);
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
    WRITE.store((write + 1) % CYCLE, Release);
    record_image();
}

unsafe fn next_image(target: i64, previous: *mut u8) -> bool {
    let start = READ.load(Relaxed);
    let end = WRITE.load(Acquire);
    let mut cursor = start;
    while cursor != end && TIMES[cursor as usize % N].0 <= target {
        cursor = (cursor + 1) % CYCLE;
    }
    if cursor == start {
        return false;
    }
    let index = (cursor as usize + N - 1) % N;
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
    READ.store(cursor, Release);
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
            assert_eq!(fast_display_update(dev, panel), 0);
        }
    }
}
