include!("snapshot_io/json.rs");
include!("snapshot_io/memory.rs");
include!("snapshot_io/save.rs");
include!("snapshot_io/write.rs");
#[no_mangle]
pub unsafe extern "C" fn gb_context_load_state_file(
    ctx: *mut GBContext,
    path: *const ::core::ffi::c_char,
) -> bool {
    if invalid_snapshot_request(ctx, path) {
        return false;
    }
    let file: *mut ::core::ffi::c_void =
        fopen(path, b"rb\0" as *const u8 as *const ::core::ffi::c_char);
    if file.is_null() {
        fprintf(
            stderr,
            b"[GBRT] Failed to open savestate for reading: %s\n\0" as *const u8
                as *const ::core::ffi::c_char,
            path,
        );
        return false;
    }
    let mut header: GBSavestateFileHeader = core::mem::zeroed();
    let mut core_state: GBSavestateCoreState = core::mem::zeroed();
    let mut success = read_snapshot_metadata(ctx, file, path, &mut header, &mut core_state);
    if !success {
        fclose(file);
        return false;
    }
    let mut blocks = SnapshotBlocks::default();
    success = blocks.read(file, &header, (*ctx).eram_size);
    fclose(file);
    if !success {
        fprintf(
            stderr,
            b"[GBRT] Failed to load savestate data: %s\n\0" as *const u8
                as *const ::core::ffi::c_char,
            path,
        );

        return false;
    }
    if !restore_snapshot_blocks(ctx, path, &header, &blocks) {
        return false;
    }
    apply_core_snapshot(ctx, &raw const core_state);

    printf(
        b"[GBRT] Loaded state from %s\n\0" as *const u8 as *const ::core::ffi::c_char,
        path,
    );
    return true;
}
include!("snapshot_io/validate.rs");
#[derive(Default)]
struct SnapshotBlocks {
    data: [*mut core::ffi::c_void; 8],
}
impl Drop for SnapshotBlocks {
    fn drop(&mut self) {
        for block in self.data {
            // SAFETY: Each slot is null or its own malloc result. Drop consumes each allocation once.
            unsafe {
                free(block);
            }
        }
    }
}
impl SnapshotBlocks {
    unsafe fn read(
        &mut self,
        file: *mut core::ffi::c_void,
        header: &GBSavestateFileHeader,
        eram: usize,
    ) -> bool {
        let sizes = [
            eram,
            32768,
            16384,
            160,
            127,
            129,
            header.ppu_size as usize,
            header.apu_size as usize,
        ];
        for (ptr, size) in self.data.iter_mut().zip(sizes) {
            if size == 0 {
                continue;
            }
            *ptr = malloc(size);
            if ptr.is_null() || !gbrt_read_exact(file, *ptr, size) {
                return false;
            }
        }
        true
    }
}

#[inline]
unsafe fn restore_snapshot_blocks(
    ctx: *mut GBContext,
    path: *const core::ffi::c_char,
    header: &GBSavestateFileHeader,
    blocks: &SnapshotBlocks,
) -> bool {
    let [eram_data, wram_data, vram_data, oam_data, hram_data, io_data, ppu_data, apu_data] =
        blocks.data;
    if (*ctx).eram_size > 0 {
        memcpy(
            (*ctx).eram as *mut ::core::ffi::c_void,
            eram_data,
            (*ctx).eram_size,
        );
    }
    memcpy(
        (*ctx).wram as *mut ::core::ffi::c_void,
        wram_data,
        0x1000usize.wrapping_mul(8),
    );
    memcpy(
        (*ctx).vram as *mut ::core::ffi::c_void,
        vram_data,
        0x2000usize.wrapping_mul(2),
    );
    memcpy((*ctx).oam as *mut ::core::ffi::c_void, oam_data, 0xa0);
    memcpy((*ctx).hram as *mut ::core::ffi::c_void, hram_data, 0x7f);
    memcpy(
        (*ctx).io as *mut ::core::ffi::c_void,
        io_data,
        0x80usize.wrapping_add(1),
    );
    extern "C" {
        #[link_name = "s3_invalidate_lines"]
        fn s3_invalidate_lines_0();
    }
    s3_invalidate_lines_0();
    if header.ppu_size > 0 && !(*ctx).ppu.is_null() {
        memcpy((*ctx).ppu, ppu_data, header.ppu_size as size_t);
    }
    if header.apu_size > 0
        && !(*ctx).apu.is_null()
        && !gb_audio_load_state((*ctx).apu, apu_data, header.apu_size as size_t)
    {
        fprintf(
            stderr,
            b"[GBRT] Failed to restore APU state from savestate: %s\n\0" as *const u8
                as *const ::core::ffi::c_char,
            path,
        );

        return false;
    }
    true
}

#[inline]
unsafe fn apply_core_snapshot(ctx: *mut GBContext, core_state: *const GBSavestateCoreState) {
    gbrt_restore_core_state(ctx, core_state);
    (*ctx).audio_pending_cpu_cycles = 0;
    (*ctx).audio_cycles_until_event = 0;
    (*ctx).audio_pending_old_div = (*ctx).div_counter;
    (*ctx).audio_pending_system_cycle_remainder =
        ((*ctx).cgb_system_cycle_remainder as u32 & 1) as u8;
    (*ctx).audio_pending_double_speed = (if (*ctx).cgb_double_speed as i32 != 0 {
        1
    } else {
        0
    }) as u8;
}
