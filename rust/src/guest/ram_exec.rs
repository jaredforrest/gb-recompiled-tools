// Execution from writable memory. Re-read the instruction on every visit.

unsafe extern "C" fn gbrt_condition_true(ctx: *const GBContext, condition: u8) -> bool {
    match condition as i32 {
        0x00 => return (*ctx).f_z == 0,
        0x01 => return (*ctx).f_z as i32 != 0,
        0x02 => return (*ctx).f_c == 0,
        0x03 => return (*ctx).f_c as i32 != 0,
        _ => return false,
    };
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_try_execute_highmem_stub(ctx: *mut GBContext, addr: u16) -> u8 {
    if ctx.is_null() {
        return 0;
    }
    if (*ctx).dma.active != 0 {
        return 0;
    }
    if (addr as i32) < 0xff00 || addr as i32 >= 0xff80 {
        return 0;
    }
    let opcode: u8 = gb_read8(ctx, addr);
    match opcode as i32 {
        0x00 => {
            (*ctx).pc = (addr as i32 + 1) as u16;
            gb_tick(ctx, 4);
            return 1;
        }
        0x18 => {
            let offset: i8 = gb_read8(ctx, (addr as i32 + 1) as u16) as i8;
            (*ctx).pc = (addr as i32 + 2 + offset as i32) as u16;
            gb_tick(ctx, 12);
            return 1;
        }
        0x20 | 0x28 | 0x30 | 0x38 => {
            static mut conditions: [u8; 4] = [0, 1, 2, 3];
            let condition: u8 = conditions[(opcode as i32 - 0x20 >> 3) as usize];
            let offset: i8 = gb_read8(ctx, (addr as i32 + 1) as u16) as i8;
            if gbrt_condition_true(ctx, condition) {
                (*ctx).pc = (addr as i32 + 2 + offset as i32) as u16;
                gb_tick(ctx, 12);
            } else {
                (*ctx).pc = (addr as i32 + 2) as u16;
                gb_tick(ctx, 8);
            }
            return 1;
        }
        0xc0 | 0xc8 | 0xd0 | 0xd8 => {
            static mut conditions_0: [u8; 4] = [0, 1, 2, 3];
            let condition: u8 = conditions_0[(opcode as i32 - 0xc0 >> 3) as usize];
            if gbrt_condition_true(ctx, condition) {
                gbrt_timed_ret_cc(ctx);
            } else {
                gbrt_timed_jump(ctx, (addr as i32 + 1) as u16, 8);
            }
            return 1;
        }
        0xc2 | 0xca | 0xd2 | 0xda => {
            static mut conditions_1: [u8; 4] = [0, 1, 2, 3];
            let condition: u8 = conditions_1[(opcode as i32 - 0xc2 >> 3) as usize];
            let target: u16 = (gb_read8(ctx, (addr as i32 + 1) as u16) as i32
                | (gb_read8(ctx, (addr as i32 + 2) as u16) as i32) << 8)
                as u16;
            if gbrt_condition_true(ctx, condition) {
                gbrt_timed_jump(ctx, target, 16);
            } else {
                gbrt_timed_jump(ctx, (addr as i32 + 3) as u16, 12);
            }
            return 1;
        }
        0xc3 => {
            let target: u16 = (gb_read8(ctx, (addr as i32 + 1) as u16) as i32
                | (gb_read8(ctx, (addr as i32 + 2) as u16) as i32) << 8)
                as u16;
            gbrt_timed_jump(ctx, target, 16);
            return 1;
        }
        0xc4 | 0xcc | 0xd4 | 0xdc => {
            static mut conditions_2: [u8; 4] = [0, 1, 2, 3];
            let condition: u8 = conditions_2[(opcode as i32 - 0xc4 >> 3) as usize];
            let target: u16 = (gb_read8(ctx, (addr as i32 + 1) as u16) as i32
                | (gb_read8(ctx, (addr as i32 + 2) as u16) as i32) << 8)
                as u16;
            if gbrt_condition_true(ctx, condition) {
                gbrt_timed_call(ctx, target, (addr as i32 + 3) as u16);
            } else {
                gbrt_timed_jump(ctx, (addr as i32 + 3) as u16, 12);
            }
            return 1;
        }
        0xc7 | 0xcf | 0xd7 | 0xdf | 0xe7 | 0xef | 0xf7 | 0xff => {
            gbrt_timed_rst(ctx, (opcode as i32 & 0x38) as u8, (addr as i32 + 1) as u16);
            return 1;
        }
        0xc9 => {
            gbrt_timed_ret(ctx);
            return 1;
        }
        0xcd => {
            let target: u16 = (gb_read8(ctx, (addr as i32 + 1) as u16) as i32
                | (gb_read8(ctx, (addr as i32 + 2) as u16) as i32) << 8)
                as u16;
            gbrt_timed_call(ctx, target, (addr as i32 + 3) as u16);
            return 1;
        }
        0xd9 => {
            gbrt_timed_reti(ctx);
            return 1;
        }
        0xe9 => {
            gbrt_timed_jump(ctx, (*ctx).hl.word, 4);
            return 1;
        }
        0xf3 => {
            (*ctx).ime = 0;
            (*ctx).pc = (addr as i32 + 1) as u16;
            gb_tick(ctx, 4);
            return 1;
        }
        0xfb => {
            (*ctx).ime = 1;
            (*ctx).pc = (addr as i32 + 1) as u16;
            gb_tick(ctx, 4);
            return 1;
        }
        _ => return 0,
    };
}
unsafe extern "C" fn gbrt_match_hram_bytes(
    ctx: *mut GBContext,
    addr: u16,
    pattern: *const u8,
    pattern_len: size_t,
) -> u8 {
    if ctx.is_null() || pattern.is_null() || pattern_len == 0 {
        return 0;
    }
    if (addr as i32) < 0xff80 || addr as i32 > 0xfffe {
        return 0;
    }
    let end_addr: u32 = (addr as u32)
        .wrapping_add(pattern_len as u32)
        .wrapping_sub(1);
    if end_addr > 0xfffe {
        return 0;
    }
    let mut i: size_t = 0;
    while i < pattern_len {
        if gb_read8(ctx, (addr as i32 + i as u16 as i32) as u16) as i32
            != *pattern.offset(i as isize) as i32
        {
            return 0;
        }
        i = i.wrapping_add(1);
    }
    return 1;
}
unsafe extern "C" fn gbrt_execute_oam_dma_wait_loop(
    ctx: *mut GBContext,
    addr: u16,
    start_dma: u8,
    initialize_counter: u8,
) -> u8 {
    let mut cycles: u32 = 0;
    (*ctx).pc = addr;
    if start_dma != 0 {
        gbrt_timed_bus_write8(ctx, 0xff46, (*ctx).af.bytes().a, 11);
        (*ctx).pc = (addr as i32 + 2) as u16;
    }
    if initialize_counter != 0 {
        (*ctx).af.bytes_mut().a = 0x28;
        (*ctx).pc = ((*ctx).pc as i32 + 2) as u16;
        cycles = cycles.wrapping_add(8);
    }
    let iterations: u32 = (if (*ctx).af.bytes().a as i32 != 0 {
        (*ctx).af.bytes().a as i32
    } else {
        256
    }) as u32;
    cycles = (cycles as u32).wrapping_add(16u32.wrapping_mul(iterations).wrapping_sub(4)) as u32;
    (*ctx).af.bytes_mut().a = gb_dec8(ctx, 1);
    (*ctx).pc = ((*ctx).pc as i32 + 3) as u16;
    gb_tick(ctx, cycles);
    if (*ctx).control.bytes.stopped != 0 {
        return 1;
    }
    gbrt_timed_ret(ctx);
    return 1;
}
#[no_mangle]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
pub unsafe extern "C" fn gbrt_try_execute_hram_stub(ctx: *mut GBContext, addr: u16) -> u8 {
    if !ctx.is_null() && (addr as i32) < 0x8000 {
        if s3_cpu.dispatch == ctx && s3_cpu.owner.is_null() {
            s3_enter(ctx);
        }
        return 0;
    }
    if !ctx.is_null() {
        s3_leave(ctx);
    }
    static mut dma_wait_full: [u8; 8] = [0xe0, 0x46, 0x3e, 0x28, 0x3d, 0x20, 0xfd, 0xc9];
    static mut dma_wait_delay: [u8; 6] = [0x3e, 0x28, 0x3d, 0x20, 0xfd, 0xc9];
    static mut dma_wait_loop: [u8; 4] = [0x3d, 0x20, 0xfd, 0xc9];
    if ctx.is_null() {
        return 0;
    }
    if gbrt_match_hram_bytes(
        ctx,
        addr,
        &raw const dma_wait_full as *const u8,
        ::core::mem::size_of::<[u8; 8]>() as size_t,
    ) != 0
    {
        return gbrt_execute_oam_dma_wait_loop(ctx, addr, 1, 1);
    }
    if gbrt_match_hram_bytes(
        ctx,
        addr,
        &raw const dma_wait_delay as *const u8,
        ::core::mem::size_of::<[u8; 6]>() as size_t,
    ) != 0
    {
        return gbrt_execute_oam_dma_wait_loop(ctx, addr, 0, 1);
    }
    if gbrt_match_hram_bytes(
        ctx,
        addr,
        &raw const dma_wait_loop as *const u8,
        ::core::mem::size_of::<[u8; 4]>() as size_t,
    ) != 0
    {
        return gbrt_execute_oam_dma_wait_loop(ctx, addr, 0, 0);
    }
    return 0;
}
unsafe extern "C" fn gbrt_stub_final_read8(ctx: *mut GBContext, addr: u16, cycles: u8) -> u8 {
    return gbrt_timed_bus_read8(ctx, addr, (cycles as u32).wrapping_sub(1) as u8);
}
unsafe extern "C" fn gbrt_stub_final_write8(ctx: *mut GBContext, addr: u16, value: u8, cycles: u8) {
    gbrt_timed_bus_write8(ctx, addr, value, (cycles as u32).wrapping_sub(1) as u8);
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_try_execute_ram_stub(ctx: *mut GBContext, addr: u16) -> u8 {
    if ctx.is_null() {
        return 0;
    }
    let in_wram: bool = addr as i32 >= 0xc000 && (addr as i32) < 0xfe00;
    let in_hram: bool = addr as i32 >= 0xff80 && addr as i32 <= 0xfffe;
    if !in_wram && !in_hram {
        return 0;
    }
    if (*ctx).dma.active as i32 != 0 && !in_hram {
        return 0;
    }
    let opcode: u8 = gb_read8(ctx, addr);
    // Keep one direct opcode match. The final tick follows the PC update.
    macro_rules! advance {
        ($len:literal, $ticks:literal) => {{
            (*ctx).pc = addr.wrapping_add($len);
            gb_tick(ctx, $ticks);
            return 1;
        }};
    }
    match opcode as i32 {
        0x00 => {
            advance!(1, 4);
        }
        0x40 => {
            (*ctx).pc = (addr as i32 + 1) as u16;
            gb_tick(ctx, 4);
            if gbrt_test_breakpoint_enabled {
                (*ctx).control.bytes.stopped = 1;
            }
            return 1;
        }
        0x04 => {
            (*ctx).bc.bytes_mut().b = gb_inc8(ctx, (*ctx).bc.bytes().b);
            advance!(1, 4);
        }
        0x05 => {
            (*ctx).bc.bytes_mut().b = gb_dec8(ctx, (*ctx).bc.bytes().b);
            advance!(1, 4);
        }
        0x0c => {
            (*ctx).bc.bytes_mut().c = gb_inc8(ctx, (*ctx).bc.bytes().c);
            advance!(1, 4);
        }
        0x0d => {
            (*ctx).bc.bytes_mut().c = gb_dec8(ctx, (*ctx).bc.bytes().c);
            advance!(1, 4);
        }
        0x14 => {
            (*ctx).de.bytes_mut().d = gb_inc8(ctx, (*ctx).de.bytes().d);
            advance!(1, 4);
        }
        0x15 => {
            (*ctx).de.bytes_mut().d = gb_dec8(ctx, (*ctx).de.bytes().d);
            advance!(1, 4);
        }
        0x1c => {
            (*ctx).de.bytes_mut().e = gb_inc8(ctx, (*ctx).de.bytes().e);
            advance!(1, 4);
        }
        0x1d => {
            (*ctx).de.bytes_mut().e = gb_dec8(ctx, (*ctx).de.bytes().e);
            advance!(1, 4);
        }
        0x24 => {
            (*ctx).hl.bytes_mut().h = gb_inc8(ctx, (*ctx).hl.bytes().h);
            advance!(1, 4);
        }
        0x25 => {
            (*ctx).hl.bytes_mut().h = gb_dec8(ctx, (*ctx).hl.bytes().h);
            advance!(1, 4);
        }
        0x2c => {
            (*ctx).hl.bytes_mut().l = gb_inc8(ctx, (*ctx).hl.bytes().l);
            advance!(1, 4);
        }
        0x2d => {
            (*ctx).hl.bytes_mut().l = gb_dec8(ctx, (*ctx).hl.bytes().l);
            advance!(1, 4);
        }
        0x3c => {
            (*ctx).af.bytes_mut().a = gb_inc8(ctx, (*ctx).af.bytes().a);
            advance!(1, 4);
        }
        0x3d => {
            (*ctx).af.bytes_mut().a = gb_dec8(ctx, (*ctx).af.bytes().a);
            advance!(1, 4);
        }
        0x06 => {
            if addr as i32 == 0xffff {
                return 0;
            }
            (*ctx).bc.bytes_mut().b = gb_read8(ctx, (addr as i32 + 1) as u16);
            advance!(2, 8);
        }
        0x0e => {
            if addr as i32 == 0xffff {
                return 0;
            }
            (*ctx).bc.bytes_mut().c = gb_read8(ctx, (addr as i32 + 1) as u16);
            advance!(2, 8);
        }
        0x16 => {
            if addr as i32 == 0xffff {
                return 0;
            }
            (*ctx).de.bytes_mut().d = gb_read8(ctx, (addr as i32 + 1) as u16);
            advance!(2, 8);
        }
        0x1e => {
            if addr as i32 == 0xffff {
                return 0;
            }
            (*ctx).de.bytes_mut().e = gb_read8(ctx, (addr as i32 + 1) as u16);
            advance!(2, 8);
        }
        0x26 => {
            if addr as i32 == 0xffff {
                return 0;
            }
            (*ctx).hl.bytes_mut().h = gb_read8(ctx, (addr as i32 + 1) as u16);
            advance!(2, 8);
        }
        0x2e => {
            if addr as i32 == 0xffff {
                return 0;
            }
            (*ctx).hl.bytes_mut().l = gb_read8(ctx, (addr as i32 + 1) as u16);
            advance!(2, 8);
        }
        0x3e => {
            if addr as i32 == 0xffff {
                return 0;
            }
            (*ctx).af.bytes_mut().a = gb_read8(ctx, (addr as i32 + 1) as u16);
            advance!(2, 8);
        }
        0x18 => {
            if addr as i32 == 0xffff {
                return 0;
            }
            let offset: i8 = gb_read8(ctx, (addr as i32 + 1) as u16) as i8;
            (*ctx).pc = (addr as i32 + 2 + offset as i32) as u16;
            gb_tick(ctx, 12);
            return 1;
        }
        0x20 | 0x28 | 0x30 | 0x38 => {
            if addr as i32 == 0xffff {
                return 0;
            }
            let offset: i8 = gb_read8(ctx, (addr as i32 + 1) as u16) as i8;
            let taken: bool = gbrt_condition_true(ctx, (opcode as i32 >> 3 & 0x3) as u8);
            (*ctx).pc = (if taken as i32 != 0 {
                (addr as i32 + 2 + offset as i32) as u16 as i32
            } else {
                (addr as i32 + 2) as u16 as i32
            }) as u16;
            gb_tick(ctx, (if taken as i32 != 0 { 12 } else { 8 }) as u32);
            return 1;
        }
        0x22 => {
            gbrt_timed_hl_write_auto(ctx, (*ctx).af.bytes().a, 1);
            (*ctx).pc = (addr as i32 + 1) as u16;
            return 1;
        }
        0x2a => {
            (*ctx).af.bytes_mut().a = gbrt_timed_hl_read_auto(ctx, 1);
            (*ctx).pc = (addr as i32 + 1) as u16;
            return 1;
        }
        0x32 => {
            gbrt_timed_hl_write_auto(ctx, (*ctx).af.bytes().a, -(1) as i8);
            (*ctx).pc = (addr as i32 + 1) as u16;
            return 1;
        }
        0x3a => {
            (*ctx).af.bytes_mut().a = gbrt_timed_hl_read_auto(ctx, -(1) as i8);
            (*ctx).pc = (addr as i32 + 1) as u16;
            return 1;
        }
        0x77 => {
            gbrt_stub_final_write8(ctx, (*ctx).hl.word, (*ctx).af.bytes().a, 8);
            (*ctx).pc = (addr as i32 + 1) as u16;
            return 1;
        }
        0x7e => {
            (*ctx).af.bytes_mut().a = gbrt_stub_final_read8(ctx, (*ctx).hl.word, 8);
            (*ctx).pc = (addr as i32 + 1) as u16;
            return 1;
        }
        0xaf => {
            gb_xor8(ctx, (*ctx).af.bytes().a);
            advance!(1, 4);
        }
        0xc3 => {
            if addr as i32 == 0xffff {
                return 0;
            }
            let target: u16 = gb_read16(ctx, (addr as i32 + 1) as u16);
            gbrt_timed_jump(ctx, target, 16);
            return 1;
        }
        0xc9 => {
            gbrt_timed_ret(ctx);
            return 1;
        }
        0xc0 | 0xc8 | 0xd0 | 0xd8 => {
            let taken: bool = gbrt_condition_true(ctx, (opcode as i32 >> 3 & 0x3) as u8);
            if taken {
                gbrt_timed_ret_cc(ctx);
            } else {
                gbrt_timed_jump(ctx, (addr as i32 + 1) as u16, 8);
            }
            return 1;
        }
        0xc2 | 0xca | 0xd2 | 0xda => {
            if addr as i32 >= 0xfffe {
                return 0;
            }
            let target: u16 = gb_read16(ctx, (addr as i32 + 1) as u16);
            let taken: bool = gbrt_condition_true(ctx, (opcode as i32 >> 3 & 0x3) as u8);
            gbrt_timed_jump(
                ctx,
                (if taken as i32 != 0 {
                    target as i32
                } else {
                    (addr as i32 + 3) as u16 as i32
                }) as u16,
                (if taken as i32 != 0 { 16 } else { 12 }) as u8,
            );
            return 1;
        }
        0xcd => {
            if addr as i32 >= 0xfffd {
                return 0;
            }
            let target: u16 = gb_read16(ctx, (addr as i32 + 1) as u16);
            gbrt_timed_call(ctx, target, (addr as i32 + 3) as u16);
            return 1;
        }
        0xc4 | 0xcc | 0xd4 | 0xdc => {
            if addr as i32 >= 0xfffd {
                return 0;
            }
            let target: u16 = gb_read16(ctx, (addr as i32 + 1) as u16);
            let taken: bool = gbrt_condition_true(ctx, (opcode as i32 >> 3 & 0x3) as u8);
            if taken {
                gbrt_timed_call(ctx, target, (addr as i32 + 3) as u16);
            } else {
                gbrt_timed_jump(ctx, (addr as i32 + 3) as u16, 12);
            }
            return 1;
        }
        0xd9 => {
            gbrt_timed_reti(ctx);
            return 1;
        }
        0xe0 => {
            if addr as i32 == 0xffff {
                return 0;
            }
            let offset: u8 = gb_read8(ctx, (addr as i32 + 1) as u16);
            gbrt_stub_final_write8(
                ctx,
                0xff00u32.wrapping_add(offset as u32) as u16,
                (*ctx).af.bytes().a,
                12,
            );
            (*ctx).pc = (addr as i32 + 2) as u16;
            return 1;
        }
        0xe2 => {
            gbrt_stub_final_write8(
                ctx,
                0xff00u32.wrapping_add((*ctx).bc.bytes().c as u32) as u16,
                (*ctx).af.bytes().a,
                8,
            );
            (*ctx).pc = (addr as i32 + 1) as u16;
            return 1;
        }
        0xe6 => {
            if addr as i32 == 0xffff {
                return 0;
            }
            gb_and8(ctx, gb_read8(ctx, (addr as i32 + 1) as u16));
            advance!(2, 8);
        }
        0xe8 => {
            if addr as i32 == 0xffff {
                return 0;
            }
            (*ctx).pc = (addr as i32 + 2) as u16;
            gbrt_timed_add_sp(ctx, (addr as i32 + 1) as u16);
            return 1;
        }
        0xe9 => {
            gbrt_timed_jump(ctx, (*ctx).hl.word, 4);
            return 1;
        }
        0xea => {
            if addr as i32 >= 0xfffe {
                return 0;
            }
            let target: u16 = gb_read16(ctx, (addr as i32 + 1) as u16);
            gbrt_stub_final_write8(ctx, target, (*ctx).af.bytes().a, 16);
            (*ctx).pc = (addr as i32 + 3) as u16;
            return 1;
        }
        0xee => {
            if addr as i32 == 0xffff {
                return 0;
            }
            gb_xor8(ctx, gb_read8(ctx, (addr as i32 + 1) as u16));
            advance!(2, 8);
        }
        0xf0 => {
            if addr as i32 == 0xffff {
                return 0;
            }
            let offset: u8 = gb_read8(ctx, (addr as i32 + 1) as u16);
            (*ctx).af.bytes_mut().a =
                gbrt_stub_final_read8(ctx, 0xff00u32.wrapping_add(offset as u32) as u16, 12);
            (*ctx).pc = (addr as i32 + 2) as u16;
            return 1;
        }
        0xf2 => {
            (*ctx).af.bytes_mut().a = gbrt_stub_final_read8(
                ctx,
                0xff00u32.wrapping_add((*ctx).bc.bytes().c as u32) as u16,
                8,
            );
            (*ctx).pc = (addr as i32 + 1) as u16;
            return 1;
        }
        0xf6 => {
            if addr as i32 == 0xffff {
                return 0;
            }
            gb_or8(ctx, gb_read8(ctx, (addr as i32 + 1) as u16));
            advance!(2, 8);
        }
        0xf8 => {
            if addr as i32 == 0xffff {
                return 0;
            }
            (*ctx).pc = (addr as i32 + 2) as u16;
            gbrt_timed_ld_hl_sp_n(ctx, (addr as i32 + 1) as u16);
            return 1;
        }
        0xfa => {
            if addr as i32 >= 0xfffe {
                return 0;
            }
            let target: u16 = gb_read16(ctx, (addr as i32 + 1) as u16);
            (*ctx).af.bytes_mut().a = gbrt_stub_final_read8(ctx, target, 16);
            (*ctx).pc = (addr as i32 + 3) as u16;
            return 1;
        }
        0xfe => {
            if addr as i32 == 0xffff {
                return 0;
            }
            gb_cp8(ctx, gb_read8(ctx, (addr as i32 + 1) as u16));
            advance!(2, 8);
        }
        _ => return 0,
    };
}
