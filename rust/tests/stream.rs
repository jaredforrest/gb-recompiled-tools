//! Exercise the real queue with a deterministic sink. Cover reclaim,
//! saturation and producer/consumer races without relying on a wall clock.
use std::sync::atomic::{AtomicBool, Ordering};

mod state {
    pub struct GBContext {
        pub apu: *mut core::ffi::c_void,
        pub audio_pending_old_div: u16,
        pub audio_pending_cpu_cycles: u32,
        pub audio_cycles_until_event: u32,
    }
}

mod gbrt {
    pub mod app {
        pub fn notify_raster() {}
    }
}

mod audio {
    pub unsafe fn advance_interval(
        _: *mut super::state::GBContext,
        sink: *mut Vec<(u16, u32)>,
        div: u16,
        ticks: u32,
        double_speed: bool,
        remainder: u8,
    ) {
        assert!(!double_speed);
        assert_eq!(remainder, 0);
        (*sink).push((div, ticks));
    }
}

#[path = "../src/guest/audio_stream.rs"]
mod queue;

#[test]
fn intervals_are_consumed_once_in_order_across_barriers() {
    let mut sink = Vec::<(u16, u32)>::new();
    let mut cpu = state::GBContext {
        apu: (&raw mut sink).cast(),
        audio_pending_old_div: 0,
        audio_pending_cpu_cycles: 0,
        audio_cycles_until_event: 0,
    };
    let publish = |cpu: &mut state::GBContext, i: u32| unsafe {
        cpu.audio_pending_old_div = i as u16;
        cpu.audio_pending_cpu_cycles = 16384 + i;
        queue::offer(cpu);
        assert_eq!(cpu.audio_pending_cpu_cycles, 0);
    };
    unsafe {
        for i in 0..19 {
            publish(&mut cpu, i);
        }
        queue::consume();
        queue::finish();
        assert_eq!(queue::totals(), (3, 16, 3 * 16384 + 51));
    }
    let stop = AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            while !stop.load(Ordering::Acquire) {
                unsafe { queue::consume() }
                std::hint::spin_loop();
            }
        });
        for i in 19..100_000 {
            publish(&mut cpu, i);
            if i % 13 == 0 {
                unsafe { queue::finish() }
            }
        }
        stop.store(true, Ordering::Release);
    });
    let (remote, local, _) = unsafe { queue::totals() };
    assert_eq!(remote + local, 100_000);
    assert_eq!(sink.len(), 100_000);
    for (i, job) in sink.into_iter().enumerate() {
        assert_eq!(job, (i as u16, 16384 + i as u32));
    }
}
