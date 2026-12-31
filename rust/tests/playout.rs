//! Exercise the board's actual queue with a deterministic host clock.
#![allow(dead_code, non_snake_case, non_upper_case_globals)]
use inkboy::{replay, video};
mod ppu {
    pub static mut ink_changed: [u32; 5] = [0; 5];
}
static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());
mod driver {
    pub mod app {
        use core::{
            ptr::addr_of_mut,
            sync::atomic::{AtomicU32, Ordering::*},
        };
        const VIDEO_US: i64 = 18000;
        const AUDIO_US: i64 = 45000;
        const BYTES: usize = 5760;
        type Handle = *mut u8;
        static UPDATES: AtomicU32 = AtomicU32::new(0);
        static mut NOW: i64 = 0;
        unsafe fn esp_timer_get_time() -> i64 {
            NOW
        }
        unsafe fn vTaskDelay(ms: u32) {
            NOW += i64::from(ms) * 1000;
        }
        unsafe fn fast_display_pending(_: Handle) -> u32 {
            0
        }
        unsafe fn fast_display_update(_: Handle, _: *mut u8) -> i32 {
            0
        }
        unsafe fn fast_display_set_gray_game(_: *mut u8) {}
        unsafe fn fast_display_wait_slot(_: Handle, _: i64) {}
        extern "C" {
            fn printf(fmt: *const i8, ...) -> i32;
        }
        unsafe fn pack(src: *const u32, dst: *mut u8, masks: &[u32; 5]) {
            crate::video::ink_rows::<true>(src, dst, masks.as_ptr(), 0, 5);
        }
        include!("../firmware/board/clock.rs");
        include!("../firmware/board/queue.rs");

        #[test]
        fn newest_due_with_coalescing_and_panel_stalls() {
            let _guard = crate::SERIAL.lock().unwrap();
            // SAFETY: SERIAL excludes other clock and queue mutations until panel copies have completed.
            unsafe {
                let mut pixels = [0u32; 5760];
                let mut panel = [0u8; BYTES];
                let mut oracle = [0u8; BYTES];
                NOW = 50_000_000;
                for round in 0..80 {
                    // Eight guest images, four panel slots, three buffers.
                    for j in 0..8 {
                        let y = (round * 8 + j) % 144;
                        pixels[y * 40..y * 40 + 40].fill(0x01010101 * ((round + j + 1) % 4) as u32);
                        super::super::ppu::ink_changed[y / 32] |= 1 << (y % 32);
                        DUE = (round * 8 + j + 1) as i64 * PERIOD / 2;
                        board_present(pixels.as_ptr().cast());
                        if j == 5 {
                            pack(pixels.as_ptr(), oracle.as_mut_ptr(), &[u32::MAX; 5]);
                        }
                    }
                    assert!(!next_image(DUE + VIDEO_US - 3 * PERIOD, panel.as_mut_ptr()));
                    next_image(DUE + VIDEO_US - PERIOD, panel.as_mut_ptr());
                    assert_eq!(panel, oracle);
                    pack(pixels.as_ptr(), oracle.as_mut_ptr(), &[u32::MAX; 5]);
                    next_image(DUE + VIDEO_US, panel.as_mut_ptr());
                    assert_eq!(panel, oracle);
                    assert_eq!({ FULL }, round as u32 + 1);
                    assert_eq!({ MERGED }, 4 * (round as u32 + 1));
                    assert!(!next_image(DUE + VIDEO_US, panel.as_mut_ptr()));
                }
                // The producer cannot reuse an image held by the consumer.
                TAG[1].store(LOCK, Release);
                for stamp in 401..500 {
                    let i = reserve(stamp);
                    assert_ne!(i, 1);
                    TAG[i].store(stamp, Release);
                }
                assert_eq!(TAG[1].load(Acquire), LOCK);
            }
        }
        #[test]
        fn audio_preserves_order_and_copies_the_staging_buffer() {
            let _guard = crate::SERIAL.lock().unwrap();
            // SAFETY: SERIAL protects the audio state and each submit synchronously copies 512 live samples.
            unsafe {
                // The audio test uses only the audio state and the shared clock.
                let mut data = [7i16; 512];
                NOW = 16000;
                timed_audio_submit(data.as_ptr(), 512);
                data.fill(8);
                NOW = 32000;
                timed_audio_submit(data.as_ptr(), 512);
                assert_eq!({ AUDIO_COUNT }, 0);
                NOW = 44000;
                service_audio();
                data.fill(9);
                NOW = 49000;
                timed_audio_submit(data.as_ptr(), 512);
                assert_eq!({ AUDIO_COUNT }, 3);
                assert_eq!({ LATE_AUDIO }, 0);
                assert_eq!(crate::WRITES.load(Relaxed), 3);
            }
        }
    }
}
static WRITES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
#[no_mangle]
unsafe extern "C" fn game_audio_submit(src: *const i16, len: usize) {
    let seq = WRITES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    assert_eq!(len, 512);
    assert!(std::slice::from_raw_parts(src, len)
        .iter()
        .all(|&s| s == 7 + seq as i16));
}
