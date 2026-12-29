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
    // Numeric fields, nullable callbacks and unbound pointers accept zero.
    let mut cpu: GBContext = unsafe { core::mem::zeroed() };
    cpu.io = io.as_mut_ptr();
    cpu
}

#[test]
fn batched_timer_matches_single_cycles() {
    let (mut a, mut b) = ([0; 16], [0; 16]);
    let (mut slow, mut fast) = (context(&mut a), context(&mut b));
    for tac in 0..8 {
        for divider in [0, 7, 8, 15, 16, 63, 255, 511, 1023, 0xfffe, 0xffff] {
            for pending in [0, 1, 2, 3, 4, 0x81, 0x82, 0x83, 0x84] {
                for tima in [0, 0xfd, 0xff] {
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
        }
    }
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
        unsafe { gb_timer_write_div(&mut c) }
        assert_eq!((c.div_counter, io[DIV], io[TIMA]), (0, 0, 2));
        c.div_counter = mask;
        c.config.model = GB_MODEL_DMG;
        unsafe { gb_timer_write_tac(&mut c, 0) }
        assert_eq!(io[TIMA], 3);
        c.div_counter = mask * 2;
        unsafe { gb_timer_write_tac(&mut c, enabled) }
        assert_eq!(io[TIMA], 4);
        c.div_counter = mask;
        c.config.model = GB_MODEL_CGB;
        unsafe { gb_timer_write_tac(&mut c, 0) }
        assert_eq!(io[TIMA], 4);
    }
}
unsafe extern "C" fn capture(ctx: *mut GBContext, value: u8) {
    // Store the callback's view without unwinding across the ABI.
    let io = (*ctx).io;
    *io = value;
    *io.add(8) = *io.add(1);
    *io.add(9) = *io.add(2);
    *io.add(10) = *io.add(15);
    *io.add(11) = (*ctx).serial_transfer.active;
    *io.add(12) += 1;
}
#[test]
fn serial_control_and_completion() {
    let mut io = [0; 16];
    let mut c = context(&mut io);
    c.callbacks.on_serial_byte = Some(capture);
    for (model, compat) in [
        (GB_MODEL_DMG, false),
        (GB_MODEL_CGB, false),
        (GB_MODEL_CGB, true),
    ] {
        c.config.model = model;
        c.config.cgb_compatibility_mode = compat;
        for enabled in [false, true] {
            c.config.enable_serial = enabled;
            for value in 0..=255u8 {
                io.fill(0);
                io[1] = 0x5a;
                io[15] = 0x21;
                unsafe { serial_write(&mut c, value) }
                let sc = value | if model == GB_MODEL_DMG { 0x7e } else { 0x7c };
                assert_eq!(io[2], sc);
                let active = enabled && value & 0x81 == 0x81;
                let fast = active && model == GB_MODEL_CGB && !compat && value & 2 != 0;
                let duration = if !active {
                    0
                } else if fast {
                    128
                } else {
                    4096
                };
                assert_eq!(
                    (
                        c.serial_transfer.active,
                        c.serial_transfer.fast_clock,
                        c.serial_transfer.cycles_remaining
                    ),
                    (active as u8, fast as u8, duration)
                );
                if active {
                    unsafe { gb_serial_tick(&mut c, duration - 1) }
                    assert_eq!(
                        (io[12], io[1], c.serial_transfer.cycles_remaining),
                        (0, 0x5a, 1)
                    );
                }
                unsafe {
                    gb_serial_tick(&mut c, 1);
                    gb_serial_tick(&mut c, 4096)
                }
                if active {
                    assert_eq!(
                        (io[0], &io[8..13]),
                        (0x5a, &[255, sc & 127, 0x29, 0, 1][..])
                    );
                } else {
                    assert_eq!((io[12], io[1], io[15]), (0, 0x5a, 0x21));
                }
            }
        }
    }
}

#[test]
fn serial_cancel_and_restart() {
    let mut io = [0; 16];
    let mut c = context(&mut io);
    c.config.model = GB_MODEL_DMG;
    c.config.enable_serial = true;
    c.callbacks.on_serial_byte = Some(capture);
    io[SERIAL_DATA] = 42;
    unsafe {
        serial_write(&mut c, 0x81);
        gb_serial_tick(&mut c, 4095);
        serial_write(&mut c, 0);
        gb_serial_tick(&mut c, 4096);
        assert_eq!((io[12], io[15], io[SERIAL_DATA]), (0, 0, 42));
        serial_write(&mut c, 0x81);
        gb_serial_tick(&mut c, 4095);
        serial_write(&mut c, 0x81);
        gb_serial_tick(&mut c, 4095);
        assert_eq!((io[12], c.serial_transfer.cycles_remaining), (0, 1));
        gb_serial_tick(&mut c, 1);
        assert_eq!((io[12], io[15], io[0]), (1, SERIAL_IRQ, 42));
    }
}

#[test]
fn dmg_serial_uses_divider_phase() {
    let mut io = [0; 16];
    let mut c = context(&mut io);
    c.config.model = GB_MODEL_DMG;
    c.config.enable_serial = true;
    for phase in 0..256 {
        c.div_counter = 0xab00 | phase;
        unsafe {
            serial_write(&mut c, 0x81);
            gb_serial_tick(&mut c, 4095 - u32::from(phase));
            assert_ne!(io[2] & 0x80, 0);
            gb_serial_tick(&mut c, 1);
            assert_eq!(io[2] & 0x80, 0);
        }
    }
}
