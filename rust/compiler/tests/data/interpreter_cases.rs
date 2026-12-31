// Run real single-step dispatch, including bus timing and session accounting.
// Each opcode starts with private memory and a fresh CPU.
pub unsafe fn check_interpreter() {
    let mut rom = [0u8; 32768];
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
                check_opcode((page, op), flags, hash, &mut rom, &mut io);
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
unsafe fn check_opcode(
    (page, op): (usize, u8),
    flags: u8,
    hash: &mut u64,
    rom: &mut [u8],
    io: &mut [u8],
) {
    let mut ram = [0u8; 8192];
    let mut high = [0u8; 127];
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
            check_alu(&cpu, op, initial, flags);
        }
        check_timing(&cpu, op, flags);
    } else {
        check_cb(&cpu, op, initial, flags, &ram);
    }
    hash_step(hash, &cpu, &ram, &high);
}
unsafe fn hash_step(hash: &mut u64, cpu: &GBContext, ram: &[u8], high: &[u8]) {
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
