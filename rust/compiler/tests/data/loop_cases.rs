// Run complete taken iterations as ordinary instructions and as one native batch.
// The expected T cycles are fixed independently of both implementations.
pub unsafe fn check_loops() {
    check_row_loops();
    check_repeat_window();
    check_ly_loops();
    let loops: &[(&[u8], u32)] = &[
        (&[0x2a, 0x12, 0x13, 0x0d, 0x20, 0xfa], 40),
        (&[0x2a, 0x12, 0x13, 0x0b, 0x79, 0xb0, 0x20, 0xf8], 52),
        (&[0x22, 0x0d, 0x20, 0xfc], 24),
        (&[0x2a, 0xfe, 0xff, 0x20, 0xfb], 28),
        (&[0x1a, 0x13, 0x22, 0x0d, 0x20, 0xfa], 40),
        (&[0xaf, 0x22, 0x0b, 0x78, 0xb1, 0x20, 0xf9], 40),
        (&[0xbd, 0xc8, 0x70, 0x19, 0x18, 0xfa], 40),
        (&[0x2a, 0xfe, 0xff, 0x28, 0x04, 0xb8, 0x2a, 0x20, 0xf7], 48),
        (
            &[
                0xc5, 0x1a, 0x22, 0x13, 0x1a, 0x77, 0x13, 1, 4, 0, 9, 0xc1, 0x0d, 0x20, 0xf1,
            ],
            112,
        ),
        (
            &[
                0x1a, 0x1b, 0x32, 0x0a, 0x0b, 0x32, 0x1a, 0x1b, 0x32, 0x0a, 0x0b, 0x32, 0xf0, 0x82,
                0x3d, 0xe0, 0x82, 0x20, 0xed,
            ],
            136,
        ),
        (&[0x70, 0x19, 0xbd, 0x20, 0xfb], 32),
    ];
    let mut rom = vec![0u8; 1 << 20];
    rom[0x147] = 0x13;
    for (id, &(body, period)) in loops.iter().enumerate() {
        rom[0x200..0x200 + body.len()].copy_from_slice(body);
        for count in [0u8, 1, 2, 16, 17, 255] {
            for gap in [0, 1, 2, 127] {
                for budget in [period, period + 1, 2 * period, 4 * period + 1] {
                    check_loop_budget(&mut rom, id, count, gap, (budget, period));
                }
            }
        }
    }
}
unsafe fn check_loop_budget(
    rom: &mut [u8],
    id: usize,
    count: u8,
    gap: u16,
    (budget, period): (u32, u32),
) {
    let steps = ((budget - 1) / period).min(u32::from(count.saturating_sub(1)));
    let iterations = if matches!(id, 3 | 6 | 7 | 10) || count == 0 && matches!(id, 2 | 8) {
        (budget - 1) / period
    } else {
        steps
    };
    let mut run = |fast: bool| {
        let mut c: GBContext = core::mem::zeroed();
        let ctx = &raw mut c;
        let mut ram = [0u8; 8192];
        for (i, x) in ram.iter_mut().enumerate() {
            *x = (i % 121) as u8;
        }
        let mut high = [0u8; 127];
        let mut io = [0u8; 129];
        c.rom = rom.as_mut_ptr();
        c.rom_size = rom.len();
        c.mbc_type = 0x13;
        c.io = io.as_mut_ptr();
        c.wram = ram.as_mut_ptr();
        c.hram = high.as_mut_ptr();
        prepare_loop(ctx, id, gap, count);
        if fast {
            run_native_loop(ctx, id, budget, period * iterations);
        } else {
            run_scalar_loop(ctx, id, iterations, period);
        }
        (
            [c.af.word, c.bc.word, c.de.word, c.hl.word, c.sp, c.pc],
            [c.f_z, c.f_n, c.f_h, c.f_c],
            ram,
            high,
        )
    };
    let slow = run(false);
    let fast = run(true);
    assert_eq!(
        slow.0, fast.0,
        "registers loop {id}, count {count}, gap {gap}"
    );
    assert_eq!(slow.1, fast.1, "flags loop {id}");
    assert!(
        slow.2 == fast.2 && slow.3 == fast.3,
        "memory loop {id}, gap {gap}"
    );
}
unsafe fn run_native_loop(ctx: *mut GBContext, id: usize, budget: u32, expected: u32) {
    s3_cpu.owner = ctx;
    s3_cpu.span = budget;
    (*ctx).safe_ticks = budget;
    match id {
        0 => gb_loop_copy8(ctx),
        1 => gb_loop_copy16(ctx),
        2 => bulk_fill(ctx),
        3 => bulk_find(ctx, 255),
        4 => global_transfer(ctx, 0, 0),
        5 => global_transfer(ctx, 1, 0),
        6 => gb_loop_stride(ctx),
        7 => s3_scan_pairs(ctx),
        8 => bulk_strided(ctx, 2, 4),
        9 => global_transfer(ctx, 2, 2),
        10 => gb_loop_stride_compare(ctx),
        _ => unreachable!(),
    }
    assert_eq!(budget - (*ctx).safe_ticks, expected, "native loop {id}");
    s3_cpu.owner = core::ptr::null_mut();
    s3_cpu.span = 0;
}
unsafe fn run_scalar_loop(ctx: *mut GBContext, id: usize, iterations: u32, period: u32) {
    for _ in 0..iterations {
        for _ in 0..20 {
            gb_debug_step(ctx, GB_EXECUTION_INTERPRETER);
            if (*ctx).pc == 0x200 {
                break;
            }
        }
        assert_eq!((*ctx).pc, 0x200);
    }
    assert_eq!((*ctx).cycles, period * iterations, "scalar loop {id}");
}
unsafe fn prepare_loop(ctx: *mut GBContext, id: usize, gap: u16, count: u8) {
    (*ctx).wram_bank = 1;
    (*ctx).config.model = GB_MODEL_DMG;
    (*ctx).pc = 0x200;
    (*ctx).sp = 0xdffe;
    (*ctx).af.bytes_mut().a = 0xde;
    (*ctx).hl.word = 0xc200;
    (*ctx).de.word = 0xc200 + gap;
    (*ctx).bc.word = 0x9200 | u16::from(count);
    if id == 1 || id == 5 {
        (*ctx).bc.word = u16::from(count);
    }
    if id == 10 {
        (*ctx).de.word = gap;
    }
    if id == 6 {
        (*ctx).de.word = 0x101;
    }
    if id == 9 {
        (*ctx).bc.word = 0xc400;
        *(*ctx).hram.add(2) = count;
    }
    (*ctx).f_c = 1;
}
