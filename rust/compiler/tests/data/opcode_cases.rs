unsafe fn check_alu(cpu: &GBContext, op: u8, initial: u8, flags: u8) {
    let rhs = [0xc2, 0x81, 0xc3, 0xfe, 0xc4, 0x1f, initial, initial][usize::from(op & 7)];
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
unsafe fn check_timing(cpu: &GBContext, op: u8, flags: u8) {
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
unsafe fn check_cb(cpu: &GBContext, op: u8, initial: u8, flags: u8, ram: &[u8]) {
    // Check the CB operation independently of the decoder.
    let src = [0xc2, 0x81, 0xc3, 0xfe, 0xc4, 0x1f, initial, initial];
    let mut expected = src;
    let reg = usize::from(op & 7);
    let x = src[reg];
    let bit = (op >> 3) & 7;
    let mut expected_flags = [flags >> 3, (flags >> 2) & 1, (flags >> 1) & 1, flags & 1];
    match op >> 6 {
        0 => {
            let (result, carry) = cb_rotate(bit, x, flags);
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
fn cb_rotate(bit: u8, x: u8, flags: u8) -> (u8, u8) {
    match bit {
        0 => (x.rotate_left(1), x >> 7),
        1 => (x.rotate_right(1), x & 1),
        2 => ((x << 1) | (flags & 1), x >> 7),
        3 => ((x >> 1) | ((flags & 1) << 7), x & 1),
        4 => (x << 1, x >> 7),
        5 => ((x >> 1) | (x & 128), x & 1),
        6 => (x.rotate_left(4), 0),
        _ => (x >> 1, x & 1),
    }
}
