// SC and SB share the guest I/O page. Complete the transfer before invoking
// the host, which can re-enter the bus and start a new transfer.
const SERIAL_DATA: usize = 1;
const SERIAL_CONTROL: usize = 2;
const SERIAL_START: u8 = 0x80;
const INTERNAL_CLOCK: u8 = 1;
const FAST_CLOCK: u8 = 2;
const SERIAL_IRQ: u8 = 8;

// Widen SC before masking to preserve the Xtensa bus write instruction sequence.
#[inline(always)]
unsafe fn serial_write(ctx: *mut GBContext, value: u8) {
    let mut sc = (0x7c | (i32::from(value) & 0x83)) as u8;
    if !gb_is_cgb_hardware(ctx) {
        sc = (i32::from(sc) | i32::from(FAST_CLOCK)) as u8;
    }
    *(*ctx).io.add(SERIAL_CONTROL) = sc;
    (*ctx).serial_transfer.active = 0;
    (*ctx).serial_transfer.fast_clock = 0;
    (*ctx).serial_transfer.cycles_remaining = 0;
    if i32::from(sc) & i32::from(SERIAL_START) != 0
        && i32::from(sc) & i32::from(INTERNAL_CLOCK) != 0
        && i32::from((*ctx).config.enable_serial) != 0
    {
        (*ctx).serial_transfer.active = 1;
        (*ctx).serial_transfer.fast_clock =
            if i32::from(gb_is_cgb_mode(ctx)) != 0 && i32::from(sc) & i32::from(FAST_CLOCK) != 0 {
                1
            } else {
                0
            };
        (*ctx).serial_transfer.cycles_remaining =
            if i32::from((*ctx).serial_transfer.fast_clock) != 0 {
                128
            } else if gb_is_cgb_hardware(ctx) {
                4096
            } else {
                // Normal DMG transfer starts on the next divider half-period.
                4096 - (u32::from((*ctx).div_counter) & 255)
            };
    }
}
unsafe fn gb_serial_tick(ctx: *mut GBContext, cycles: u32) {
    if (*ctx).serial_transfer.active == 0 {
        return;
    }
    if cycles >= (*ctx).serial_transfer.cycles_remaining {
        let outgoing = *(*ctx).io.add(SERIAL_DATA);
        (*ctx).serial_transfer.active = 0;
        (*ctx).serial_transfer.cycles_remaining = 0;
        *(*ctx).io.add(SERIAL_CONTROL) &= !SERIAL_START;
        *(*ctx).io.add(SERIAL_DATA) = 0xff;
        *(*ctx).io.add(0x0f) |= SERIAL_IRQ;
        if let Some(send) = (*ctx).callbacks.on_serial_byte {
            send(ctx, outgoing);
        }
        return;
    }
    (*ctx).serial_transfer.cycles_remaining -= cycles;
}
