#[inline]
unsafe fn validate_snapshot(
    ctx: *mut GBContext,
    path: *const core::ffi::c_char,
    header: &GBSavestateFileHeader,
) -> bool {
    let expected_rom_hash: u64 = gb_context_compute_rom_hash(ctx) as u64;
    if header.magic != 0x56534247 {
        fprintf(
            stderr,
            b"[GBRT] Savestate has invalid magic: %s\n\0" as *const u8
                as *const ::core::ffi::c_char,
            path,
        );
        return false;
    }
    if header.version != 9 {
        fprintf(
            stderr,
            b"[GBRT] Savestate version mismatch for %s (got %u, expected %u)\n\0" as *const u8
                as *const ::core::ffi::c_char,
            path,
            header.version,
            9,
        );
        return false;
    }
    if (header.rom_size != (*ctx).rom_size as u32 || header.rom_hash != expected_rom_hash) {
        fprintf(
            stderr,
            b"[GBRT] Savestate ROM mismatch for %s\n\0" as *const u8 as *const ::core::ffi::c_char,
            path,
        );
        return false;
    }
    validate_memory_layout(ctx, path, header)
}

#[inline]
unsafe fn validate_memory_layout(
    ctx: *mut GBContext,
    path: *const core::ffi::c_char,
    header: &GBSavestateFileHeader,
) -> bool {
    let expected_apu_size: size_t = if !(*ctx).apu.is_null() {
        gb_audio_state_size() as size_t
    } else {
        0
    };
    if (header.eram_size != (*ctx).eram_size as u32
        || header.wram_size != 0x1000u32.wrapping_mul(8)
        || header.vram_size != 0x2000u32.wrapping_mul(2)
        || header.oam_size != 0xa0
        || header.hram_size != 0x7f
        || header.io_size != 0x80u32.wrapping_add(1))
    {
        fprintf(
            stderr,
            b"[GBRT] Savestate memory layout mismatch for %s\n\0" as *const u8
                as *const ::core::ffi::c_char,
            path,
        );
        return false;
    }
    if header.ppu_size
        != (if !(*ctx).ppu.is_null() {
            ::core::mem::size_of::<GBPPU>() as u32
        } else {
            0
        })
    {
        fprintf(
            stderr,
            b"[GBRT] Savestate PPU layout mismatch for %s\n\0" as *const u8
                as *const ::core::ffi::c_char,
            path,
        );
        return false;
    }
    if header.apu_size != expected_apu_size as u32 {
        fprintf(
            stderr,
            b"[GBRT] Savestate APU layout mismatch for %s\n\0" as *const u8
                as *const ::core::ffi::c_char,
            path,
        );
        return false;
    }
    true
}

#[inline]
unsafe fn read_snapshot_metadata(
    ctx: *mut GBContext,
    file: *mut core::ffi::c_void,
    path: *const core::ffi::c_char,
    header: &mut GBSavestateFileHeader,
    core_state: &mut GBSavestateCoreState,
) -> bool {
    let mut success = true;
    if !gbrt_read_exact(
        file,
        header as *mut _ as *mut ::core::ffi::c_void,
        ::core::mem::size_of::<GBSavestateFileHeader>() as size_t,
    ) {
        fprintf(
            stderr,
            b"[GBRT] Failed to read savestate header: %s\n\0" as *const u8
                as *const ::core::ffi::c_char,
            path,
        );
        success = false;
    }
    success = success && validate_snapshot(ctx, path, header);
    if success {
        success = gbrt_read_exact(
            file,
            core_state as *mut _ as *mut ::core::ffi::c_void,
            ::core::mem::size_of::<GBSavestateCoreState>() as size_t,
        );
    }
    success
}
