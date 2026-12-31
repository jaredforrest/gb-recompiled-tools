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
    #[cfg(av_commands)]
    pub unsafe fn apply_write(
        ctx: *mut super::state::GBContext,
        sink: *mut Vec<(u16, u32)>,
        addr: u16,
        value: u8,
        dmg: bool,
    ) {
        assert!(ctx.is_null() && dmg);
        let (div, ticks) = (*sink).last().copied().unwrap();
        assert_eq!(addr, 0xff12);
        assert_eq!(value, div as u8);
        assert_eq!(ticks as u16, div.wrapping_add(16384));
        (*sink).push((addr, value.into()));
    }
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
    // SAFETY: No worker exists yet. The CPU and its sink remain live until after the final join.
    unsafe {
        for i in 0..19 {
            publish(&mut cpu, i);
        }
        queue::consume();
        queue::finish();
        #[cfg(av_commands)]
        assert_eq!(queue::totals(), (19, 0, 19 * 16384 + 171));
        #[cfg(not(av_commands))]
        assert_eq!(queue::totals(), (3, 16, 3 * 16384 + 51));
    }
    let stop = AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            while !stop.load(Ordering::Acquire) {
                // SAFETY: This is the only consumer and its scope cannot outlive the sink.
                unsafe { queue::consume() }
                std::hint::spin_loop();
            }
        });
        for i in 19..100_000 {
            publish(&mut cpu, i);
            if i % 13 == 0 {
                // SAFETY: Only the producer may join the queue and the scoped consumer is still live.
                unsafe { queue::finish() }
            }
        }
        stop.store(true, Ordering::Release);
    });
    // SAFETY: The worker has joined and the final producer barrier has drained the queue.
    let (remote, local, _) = unsafe { queue::totals() };
    assert_eq!(remote + local, 100_000);
    let mut jobs = sink.into_iter();
    for i in 0..100_000 {
        assert_eq!(jobs.next(), Some((i as u16, 16384 + i)));
        if cfg!(av_commands) && i % 2 != 0 {
            assert_eq!(jobs.next(), Some((0xff12, i & 255)));
        }
    }
    assert!(jobs.next().is_none());
    #[cfg(av_commands)]
    // SAFETY: The consumer has joined and can no longer update the command counter.
    assert_eq!(unsafe { queue::command_count() }, 50000);
}

fn publish(cpu: &mut state::GBContext, i: u32) {
    // SAFETY: The sole producer queues the test CPU whose sink lives through the worker join.
    unsafe {
        cpu.audio_pending_old_div = i as u16;
        cpu.audio_pending_cpu_cycles = 16384 + i;
        if i % 2 == 0 {
            queue::offer(cpu);
        } else {
            #[cfg(av_commands)]
            queue::command(cpu, 0xff12, i as u8);
            #[cfg(not(av_commands))]
            queue::offer(cpu);
        }
        assert_eq!(cpu.audio_pending_cpu_cycles, 0);
    }
}
