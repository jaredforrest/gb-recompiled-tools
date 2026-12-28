// Run real single-step dispatch, including bus timing and session accounting.
// Each opcode starts with private memory and a fresh CPU.
pub unsafe fn check_interpreter() {
    let mut rom = [0u8; 32768];
    let mut ram = [0u8; 8192];
    let mut high = [0u8; 127];
    let mut io = [0u8; 129];
    let mut fingerprints = [0xcbf29ce484222325u64; 2];
    for (page, hash) in fingerprints.iter_mut().enumerate() {
        for op in 0..=255u8 {
            let unused = page == 0
                && matches!(
                    op,
                    0xd3 | 0xdb | 0xdd | 0xe3 | 0xe4 | 0xeb | 0xec | 0xed | 0xf4 | 0xfc | 0xfd
                );
            for flags in 0..if unused { 1 } else { 16u8 } {
                let mut cpu: GBContext = core::mem::zeroed();
                let initial = flags.wrapping_mul(17);
                ram.fill(initial);
                high.fill(initial);
                io.fill(0);
                rom[0x200..0x203].copy_from_slice(&if page == 0 {
                    [op, 0x81, 0xc1]
                } else {
                    [0xcb, op, 0]
                });
                cpu.config.model = GB_MODEL_DMG;
                cpu.rom = rom.as_mut_ptr();
                cpu.rom_size = rom.len();
                cpu.io = io.as_mut_ptr();
                cpu.wram = ram.as_mut_ptr();
                cpu.hram = high.as_mut_ptr();
                cpu.control.bytes.single_step_mode = 1;
                cpu.sp = 0xc580;
                cpu.af.word = u16::from_be_bytes([initial, flags << 4]);
                cpu.unpack_flags();
                cpu.bc.word = 0xc281;
                cpu.de.word = 0xc3fe;
                cpu.hl.word = 0xc41f;
                gb_interpret(&raw mut cpu, 0x200);
                assert_eq!(cpu.total_interpreter_instructions, 1);
                assert_eq!(cpu.total_interpreter_cycles, u64::from(cpu.cycles));
                if page == 0 {
                    if (0x80..=0xbf).contains(&op) {
                        let rhs = [0xc2, 0x81, 0xc3, 0xfe, 0xc4, 0x1f, initial, initial]
                            [usize::from(op & 7)];
                        let group = (op >> 3) & 7;
                        let a = i16::from(initial);
                        let b = i16::from(rhs);
                        let carry = i16::from(flags & 1);
                        let wide = match group {
                            0 => a + b,
                            1 => a + b + carry,
                            2 | 7 => a - b,
                            3 => a - b - carry,
                            4 => a & b,
                            5 => a ^ b,
                            _ => a | b,
                        };
                        let subtract = matches!(group, 2 | 3 | 7);
                        let half = match group {
                            4 => true,
                            5 | 6 => false,
                            _ => (a ^ b ^ wide) & 16 != 0,
                        };
                        let result = wide as u8;
                        assert_eq!(cpu.af.bytes().a, if group == 7 { initial } else { result });
                        assert_eq!(
                            [cpu.f_z, cpu.f_n, cpu.f_h, cpu.f_c],
                            [
                                u8::from(result == 0),
                                u8::from(subtract),
                                u8::from(half),
                                u8::from(!(0..=255).contains(&wide))
                            ],
                            "ALU {op:02x}, initial flags {flags:x}"
                        );
                    }
                    // Each conditional family uses NZ, Z, NC, C in that order.
                    let taken = match (op >> 3) & 3 {
                        0 => flags & 8 == 0,
                        1 => flags & 8 != 0,
                        2 => flags & 1 == 0,
                        _ => flags & 1 != 0,
                    };
                    let timing = match op {
                        0x20 | 0x28 | 0x30 | 0x38 => Some((8, 12)),
                        0xc2 | 0xca | 0xd2 | 0xda => Some((12, 16)),
                        0xc4 | 0xcc | 0xd4 | 0xdc => Some((12, 24)),
                        0xc0 | 0xc8 | 0xd0 | 0xd8 => Some((8, 20)),
                        0x80..=0xbf => Some(if op & 7 == 6 { (8, 8) } else { (4, 4) }),
                        _ => None,
                    };
                    if let Some((fallthrough, branch)) = timing {
                        assert_eq!(
                            cpu.cycles,
                            if taken { branch } else { fallthrough },
                            "opcode {op:02x}, flags {flags:x}"
                        );
                    }
                    if matches!(op, 0x20 | 0x28 | 0x30 | 0x38) {
                        assert_eq!(cpu.pc, if taken { 0x183 } else { 0x202 });
                    }
                }
                if page == 1 {
                    // Check the CB operation independently of the decoder.
                    let src = [0xc2, 0x81, 0xc3, 0xfe, 0xc4, 0x1f, initial, initial];
                    let mut expected = src;
                    let reg = usize::from(op & 7);
                    let x = src[reg];
                    let bit = (op >> 3) & 7;
                    let mut expected_flags =
                        [flags >> 3, (flags >> 2) & 1, (flags >> 1) & 1, flags & 1];
                    match op >> 6 {
                        0 => {
                            let (result, carry) = match bit {
                                0 => (x.rotate_left(1), x >> 7),
                                1 => (x.rotate_right(1), x & 1),
                                2 => ((x << 1) | (flags & 1), x >> 7),
                                3 => ((x >> 1) | ((flags & 1) << 7), x & 1),
                                4 => (x << 1, x >> 7),
                                5 => ((x >> 1) | (x & 128), x & 1),
                                6 => (x.rotate_left(4), 0),
                                _ => (x >> 1, x & 1),
                            };
                            expected[reg] = result;
                            expected_flags = [u8::from(result == 0), 0, 0, carry];
                        }
                        1 => expected_flags = [u8::from(x & (1 << bit) == 0), 0, 1, flags & 1],
                        2 => expected[reg] &= !(1 << bit),
                        _ => expected[reg] |= 1 << bit,
                    }
                    let [b, c] = cpu.bc.word.to_be_bytes();
                    let [d, e] = cpu.de.word.to_be_bytes();
                    let [h, l] = cpu.hl.word.to_be_bytes();
                    assert_eq!(
                        [b, c, d, e, h, l, ram[0x41f], cpu.af.bytes().a],
                        expected,
                        "CB {op:02x}"
                    );
                    assert_eq!(
                        [cpu.f_z, cpu.f_n, cpu.f_h, cpu.f_c],
                        expected_flags,
                        "CB {op:02x}"
                    );
                    let expected = if op & 7 != 6 {
                        8
                    } else if op >> 6 == 1 {
                        12
                    } else {
                        16
                    };
                    assert_eq!(cpu.cycles, expected, "CB {op:02x}");
                    assert_eq!(cpu.pc, 0x202);
                }
                // Cover all destinations used by the fixture, including stack,
                // high RAM, absolute, indirect and post-increment writes.
                for word in [
                    cpu.af.word,
                    cpu.bc.word,
                    cpu.de.word,
                    cpu.hl.word,
                    cpu.sp,
                    cpu.pc,
                    u16::from_be_bytes([cpu.f_z, cpu.f_n]),
                    u16::from_be_bytes([cpu.f_h, cpu.f_c]),
                    u16::from_be_bytes([cpu.ime, cpu.ime_pending]),
                    u16::from_be_bytes([cpu.halted, cpu.control.bytes.stopped]),
                    u16::from_be_bytes([cpu.halt_bug, cpu.stop_mode_active]),
                    cpu.cycles as u16,
                    cpu.div_counter,
                    u16::from_be_bytes([ram[0x181], ram[0x182]]),
                    u16::from_be_bytes([ram[0x281], ram[0x3fe]]),
                    u16::from_be_bytes([ram[0x41f], high[1]]),
                    u16::from_be_bytes([ram[0x57e], ram[0x57f]]),
                ] {
                    *hash = (*hash ^ u64::from(word)).wrapping_mul(0x100000001b3);
                }
            }
        }
    }
    // Recorded on the pre-refactor interpreter. Keep the pages separate.
    assert_eq!(fingerprints, [10626962176779664476, 6444234319679034373]);
    // Suppressing one increment makes LD B,d8 fetch its own opcode as data.
    let mut cpu: GBContext = core::mem::zeroed();
    cpu.rom = rom.as_mut_ptr();
    cpu.rom_size = rom.len();
    cpu.io = io.as_mut_ptr();
    cpu.config.model = GB_MODEL_DMG;
    cpu.control.bytes.single_step_mode = 1;
    cpu.halt_bug = 1;
    rom[0x200] = 0x06;
    gb_interpret(&raw mut cpu, 0x200);
    assert_eq!(
        (cpu.bc.bytes().b, cpu.pc, cpu.halt_bug, cpu.cycles),
        (6, 0x201, 0, 8)
    );
    // LDH A,(DIV) reads after eleven dots, before the last tick.
    rom[0x200..0x202].copy_from_slice(&[0xf0, 4]);
    for (counter, expected) in [(244, 0), (245, 1)] {
        cpu.div_counter = counter;
        cpu.last_sync_cycles = cpu.cycles;
        gb_interpret(&raw mut cpu, 0x200);
        assert_eq!(cpu.af.bytes().a, expected);
    }
    // A session can span multiple instructions and counter wrap. The taken
    // JR Z consumes the zero flag from ADD and hands control back immediately.
    cpu.control.bytes.single_step_mode = 0;
    cpu.cycles = u32::MAX - 7;
    cpu.last_sync_cycles = cpu.cycles;
    let before = cpu.total_interpreter_cycles;
    let count = cpu.total_interpreter_instructions;
    rom[0x200..0x208].copy_from_slice(&[0x3e, 0xff, 0xc6, 1, 0x28, 0xfe, 0x18, 0]);
    gb_interpret(&raw mut cpu, 0x200);
    assert_eq!((cpu.pc, cpu.cycles, cpu.af.bytes().a), (0x204, 20, 0));
    assert_eq!(cpu.total_interpreter_cycles - before, 28);
    assert_eq!(cpu.total_interpreter_instructions - count, 3);
}
