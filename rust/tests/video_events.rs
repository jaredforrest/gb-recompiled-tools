//! Drive the real event queue with a dot-counting PPU. One test owns all
//! globals and exercises both reclaim and concurrent publication.
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Default)]
struct GBPPU {
    lcdc: u8,
    scanline: u8,
    lcd_startup_phase: u8,
    mode: u8,
    mode_cycles: u32,
    hblank_length: u16,
    elapsed: u32,
    writes: Vec<(u32, u16, u8)>,
}
struct GBContext {
    ppu: *mut GBPPU,
    safe_ticks: u32,
    cycles: u32,
    last_sync_cycles: u32,
    io: *mut u8,
}
mod ppu {
    use super::*;
    pub mod raster {
        pub static mut PPU_OWNER: bool = false;
        pub fn finish() {}
    }
    pub unsafe fn ppu_tick(p: *mut GBPPU, c: *mut GBContext, dots: u32) {
        (*p).elapsed += dots;
        if raster::PPU_OWNER {
            gbrt::video_events::request_stat();
        } else {
            *(*c).io.add(15) |= 2;
        }
    }
    pub unsafe fn ppu_write_register(p: *mut GBPPU, _: *mut GBContext, a: u16, v: u8) {
        (*p).writes.push(((*p).elapsed, a, v));
    }
}
#[path = "../src/guest"]
mod gbrt {
    use super::*;
    pub const PPU_MODE_OAM: u8 = 2;
    pub const PPU_MODE_DRAW: u8 = 3;
    pub const PPU_MODE_HBLANK: u8 = 0;
    pub mod app {
        pub fn notify_raster() {}
    }
    struct Window {
        span: u32,
        vram_safe: bool,
    }
    #[allow(non_upper_case_globals)]
    static s3_cpu: Window = Window {
        span: 32768,
        vram_safe: false,
    };
    pub mod video_events;
    pub unsafe fn interval(c: *mut GBContext, remote: bool) {
        use video_events::*;
        let p = (*c).ppu;
        (*p).elapsed = 0;
        (*p).writes.clear();
        *(*c).io.add(15) = 1;
        (*c).safe_ticks = s3_cpu.span - 7000;
        advance(c);
        assert!(active());
        if remote {
            consume();
            assert_eq!(*(*c).io.add(15), 1);
            assert_eq!((*p).elapsed, 7000 - (7000 + 80 + 33) % 456);
        }
        for i in 0..31 {
            (*c).safe_ticks -= 8;
            assert!(write(c, 0xff43, i));
        }
        assert!(!write(c, 0xff43, 99));
        join(c);
        assert!(!active());
        assert_eq!(*(*c).io.add(15), 3);
        assert_eq!((*c).last_sync_cycles, (*c).cycles.wrapping_add(7248));
        (*c).cycles = (*c).last_sync_cycles;
        assert_eq!((*p).elapsed, 7248);
        assert_eq!((*p).writes.len(), 31);
        for (i, w) in (*p).writes.iter().enumerate() {
            assert_eq!(*w, (7008 + 8 * i as u32, 0xff43, i as u8));
        }
    }
}

#[test]
fn wrap_saturation_interrupts_and_reuse() {
    let mut p = GBPPU {
        lcdc: 128,
        mode: 3,
        mode_cycles: 33,
        ..Default::default()
    };
    let mut io = [0u8; 16];
    let mut ctx = GBContext {
        ppu: &raw mut p,
        safe_ticks: 0,
        cycles: u32::MAX - 511,
        last_sync_cycles: u32::MAX - 511,
        io: io.as_mut_ptr(),
    };
    let stop = AtomicBool::new(false);
    // SAFETY: One producer owns ctx. The worker touches only published intervals,
    // joins before the next reset, and cannot outlive the stack allocations.
    unsafe {
        gbrt::interval(&raw mut ctx, true);
        gbrt::interval(&raw mut ctx, false);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                while !stop.load(Ordering::Acquire) {
                    gbrt::video_events::consume();
                    std::hint::spin_loop();
                }
            });
            struct Stop<'a>(&'a AtomicBool);
            impl Drop for Stop<'_> {
                fn drop(&mut self) {
                    self.0.store(true, Ordering::Release);
                }
            }
            let _guard = Stop(&stop);
            for _ in 0..10_000 {
                gbrt::interval(&raw mut ctx, false);
            }
        });
        let (remote, local, _, writes, epochs, _) = gbrt::video_events::totals();
        assert_eq!(epochs, 10002);
        assert_eq!(writes, 31 * epochs);
        assert_eq!(remote + local, 32 * epochs);
    }
}
