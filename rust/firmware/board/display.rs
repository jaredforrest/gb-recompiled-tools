const BYTES: usize = 5760;
#[repr(align(4))]
struct Panel([u8; 5000]);
static mut PANEL: Panel = Panel([0; 5000]);
#[cfg(not(playout))]
static mut IMAGE: [[u8; BYTES]; 3] = [[0; BYTES]; 3];
#[cfg(not(playout))]
static mut BACK: usize = 0;
// Producer owns back, consumer owns front, exchange transfers ownership.
#[cfg(not(playout))]
static MIDDLE: AtomicU32 = AtomicU32::new(2);
static READY: AtomicU32 = AtomicU32::new(0);
static UPDATES: AtomicU32 = AtomicU32::new(0);
unsafe extern "C" fn display(_: Handle) {
    assert_eq!(esp_clk_cpu_freq(), 40_000_000);
    configure_workers();
    let mut dev = null_mut();
    let panel = addr_of_mut!(PANEL.0).cast();
    assert_eq!(ssd1681_create(null(), &mut dev), 0);
    assert_eq!(ssd1681_enable_continuous_play(dev), 0);
    assert_eq!(ssd1681_power_on(dev), 0);
    assert_eq!(fast_display_full(dev, panel, 1), 0);
    check_clock();

    #[cfg(not(playout))]
    let mut front = 1;
    #[cfg(not(playout))]
    let mut next = 0;
    #[cfg(not(playout))]
    let mut service = esp_timer_get_time();
    READY.store(1, Release);
    while READY.load(Acquire) == 1 {
        vTaskDelay(1);
    }
    let previous = panel_history();
    READY.store(3, Release);
    #[cfg(playout)]
    timed_panel(dev,panel,previous);
    #[cfg(not(playout))]
    loop {
        if esp_timer_get_time() - service >= 500000 {
            vTaskDelay(1);
            service = esp_timer_get_time();
        }
        fast_display_wait_slot(dev, next);
        let now = esp_timer_get_time();
        let mut changed = false;
        if now >= next {
            next = if next == 0 {
                now + 33334
            } else {
                next + ((now - next) / 33334 + 1) * 33334
            };
            if MIDDLE.load(Acquire) & 4 != 0 {
                front = MIDDLE.swap(front as u32, AcqRel) as usize & 3;
                let image = addr_of_mut!(IMAGE[front]).cast::<u8>();
                changed = UPDATES.load(Relaxed) == 0
                    || core::slice::from_raw_parts(previous, BYTES)
                        != core::slice::from_raw_parts(image, BYTES);
                if changed {
                    core::ptr::copy_nonoverlapping(image, previous, BYTES);
                    UPDATES.fetch_add(1, Relaxed);
                }
                fast_display_set_gray_game(image);
            }
        }
        if changed || fast_display_pending(dev) != 0 {
            assert_eq!(fast_display_update(dev, panel), 0);
        }
    }
}
unsafe fn panel_history() -> *mut u8 {
    // All driver tasks now exist. Leave room for later internal allocations.
    const INTERNAL: u32 = (1 << 11) | (1 << 2);
    const EXTERNAL: u32 = (1 << 10) | (1 << 2);
    let mut previous = null_mut();
    if INTERNAL_HISTORY && heap_caps_get_free_size(INTERNAL) >= BYTES + 12 * 1024 {
        previous = heap_caps_malloc(BYTES, INTERNAL).cast::<u8>();
    }
    printf(
        b"panel_history_internal=%u\n\0".as_ptr().cast(),
        (!previous.is_null()) as u32,
    );
    if previous.is_null() {
        previous = heap_caps_malloc(BYTES, EXTERNAL).cast();
    }
    assert!(!previous.is_null());
    previous
}
#[no_mangle]
#[cfg(not(playout))]
unsafe extern "C" fn board_present(src: *const u8) {
    use super::super::ppu::{ink_changed, ink_stale};
    let back = BACK;
    let mut masks = [0; 5];
    for g in 0..5 {
        for j in 0..3 {
            ink_stale[j][g] |= ink_changed[g];
        }
        ink_changed[g] = 0;
        masks[g] = ink_stale[back][g];
        ink_stale[back][g] = 0;
    }
    assert_eq!(src as usize & 3, 0);
    pack(src.cast(), addr_of_mut!(IMAGE[back]).cast(), &masks);
    BACK = MIDDLE.swap(back as u32 | 4, AcqRel) as usize & 3;
}

#[cfg(playout)]
include!("clock.rs");
#[cfg(playout)]
include!("queue.rs");

#[inline(always)]
unsafe fn configure_workers() {
    // The driver overlaps completion with SPI only below panel priority
    // (19 for paced output). Share core 0 with the emulator at priority 1.
    let workers = if cfg!(all(playout, gray_overlap)) {
        [4096, 5, 1, 1, 0]
    } else if cfg!(playout) {
        [4096, 5, 1, 19, 0]
    } else {
        [4096, 5, 1, 19, 1]
    };
    assert!(gray_plan_parallel_configure(workers.as_ptr()));
}
