// CPU access restrictions use the mode visible to the bus.

unsafe extern "C" fn gb_ppu_blocks_cpu_oam_read(ctx: *const GBContext) -> bool {
    let ppu: *const GBPPU = if !ctx.is_null() {
        (*ctx).ppu as *const GBPPU
    } else {
        ::core::ptr::null::<GBPPU>()
    };
    if ppu.is_null() {
        let stat_mode: u8 = (if !ctx.is_null() {
            *(*ctx).io.add(0x41) as u32 & 3
        } else {
            0
        }) as u8;
        return stat_mode as i32 == PPU_MODE_OAM as i32 || stat_mode as i32 == PPU_MODE_DRAW as i32;
    }
    return (*ppu).mode as u32 == PPU_MODE_OAM as i32 as u32
        || (*ppu).visible_mode as i32 == PPU_MODE_OAM as i32
        || (*ppu).visible_mode as i32 == PPU_MODE_DRAW as i32;
}
unsafe extern "C" fn gb_ppu_blocks_cpu_oam_write(ctx: *const GBContext) -> bool {
    let ppu: *const GBPPU = if !ctx.is_null() {
        (*ctx).ppu as *const GBPPU
    } else {
        ::core::ptr::null::<GBPPU>()
    };
    if ppu.is_null() {
        let stat_mode: u8 = (if !ctx.is_null() {
            *(*ctx).io.add(0x41) as u32 & 3
        } else {
            0
        }) as u8;
        return stat_mode as i32 == PPU_MODE_OAM as i32 || stat_mode as i32 == PPU_MODE_DRAW as i32;
    }
    return (*ppu).visible_mode as i32 == PPU_MODE_DRAW as i32
        || (*ppu).visible_mode as i32 == PPU_MODE_OAM as i32
            && (*ppu).mode as u32 == PPU_MODE_OAM as i32 as u32;
}
unsafe extern "C" fn gb_ppu_blocks_cpu_vram_read(ctx: *const GBContext) -> bool {
    let ppu: *const GBPPU = if !ctx.is_null() {
        (*ctx).ppu as *const GBPPU
    } else {
        ::core::ptr::null::<GBPPU>()
    };
    if ppu.is_null() {
        return !ctx.is_null() && *(*ctx).io.add(0x41) as u32 & 3 == PPU_MODE_DRAW as i32 as u32;
    }
    return (*ppu).mode as u32 == PPU_MODE_DRAW as i32 as u32
        || (*ppu).visible_mode as i32 == PPU_MODE_DRAW as i32;
}
