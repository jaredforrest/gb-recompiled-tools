// POP DE, store E and D through HL, advance to the next row, DEC B, JR NZ.
// Include carry into H, the final untaken branch, and rejected page crossings.
unsafe fn check_row_loops() {
    for copies in [1u32, 2] {
        for adjust in [0u32, 1, 32, 255] {
            for low in [0u16, 0x7f, 0xfc, 0xfe, 0xff] {
                for rows in [1u8, 2, 16] {
                    check_row(copies, adjust, low, rows);
                }
            }
        }
    }
}
fn row_program(copies: u32, adjust: u32) -> Vec<u8> {
    let mut code = vec![0xd1];
    for op in [0x73, 0x72] {
        for _ in 0..copies {
            code.extend([op, 0x2c]);
        }
    }
    code.pop();
    if adjust == 0 {
        code.push(0x23);
    } else {
        code.extend([0x3e, adjust as u8, 0x85, 0x6f, 0x30, 1, 0x24]);
    }
    code.extend([5, 0x20]);
    code.push(0u8.wrapping_sub(code.len() as u8 + 1));
    code
}
unsafe fn check_row(copies: u32, adjust: u32, low: u16, rows: u8) {
    let width = 2 * copies;
    let fits = u32::from(low) + width <= 256;
    let mut rom = [0u8; 32768];
    let code = row_program(copies, adjust);
    rom[0x200..0x200 + code.len()].copy_from_slice(&code);
    let cost =
        12 + width * 12 - 4 + if adjust == 0 { 8 } else { 28 } + 4 + if rows == 1 { 8 } else { 12 };
    let mut run = |fast: bool| {
        let mut c: GBContext = core::mem::zeroed();
        let ctx = &raw mut c;
        let mut ram = [0u8; 8192];
        let mut video = [0u8; 8192];
        let mut io = [0u8; 129];
        ram[..2].copy_from_slice(&[0xa5, 0x71]);
        c.rom = rom.as_mut_ptr();
        c.rom_size = rom.len();
        c.wram = ram.as_mut_ptr();
        c.vram = video.as_mut_ptr();
        c.io = io.as_mut_ptr();
        c.config.model = GB_MODEL_DMG;
        c.wram_bank = 1;
        c.pc = 0x200;
        c.sp = 0xc000;
        c.hl.word = 0x8000 + low;
        c.bc.bytes_mut().b = rows;
        c.f_c = 1;
        if fast {
            let plan = RowPlan {
                cost,
                copies,
                adjust,
                len: code.len(),
            };
            run_native_row(ctx, plan, fits, rows);
        } else if fits {
            run_scalar_row(ctx, cost, code.len());
        }
        (
            [c.af.word, c.bc.word, c.de.word, c.hl.word, c.sp, c.pc],
            [c.f_z, c.f_n, c.f_h, c.f_c],
            video,
        )
    };
    let expected = run(false);
    let actual = run(true);
    assert_eq!(expected.0, actual.0, "row registers {adjust} {low}");
    assert_eq!(expected.1, actual.1, "row flags {adjust} {low}");
    assert!(expected.2 == actual.2);
}
struct RowPlan {
    cost: u32,
    copies: u32,
    adjust: u32,
    len: usize,
}
unsafe fn run_native_row(ctx: *mut GBContext, plan: RowPlan, fits: bool, rows: u8) {
    let RowPlan {
        cost,
        copies,
        adjust,
        len,
    } = plan;
    s3_cpu.owner = ctx;
    s3_cpu.vram_safe = true;
    (*ctx).safe_ticks = cost + 1;
    s3_cpu.span = (*ctx).safe_ticks;
    let exited = sys_rows(ctx, 1, copies, adjust);
    assert_eq!(exited, i32::from(fits && rows == 1));
    assert_eq!((*ctx).safe_ticks, if fits { 1 } else { cost + 1 });
    if exited != 0 {
        (*ctx).pc += len as u16;
    }
    s3_cpu.owner = core::ptr::null_mut();
    s3_cpu.vram_safe = false;
    s3_cpu.span = 0;
}
unsafe fn run_scalar_row(ctx: *mut GBContext, cost: u32, len: usize) {
    for _ in 0..20 {
        gb_debug_step(ctx, GB_EXECUTION_INTERPRETER);
        if (*ctx).pc == 0x200 || (*ctx).pc == 0x200 + len as u16 {
            break;
        }
    }
    assert_eq!((*ctx).cycles, cost);
}
