// Included in the generated page test's single-owner runtime.
unsafe fn check_memory_ops(cpu: *mut GBContext) {
    for (index, [op, arg]) in OPERATIONS.into_iter().enumerate() {
        let pc = 900 + index as u16 * 4;
        let cost = if op == 0xcb && arg >= 0x80 { 16 } else { 12 };
        let size = if matches!(op, 0x34 | 0x35) { 1 } else { 2 };
        for addr in [
            0x0120, 0x8000, 0xc000, 0xcfff, 0xd000, 0xdfff, 0xe000, 0xff80,
        ] {
            for budget in [0, cost - 1, cost, cost + 1] {
                for input in [0, 15, 16, 127, 128, 255] {
                    let mut expected = None;
                    for compiled in [false, true] {
                        gb_context_reset(cpu, true);
                        gb_write8(cpu, 0xff40, 0);
                        if addr >= 0x8000 {
                            gb_write8(cpu, addr, input);
                        }
                        (*cpu).hl.word = addr;
                        (*cpu).pc = pc;
                        (*cpu).f_c = input & 1;
                        let start = (*cpu).cycles;
                        if compiled {
                            s3_cpu.owner = cpu;
                            s3_cpu.span = budget;
                            (*cpu).safe_ticks = budget;
                            assert_eq!(cartridge::extra_rom(cpu, 0, pc.into()), 1);
                            if (0xc000..0xe000).contains(&addr) && budget > cost {
                                // The compiled instruction actually deferred its ticks.
                                assert_eq!((*cpu).safe_ticks, budget - cost);
                                assert_eq!((*cpu).cycles, start);
                            }
                            s3_leave(cpu);
                        } else {
                            gb_debug_step(cpu, GB_EXECUTION_INTERPRETER);
                        }
                        let c = &*cpu;
                        assert_eq!((c.pc, c.cycles.wrapping_sub(start)), (pc + size, cost));
                        let state = (
                            c.hl.word,
                            c.f_z,
                            c.f_n,
                            c.f_h,
                            c.f_c,
                            c.div_counter,
                            c.rom_bank_low,
                            c.ram_enabled,
                            gb_read8(cpu, addr),
                        );
                        if let Some(reference) = expected {
                            assert_eq!(
                                reference, state,
                                "op {op:x}/{arg:x} at {addr:x}, budget {budget}, byte {input}"
                            );
                        } else {
                            expected = Some(state);
                        }
                    }
                }
            }
        }
    }
}
