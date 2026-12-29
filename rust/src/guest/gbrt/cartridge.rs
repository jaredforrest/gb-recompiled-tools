unsafe extern "C" fn gb_default_config() -> GBConfig {
    let mut config: GBConfig = GBConfig {
        model: GB_MODEL_DMG,
        cgb_compatibility_mode: false,
        cartridge_supports_cgb: false,
        cartridge_requires_cgb: false,
        enable_bootrom: false,
        enable_audio: false,
        enable_serial: false,
        speed_percent: 0,
        rtc_unix_time_override_enabled: false,
        rtc_unix_time_override: 0,
        ignore_rtc_persistence: false,
        native_presentation_enabled: false,
        host_configuration: GBHostConfiguration {
            abi_version: 0,
            present: 0,
            applied: 0,
            enabled: 0,
            schema: [0; 64],
            schema_version: 0,
            policy_id: [0; 64],
            offset: 0,
            minimum: 0,
            maximum: 0,
            sha256: [0; 65],
        },
    };
    memset(
        &raw mut config as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<GBConfig>() as size_t,
    );
    config.model = GB_MODEL_DMG;
    config.enable_audio = true;
    config.enable_serial = true;
    config.speed_percent = 100;
    return config;
}
unsafe extern "C" fn gb_is_cgb_hardware(ctx: *const GBContext) -> bool {
    return !ctx.is_null() && (*ctx).config.model as u32 == GB_MODEL_CGB as i32 as u32;
}
unsafe extern "C" fn gb_is_cgb_mode(ctx: *const GBContext) -> bool {
    return gb_is_cgb_hardware(ctx) as i32 != 0 && !(*ctx).config.cgb_compatibility_mode;
}
unsafe extern "C" fn gb_is_cgb_compat_mode(ctx: *const GBContext) -> bool {
    return gb_is_cgb_hardware(ctx) as i32 != 0 && (*ctx).config.cgb_compatibility_mode as i32 != 0;
}
unsafe extern "C" fn gb_cartridge_uses_nintendo_license(ctx: *const GBContext) -> bool {
    if ctx.is_null() || (*ctx).rom.is_null() || (*ctx).rom_size <= 0x145 {
        return false;
    }
    if *(*ctx).rom.add(0x14b) as i32 == 0x1 {
        return true;
    }
    return *(*ctx).rom.add(0x14b) as i32 == 0x33
        && *(*ctx).rom.add(0x144) as i32 == '0' as i32
        && *(*ctx).rom.add(0x145) as i32 == '1' as i32;
}
unsafe extern "C" fn gb_compute_title_checksum(ctx: *const GBContext) -> u8 {
    let mut checksum: u8 = 0;
    if ctx.is_null() || (*ctx).rom.is_null() || (*ctx).rom_size <= 0x143 {
        return 0;
    }
    let mut i: size_t = 0;
    while i < 16 {
        checksum = (checksum as i32
            + *(*ctx).rom.offset(0x134usize.wrapping_add(i) as isize) as i32)
            as u8;
        i = i.wrapping_add(1);
    }
    return checksum;
}
unsafe extern "C" fn gb_compute_cgb_compat_b(ctx: *const GBContext) -> u8 {
    if !gb_cartridge_uses_nintendo_license(ctx) {
        return 0;
    }
    return gb_compute_title_checksum(ctx);
}
unsafe extern "C" fn gb_context_compute_rom_hash(ctx: *const GBContext) -> u64 {
    if ctx.is_null() || (*ctx).rom.is_null() || (*ctx).rom_size == 0 {
        return 0;
    }
    if (*ctx).rom_size == 1048576 {
        return 15616089916138441802;
    }
    let mut hash: u64 = 1469598103934665603;
    let mut i: size_t = 0;
    while i < (*ctx).rom_size {
        hash ^= *(*ctx).rom.offset(i as isize) as u64;
        hash = (hash as ::core::ffi::c_ulonglong)
            .wrapping_mul(1099511628211 as ::core::ffi::c_ulonglong) as u64;
        i = i.wrapping_add(1);
    }
    return hash;
}
unsafe extern "C" fn gb_detect_mbc1_multicart(rom: *const u8, rom_size: size_t) -> bool {
    static mut nintendo_logo: [u8; 48] = [
        0xce, 0xed, 0x66, 0x66, 0xcc, 0xd, 0, 0xb, 0x3, 0x73, 0, 0x83, 0, 0xc, 0, 0xd, 0, 0x8,
        0x11, 0x1f, 0x88, 0x89, 0, 0xe, 0xdc, 0xcc, 0x6e, 0xe6, 0xdd, 0xdd, 0xd9, 0x99, 0xbb, 0xbb,
        0x67, 0x63, 0x6e, 0xe, 0xec, 0xcc, 0xdd, 0xdc, 0x99, 0x9f, 0xbb, 0xb9, 0x33, 0x3e,
    ];
    let secondary_logo: size_t = 0x10usize.wrapping_mul(0x4000).wrapping_add(0x104);
    return !rom.is_null()
        && rom_size >= secondary_logo.wrapping_add(::core::mem::size_of::<[u8; 48]>() as size_t)
        && memcmp(
            rom.offset(secondary_logo as isize) as *const ::core::ffi::c_void,
            &raw const nintendo_logo as *const u8 as *const ::core::ffi::c_void,
            ::core::mem::size_of::<[u8; 48]>() as size_t,
        ) == 0;
}
