//! Exercise the production device logic with private I/O and no host clock.
#[path = "../src/guest/state.rs"]
mod state;
use core::ffi::c_void;
use state::*;
#[allow(non_upper_case_globals)]
const gbrt_force_scalar_timer: bool = false;
unsafe fn gb_is_cgb_hardware(c: *const GBContext) -> bool {
    (*c).config.model == GB_MODEL_CGB
}
unsafe fn gb_is_cgb_mode(c: *const GBContext) -> bool {
    gb_is_cgb_hardware(c) && !(*c).config.cgb_compatibility_mode
}
unsafe fn gbrt_audio_sync(_: *mut GBContext) {}
unsafe fn gb_audio_div_reset(_: *mut c_void, _: u16, _: bool) {
    unreachable!()
}
include!("../src/guest/timer.rs");
include!("../src/guest/serial.rs");

fn context(io: &mut [u8; 16]) -> GBContext {
    // SAFETY: Numeric fields, nullable callbacks and unbound pointers accept zero.
    let mut cpu: GBContext = unsafe { core::mem::zeroed() };
    cpu.io = io.as_mut_ptr();
    cpu
}

#[test]
fn batched_timer_matches_single_cycles() {
    let (mut a, mut b) = ([0; 16], [0; 16]);
    let (mut slow, mut fast) = (context(&mut a), context(&mut b));
    for (tac, divider, pending, tima) in timer_inputs() {
        a[TAC] = tac;
        a[TIMA] = tima;
        a[TMA] = 0xfc;
        a[15] = 0xa1;
        b.copy_from_slice(&a);
        for c in [&mut slow, &mut fast] {
            c.div_counter = divider;
            c.tima_reload_pending = pending;
        }
        for cycles in [0, 1, 2, 1, 4, 7, 16, 32, 257, 1024] {
            // SAFETY: The two contexts have distinct, live IO arrays covering all timer and interrupt registers.
            unsafe {
                gb_timer_tick_scalar(&mut slow, cycles);
                gb_timer_tick(&mut fast, cycles)
            }
            assert_eq!(
                (slow.div_counter, slow.tima_reload_pending, a),
                (fast.div_counter, fast.tima_reload_pending, b)
            );
        }
    }
}

fn timer_inputs() -> impl Iterator<Item = (u8, u16, u8, u8)> {
    const DIVIDERS: [u16; 11] = [0, 7, 8, 15, 16, 63, 255, 511, 1023, 0xfffe, 0xffff];
    const PENDING: [u8; 9] = [0, 1, 2, 3, 4, 0x81, 0x82, 0x83, 0x84];
    (0..8)
        .flat_map(|tac| DIVIDERS.into_iter().map(move |div| (tac, div)))
        .flat_map(|(tac, div)| PENDING.into_iter().map(move |pending| (tac, div, pending)))
        .flat_map(|(tac, div, pending)| [0, 0xfd, 0xff].map(|tima| (tac, div, pending, tima)))
}

#[test]
fn overflow_and_write_collisions() {
    for delay in 0..=8 {
        let mut io = [0; 16];
        let mut c = context(&mut io);
        io[TAC] = 5;
        io[TIMA] = 255;
        io[TMA] = 42;
        c.div_counter = 15;
        // SAFETY: The timer accesses only c and its 16-byte IO bank, retained throughout each delay.
        unsafe {
            gb_timer_tick(&mut c, 1 + delay);
            assert_eq!((io[TIMA], io[15]), if delay < 4 { (0, 0) } else { (42, 4) });
            timer_write_counter(&mut c, 77);
            let collision = (4..8).contains(&delay);
            assert_eq!(io[TIMA], if collision { 42 } else { 77 });
            timer_write_modulo(&mut c, 93);
            gb_timer_tick(&mut c, 5);
            assert_eq!(io[TIMA], if collision { 93 } else { 77 });
            assert_eq!(io[15], if delay < 4 { 0 } else { 4 });
        }
    }
}
#[test]
fn divider_reset_and_control_edges() {
    let mut io = [0; 16];
    let mut c = context(&mut io);
    for (select, mask) in [512, 8, 32, 128].into_iter().enumerate() {
        let enabled = 4 | select as u8;
        c.div_counter = mask;
        io[TAC] = enabled;
        io[TIMA] = 1;
        // SAFETY: The context keeps the live IO bank and has no attached APU to call on reset.
        unsafe { gb_timer_write_div(&mut c) }
        assert_eq!((c.div_counter, io[DIV], io[TIMA]), (0, 0, 2));
        c.div_counter = mask;
        c.config.model = GB_MODEL_DMG;
        // SAFETY: TAC and TIMA are in the same live 16-byte IO bank, with no callbacks enabled.
        unsafe { gb_timer_write_tac(&mut c, 0) }
        assert_eq!(io[TIMA], 3);
        c.div_counter = mask * 2;
        // SAFETY: This exclusive DMG context retains its IO storage across the divider change.
        unsafe { gb_timer_write_tac(&mut c, enabled) }
        assert_eq!(io[TIMA], 4);
        c.div_counter = mask;
        c.config.model = GB_MODEL_CGB;
        // SAFETY: Changing the model leaves the IO pointer and bounds unchanged for the CGB write.
        unsafe { gb_timer_write_tac(&mut c, 0) }
        assert_eq!(io[TIMA], 4);
    }
}

#[path = "devices/serial.rs"]
mod serial_tests;
