// Waveshare ESP32-S3 ePaper 1.54 V2, InkBoy component ABI.
use crate::{
    input::{board_event, Button},
    replay::{Slice, Stats},
    video::ink_rows,
};
use core::{
    ptr::{addr_of_mut, null, null_mut},
    sync::atomic::{AtomicU32, Ordering::{AcqRel, Acquire, Relaxed, Release}},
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
include!("display.rs");
include!("startup.rs");
#[cfg(floor_probe)]
include!("floor.rs");
#[no_mangle]
unsafe extern "C" fn board_poll() -> u8 {
    // SAFETY: A button stores booleans and signed timestamps. Zero is the initial released state.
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
    ctx: *mut GBContext,
    s: &Stats,
    row: u32,
    end: u32,
    _: u32,
    ticks: u32,
) {
    let (misses, accesses) = instruction_bus();
    #[cfg(floor_probe)]
    checkpoint(ctx, row, s);
    let misses = misses.wrapping_sub(START_BUS.0);
    let accesses = accesses.wrapping_sub(START_BUS.1);
    printf(
        b"row=%u slices=%u cycles=%llu elapsed_us=%lld frames=%u late=%u \
         peak_us=%u ticks=%u updates=%u free_min=%u imiss=%u ibus=%u\n\0".as_ptr().cast(),
        row,end,s.cycles,s.elapsed,s.frames,s.late,s.peak,ticks,UPDATES.load(Relaxed),
        esp_get_minimum_free_heap_size(),misses,accesses);
}
