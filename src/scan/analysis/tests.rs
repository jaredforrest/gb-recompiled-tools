use super::*;

#[test]
fn preserve_physical_banks_and_reject_straddling_sites() {
    let mut rom = vec![0; 512 * PAGE];
    let last = rom.len() - 2;
    rom[last] = 0xcb;
    assert_eq!(index(&rom, 511, 32766), Some(last));
    assert_eq!(index(&rom[..last - 2], 511, 32766), None);
    rom[last] = 0xc3;
    assert_eq!(index(&rom, 511, 32766), None);
    assert_eq!(index(&rom, 0, 0x8000), None);
}

// Captured from the reference decoder at 9150f87, in opcode-major order.
#[test]
fn all_opcode_operand_pairs() {
    let mut digest = crc32fast::Hasher::new();
    for op in 0..=255 {
        let kind = control(op);
        for operand in 0..=255 {
            let (cycles, branch) = timing(op, operand);
            digest.update(&[
                length(op) as u8,
                cycles,
                branch,
                u8::from(kind == Some("call")),
                u8::from(kind == Some("return")),
                u8::from(matches!(kind, Some("branch" | "indirect"))),
            ]);
        }
    }
    assert_eq!(digest.finalize(), 0x4870_6861);
}
