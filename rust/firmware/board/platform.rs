// Waveshare ESP32-S3 ePaper 1.54 V2, InkBoy component ABI.
use crate::{
    input::{board_event, Button},
    replay::{Slice, Stats},
    video::ink_rows,
};
use core::{
    ptr::{addr_of_mut, null, null_mut},
    sync::atomic::{AtomicU32, Ordering::*},
};
include!("pack.rs");
#[cfg(pc_sample)]
pub(crate) mod sample;
static mut RAW: u8 = 0;
#[no_mangle]
unsafe extern "C" fn report_key(k: u8) {
    RAW = k;
}
extern "C" {
    fn prepare_packets();
    fn inject(k: u32);
}
unsafe fn check_clock() {
    let start = esp_timer_get_time();
    let ticks = board_cycles();
    while esp_timer_get_time() - start < 20000 {}
    let khz = u64::from(board_cycles().wrapping_sub(ticks)) * 1000
        / ((esp_timer_get_time() - start) as u64);
    assert!((39600..=40400).contains(&khz) && esp_clk_cpu_freq() == 40000000);
    printf(b"core_khz=%u\n\0".as_ptr().cast(), khz as u32);
}
type Handle = *mut c_void;
#[repr(C)]
struct Audio {
    pins: [i32; 8],
    active_low: bool,
    amp: i32,
    core: i32,
    priority: u32,
    stack: u32,
    blocks: u32,
    descriptors: u32,
    frames: u32,
    volume: f32,
}
extern "C" {
    fn esp_partition_find_first(kind: u32, subtype: u32, name: *const u8) -> Handle;
    fn esp_partition_get_sha256(part: Handle, hash: *mut u8) -> i32;
    fn esp_partition_mmap(
        part: Handle,
        start: usize,
        len: usize,
        mode: u32,
        ptr: *mut *const u8,
        map: *mut u32,
    ) -> i32;
    fn gpio_get_level(pin: i32) -> i32;
    fn gpio_set_level(pin: i32, level: u32) -> i32;
    fn gpio_set_direction(pin: i32, mode: i32) -> i32;
    fn gpio_pullup_en(pin: i32) -> i32;
    fn gpio_hold_dis(pin: i32) -> i32;
    fn gpio_deep_sleep_hold_dis();
    fn rtc_gpio_deinit(pin: i32) -> i32;
    fn game_audio_configure(config: *const Audio) -> i32;
    fn game_audio_init(hz: u32) -> i32;
    fn game_audio_set_enabled(on: bool);
    fn game_audio_set_playing(on: bool);
    fn game_audio_output_ready() -> bool;
    fn esp_timer_get_time() -> i64;
    fn xTaskCreatePinnedToCore(
        task: unsafe extern "C" fn(Handle),
        name: *const u8,
        stack: u32,
        arg: Handle,
        priority: u32,
        handle: *mut Handle,
        core: i32,
    ) -> i32;
    fn gray_plan_parallel_configure(config: *const u32) -> bool;
    fn ssd1681_create(config: *const c_void, dev: *mut Handle) -> i32;
    fn ssd1681_enable_continuous_play(dev: Handle) -> i32;
    fn ssd1681_power_on(dev: Handle) -> i32;
    fn fast_display_full(dev: Handle, frame: *const u8, mode: i32) -> i32;
    fn fast_display_wait_slot(dev: Handle, next: i64);
    fn fast_display_set_gray_game(p: *const u8);
    fn fast_display_pending(dev: Handle) -> u32;
    fn fast_display_update(dev: Handle, p: *const u8) -> i32;
    fn board_cycles() -> u32;
    fn ink_replay(
        c: *mut GBContext,
        mode: u32,
        route: *const Row,
        count: usize,
        buf: *mut Slice,
        capacity: usize,
        len: *mut u32,
    ) -> u32;
    fn heap_caps_get_free_size(caps: u32) -> usize;
    fn heap_caps_malloc(bytes: usize, caps: u32) -> Handle;
    fn esp_get_minimum_free_heap_size() -> u32;
}
unsafe fn source() -> *const u8 {
    let part = esp_partition_find_first(1, 255, b"gbrom\0".as_ptr());
    let mut actual = [0; 32];
    let mut ptr = null();
    let mut mapping = 0;
    assert!(
        !part.is_null()
            && esp_partition_get_sha256(part, actual.as_mut_ptr()) == 0
            && actual == EXPECTED
    );
    assert_eq!(
        esp_partition_mmap(part, 0, cartridge::rom_size, 0, &mut ptr, &mut mapping),
        0
    );
    ptr
}
const BYTES: usize = 5760;
#[repr(align(4))]
struct Panel([u8; 5000]);
static mut PANEL: Panel = Panel([0; 5000]);
static mut IMAGE: [[u8; BYTES]; 3] = [[0; BYTES]; 3];
static mut BACK: usize = 0;
// Producer owns back, consumer owns front, exchange transfers ownership.
static MIDDLE: AtomicU32 = AtomicU32::new(2);
static READY: AtomicU32 = AtomicU32::new(0);
static UPDATES: AtomicU32 = AtomicU32::new(0);
unsafe extern "C" fn display(_: Handle) {
    assert_eq!(esp_clk_cpu_freq(), 40_000_000);
    assert!(gray_plan_parallel_configure([4096, 5, 1, 19, 1].as_ptr()));
    let mut dev = null_mut();
    let panel = addr_of_mut!(PANEL.0).cast();
    assert_eq!(ssd1681_create(null(), &mut dev), 0);
    assert_eq!(ssd1681_enable_continuous_play(dev), 0);
    assert_eq!(ssd1681_power_on(dev), 0);
    assert_eq!(fast_display_full(dev, panel, 1), 0);
    check_clock();

    let mut front = 1;
    let mut next = 0;
    let mut service = esp_timer_get_time();
    READY.store(1, Release);
    while READY.load(Acquire) == 1 {
        vTaskDelay(1);
    }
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
    READY.store(3, Release);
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
#[no_mangle]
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
#[no_mangle]
unsafe extern "C" fn board_poll() -> u8 {
    static mut BUTTONS: [Button; 2] = unsafe { core::mem::zeroed() };
    let mut mask = 0;
    for (i, pin) in [0, 18].into_iter().enumerate() {
        let b = &mut BUTTONS[i];
        board_event(
            b,
            gpio_get_level(pin) == 0,
            i == 1,
            true,
            esp_timer_get_time(),
        );
        if b.stable {
            mask |= 1 << i;
        }
    }
    if mask == 3 {
        8
    } else {
        mask
    }
}
#[no_mangle]
unsafe extern "C" fn board_script(mask: u8) -> u8 {
    board_poll();
    inject(mask as u32);
    assert_eq!(crate::input::map_keys(RAW), mask);
    assert_eq!(esp_clk_cpu_freq(), 40_000_000);
    mask
}
// ESP32-S3 EXTMEM_IBUS_ACS_MISS_CNT and EXTMEM_IBUS_ACS_CNT.
// Both cores share these counters. Never clear them or change cache policy.
static mut START_BUS: (u32, u32) = (0, 0);
unsafe fn instruction_bus() -> (u32, u32) {
    let misses = (0x600c_40c8 as *const u32).read_volatile();
    let accesses = (0x600c_40cc as *const u32).read_volatile();
    (misses, accesses)
}
#[no_mangle]
unsafe extern "C" fn board_begin(_: u32) -> u32 {
    START_BUS = instruction_bus();
    board_cycles()
}
#[no_mangle]
unsafe extern "C" fn board_live() {
    printf(b"LIVE BOOT=A PWR=B both=START\n\0".as_ptr().cast());
}
#[no_mangle]
unsafe extern "C" fn board_report(
    _: *mut GBContext,
    s: &Stats,
    row: u32,
    end: u32,
    _: u32,
    ticks: u32,
) {
    let (misses, accesses) = instruction_bus();
    let misses = misses.wrapping_sub(START_BUS.0);
    let accesses = accesses.wrapping_sub(START_BUS.1);
    printf(b"row=%u slices=%u cycles=%llu elapsed_us=%lld frames=%u late=%u peak_us=%u ticks=%u updates=%u free_min=%u imiss=%u ibus=%u\n\0".as_ptr().cast(),row,end,s.cycles,s.elapsed,s.frames,s.late,s.peak,ticks,UPDATES.load(Relaxed),esp_get_minimum_free_heap_size(),misses,accesses);
}
unsafe fn execute(ctx: *mut GBContext) {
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
    game_audio_set_playing(true);
    for _ in 0..300 {
        if game_audio_output_ready() {
            break;
        }
        vTaskDelay(10);
    }
    check_clock();
    prepare_packets();
    PRODUCER = xTaskGetCurrentTaskHandle();
    assert_eq!(
        xTaskCreatePinnedToCore(
            pack_task,
            b"pack\0".as_ptr(),
            if cfg!(audio_worker) {6144} else if cfg!(raster_worker) {4096} else {2560},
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
    let count = ROUTE
        .iter()
        .map(|r| usize::from(r.count))
        .try_fold(0usize, usize::checked_add)
        .unwrap();
    let trace = heap_caps_malloc(
        count.checked_mul(core::mem::size_of::<Slice>()).unwrap(),
        (1 << 10) | (1 << 2),
    );
    assert!(!trace.is_null());
    let mut len = 0;
    #[cfg(pc_sample)]
    sample::start(count);
    ink_replay(
        ctx,
        0,
        ROUTE.as_ptr(),
        ROUTE.len(),
        trace.cast(),
        count,
        &mut len,
    );
    assert_eq!(len as usize, count);
    #[cfg(raster_worker)]
    {
        let (remote,local) = super::super::ppu::raster::totals();
        printf(b"raster_remote=%u raster_local=%u\n\0".as_ptr().cast(), remote,local);
    }
    #[cfg(audio_worker)]
    {
        let (remote, local, dots) = super::super::audio_job::totals();
        printf(b"apu_remote=%u apu_local=%u remote_dots=%llu\n\0".as_ptr().cast(),remote,local,dots);
    }
    game_audio_set_playing(false);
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
    free(trace);
    #[cfg(pc_sample)]
    sample::export();
}
