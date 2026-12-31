use super::*;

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
                check_control(&mut c, &mut io, value);
            }
        }
    }
}

fn check_control(c: &mut GBContext, io: &mut [u8; 16], value: u8) {
    // Keep the callback pointer derived from this borrow of the register array.
    c.io = io.as_mut_ptr();
    let model = c.config.model;
    let compat = c.config.cgb_compatibility_mode;
    let enabled = c.config.enable_serial;
    io.fill(0);
    io[1] = 0x5a;
    io[15] = 0x21;
    // SAFETY: c.io was rebound to this 16-byte array, including both serial registers.
    unsafe { serial_write(c, value) }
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
        // SAFETY: Active transfers have positive duration and keep the callback buffer attached.
        unsafe { gb_serial_tick(c, duration - 1) }
        assert_eq!(
            (io[12], io[1], c.serial_transfer.cycles_remaining),
            (0, 0x5a, 1)
        );
    }
    // SAFETY: Completion and idle ticks run synchronously while all 16 IO bytes remain live.
    unsafe {
        gb_serial_tick(c, 1);
        gb_serial_tick(c, 4096)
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

#[test]
fn serial_cancel_and_restart() {
    let mut io = [0; 16];
    let mut c = context(&mut io);
    c.config.model = GB_MODEL_DMG;
    c.config.enable_serial = true;
    c.callbacks.on_serial_byte = Some(capture);
    io[SERIAL_DATA] = 42;
    // SAFETY: capture records the callback inside this same live IO array, at offsets below 16.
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
        // SAFETY: Serial ticks use the attached IO array, with no callback registered in this context.
        unsafe {
            serial_write(&mut c, 0x81);
            gb_serial_tick(&mut c, 4095 - u32::from(phase));
            assert_ne!(io[2] & 0x80, 0);
            gb_serial_tick(&mut c, 1);
            assert_eq!(io[2] & 0x80, 0);
        }
    }
}
