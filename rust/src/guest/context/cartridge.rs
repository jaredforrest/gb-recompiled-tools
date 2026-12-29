#[no_mangle]
pub unsafe extern "C" fn gb_context_load_rom(
    ctx: *mut GBContext,
    data: *const u8,
    size: size_t,
) -> bool {
    gbrt_data_mod_unload(ctx);
    if data.is_null() || size < 0x150 {
        return false;
    }
    (*ctx).rom = data as *mut u8;
    (*ctx).rom_size = size;
    gb_rtc_reset(ctx);
    if size > 0x149 {
        let type_0: u8 = *(*ctx).rom.add(0x147);
        let mut ram_size_code: u8 = *(*ctx).rom.add(0x149);
        (*ctx).mbc_type = type_0;
        (*ctx).mbc1_multicart = (type_0 as i32 >= 0x1
            && type_0 as i32 <= 0x3
            && gb_detect_mbc1_multicart((*ctx).rom, (*ctx).rom_size) as i32 != 0)
            as i32 as u8;
        let has_battery: bool = gb_cart_type_has_battery(type_0);
        let ram_bytes = cartridge_ram_bytes(type_0, ram_size_code);
        replace_cartridge_ram(ctx, ram_bytes, has_battery);
    }
    return true;
}

#[inline]
unsafe fn replace_cartridge_ram(ctx: *mut GBContext, ram_bytes: usize, has_battery: bool) {
    if !(*ctx).eram.is_null() {
        free((*ctx).eram as *mut ::core::ffi::c_void);
    }
    (*ctx).eram = ::core::ptr::null_mut::<u8>();
    (*ctx).eram_size = 0;
    if ram_bytes > 0 {
        // Keep the cartridge contents and the original ownership contract.
        // A failed external allocation falls back to the normal allocator.
        #[cfg(all(target_arch = "xtensa", cart_psram))]
        if ram_bytes >= 8192 {
            extern "C" {
                fn heap_caps_calloc(n: usize, size: usize, caps: u32) -> *mut u8;
            }
            (*ctx).eram = heap_caps_calloc(1, ram_bytes, (1 << 10) | (1 << 2));
            printf(
                b"cart_psram=%u\n\0".as_ptr().cast(),
                (!(*ctx).eram.is_null()) as u32,
            );
        }
        if (*ctx).eram.is_null() {
            (*ctx).eram = calloc(1, ram_bytes) as *mut u8;
        }
        if !(*ctx).eram.is_null() {
            (*ctx).eram_size = ram_bytes;
            printf(
                b"[GBRT] Allocated %zu bytes for External RAM\n\0" as *const u8
                    as *const ::core::ffi::c_char,
                ram_bytes,
            );
            if has_battery {
                gb_context_try_load_battery_ram(ctx);
                gb_context_try_load_rtc(ctx);
            }
        }
    }
}

fn cartridge_ram_bytes(kind: u8, code: u8) -> usize {
    if matches!(kind, 5 | 6) {
        return 512;
    }
    match code {
        1 => 2048,
        2 => 8192,
        3 => 32768,
        4 => 131072,
        5 => 65536,
        _ => 0,
    }
}
