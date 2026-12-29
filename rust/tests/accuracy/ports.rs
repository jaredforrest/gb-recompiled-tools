impl Comparison {
    unsafe fn serial_phases(&self) {
        let Self {
            ctx,
            regs,
            reference: g,
            ..
        } = *self;
        // Independently test the divider phase with aligned writes to SC.
        // Reset DIV, vary the write slot, then poll the transfer bit until it clears.
        for phase in 0..64 {
            (*ctx).pc = 0x200;
            (*regs)[5] = (*ctx).pc;
            for step in 0..500 {
                let bytes = match step {
                    0 => [0xaf, 0, 0],
                    1 => [0xe0, 2, 0],
                    2 => [0xe0, 4, 0],
                    3 => [0x3e, 0x81, 0],
                    i if i < phase + 4 => [0, 0, 0],
                    i if i == phase + 4 => [0xe0, 2, 0],
                    _ => [0xf0, 2, 0],
                };
                self.write_instruction(bytes);
                let ticks = gb_debug_step(ctx, GB_EXECUTION_INTERPRETER);
                assert_eq!(GB_run(g), ticks * 2);
                if bytes[0] == 0xf0 {
                    let a = (*ctx).af.bytes().a;
                    assert_eq!(
                        a,
                        ((*regs)[0] >> 8) as u8,
                        "SC phase {phase} step {step} DIV {}",
                        (*ctx).div_counter
                    );
                    if a & 128 == 0 {
                        break;
                    }
                }
                assert!(step < 499);
            }
        }
    }

    unsafe fn compare_ports(&self) {
        let Self {
            ctx, reference: g, ..
        } = *self;
        // Compare unused DMG ports and the TAC mask on live reads. Avoid
        // writes that unmap a boot ROM or change LCD or DMA state.
        for offset in [3, 7, 8, 9, 10, 11, 12, 13, 14, 0x4c, 0x57, 0x60, 0x7f] {
            let addr = 0xff00 | offset;
            for value in [0, 1, 0x55, 0xaa, 0xff] {
                GB_write_memory(g, addr, value);
                gb_write8(ctx, addr, value);
                assert_eq!(
                    gb_read8(ctx, addr),
                    GB_read_memory(g, addr),
                    "port {addr:04x} write {value:02x}"
                );
            }
        }
    }
}
