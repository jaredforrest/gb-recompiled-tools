#[inline]
unsafe fn invalid_snapshot_request(ctx: *mut GBContext, path: *const core::ffi::c_char) -> bool {
    ctx.is_null()
        || path.is_null()
        || *path.add(0) == 0
        || (*ctx).rom.is_null()
        || (*ctx).rom_size == 0
        || (*ctx).wram.is_null()
        || (*ctx).vram.is_null()
        || (*ctx).oam.is_null()
        || (*ctx).hram.is_null()
        || (*ctx).io.is_null()
}

#[inline]
unsafe fn fill_snapshot_header(
    ctx: *mut GBContext,
    header: &mut GBSavestateFileHeader,
    apu_state_size: usize,
) {
    header.magic = 0x56534247;
    header.version = 9;
    header.rom_hash = gb_context_compute_rom_hash(ctx);
    header.rom_size = (*ctx).rom_size as u32;
    header.eram_size = (*ctx).eram_size as u32;
    header.wram_size = 0x1000usize.wrapping_mul(8) as u32;
    header.vram_size = 0x2000usize.wrapping_mul(2) as u32;
    header.oam_size = 0xa0;
    header.hram_size = 0x7f;
    header.io_size = 0x80usize.wrapping_add(1) as u32;
    header.ppu_size = if !(*ctx).ppu.is_null() {
        ::core::mem::size_of::<GBPPU>() as u32
    } else {
        0
    };
    header.apu_size = apu_state_size as u32;
}

#[inline]
unsafe fn write_snapshot_payload(
    ctx: *mut GBContext,
    file: *mut core::ffi::c_void,
    header: *const GBSavestateFileHeader,
    core_state: *const GBSavestateCoreState,
    (apu_state, apu_state_size): (*mut core::ffi::c_void, usize),
) -> bool {
    let sections: [(*const core::ffi::c_void, usize); 10] = [
        (header.cast(), core::mem::size_of::<GBSavestateFileHeader>()),
        (
            core_state.cast(),
            core::mem::size_of::<GBSavestateCoreState>(),
        ),
        ((*ctx).eram.cast(), (*ctx).eram_size),
        ((*ctx).wram.cast(), 32768),
        ((*ctx).vram.cast(), 16384),
        ((*ctx).oam.cast(), 160),
        ((*ctx).hram.cast(), 127),
        ((*ctx).io.cast(), 129),
        ((*ctx).ppu, (*header).ppu_size as usize),
        (apu_state, apu_state_size),
    ];
    for (data, size) in sections {
        if size != 0 && !gbrt_write_exact(file, data, size) {
            return false;
        }
    }
    true
}

#[inline]
unsafe fn finish_snapshot_write(
    file: *mut core::ffi::c_void,
    path: *const core::ffi::c_char,
    apu_state: *mut core::ffi::c_void,
    mut success: bool,
) -> bool {
    if !success {
        fprintf(
            stderr,
            b"[GBRT] Failed to write savestate: %s\n\0" as *const u8 as *const ::core::ffi::c_char,
            path,
        );
    }
    if fclose(file) != 0 {
        success = false;
    }
    if !success {
        remove(path);
    } else {
        printf(
            b"[GBRT] Saved state to %s\n\0" as *const u8 as *const ::core::ffi::c_char,
            path,
        );
    }
    free(apu_state);
    return success;
}
