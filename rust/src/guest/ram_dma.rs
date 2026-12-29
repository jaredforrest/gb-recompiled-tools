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
