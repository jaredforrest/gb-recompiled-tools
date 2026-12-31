//! Verify the single in-flight graphics interval with a deterministic sink.
use std::sync::atomic::{AtomicBool, Ordering};

#[path = "../src/guest/ppu_job.rs"]
mod queue;

mod state {
    pub struct GBContext {
        pub ppu: *mut core::ffi::c_void,
        pub cycles: u32,
        pub last_sync_cycles: u32,
    }
}

mod gbrt {
    pub mod app {
        pub fn notify_raster() {}
    }
}

mod ppu {
    pub mod raster {
        pub(crate) static mut PPU_OWNER: bool = false;
        pub unsafe fn finish() {}
    }

    pub unsafe fn ppu_tick(out: *mut Vec<u32>, _: *mut super::state::GBContext, dots: u32) {
        (*out).push(dots);
    }
}

#[test]
fn rollover_prefix_and_contended_handoffs() {
    let mut sink = Vec::<u32>::new();
    let mut ctx = state::GBContext {
        ppu: std::ptr::addr_of_mut!(sink).cast(),
        cycles: 1,
        last_sync_cycles: u32::MAX,
    };
    let stop = AtomicBool::new(false);
    // SAFETY: The producer only accesses the sink after joining. Keep both
    // allocations alive until the worker exits.
    unsafe {
        queue::publish(&mut ctx);
        queue::join();
        assert_eq!(ctx.last_sync_cycles, 1);
        queue::dispatch(&mut ctx, 8);
        queue::consume();
        queue::join();
        assert_eq!(ctx.last_sync_cycles, 1);
        assert_eq!(queue::totals(), (1, 1, 7, 0));
        assert_eq!(sink, [2, 7]);
        ctx.last_sync_cycles = 8;
        ctx.cycles = 8;
        std::thread::scope(|scope| {
            scope.spawn(|| {
                while !stop.load(Ordering::Acquire) {
                    queue::consume();
                }
            });
            for n in 1..=10000 {
                ctx.cycles += n;
                queue::publish(&mut ctx);
                queue::join();
            }
            stop.store(true, Ordering::Release);
        });
        let (remote, local, _, _) = queue::totals();
        assert_eq!(remote + local, 10002);
        assert!(sink[2..].iter().copied().eq(1..=10000));
    }
}
