#[no_mangle]
pub unsafe extern "C" fn gb_context_save_state_file(
    ctx: *mut GBContext,
    path: *const ::core::ffi::c_char,
) -> bool {
    if invalid_snapshot_request(ctx, path) {
        return false;
    }
    gbrt_audio_sync(ctx);
    let file: *mut ::core::ffi::c_void =
        fopen(path, b"wb\0" as *const u8 as *const ::core::ffi::c_char);
    if file.is_null() {
        fprintf(
            stderr,
            b"[GBRT] Failed to open savestate for writing: %s\n\0" as *const u8
                as *const ::core::ffi::c_char,
            path,
        );
        return false;
    }
    let apu_state_size: size_t = if !(*ctx).apu.is_null() {
        gb_audio_state_size() as size_t
    } else {
        0
    };
    let mut apu_state: *mut ::core::ffi::c_void = ::core::ptr::null_mut::<::core::ffi::c_void>();
    let mut success: bool = true;
    let mut header: GBSavestateFileHeader = core::mem::zeroed();
    fill_snapshot_header(ctx, &mut header, apu_state_size);
    let mut core_state: GBSavestateCoreState = core::mem::zeroed();
    gbrt_capture_core_state(ctx, &raw mut core_state);
    if apu_state_size > 0 {
        apu_state = malloc(apu_state_size);
        if apu_state.is_null() || !gb_audio_save_state((*ctx).apu, apu_state, apu_state_size) {
            fprintf(
                stderr,
                b"[GBRT] Failed to serialize APU state for savestate: %s\n\0" as *const u8
                    as *const ::core::ffi::c_char,
                path,
            );
            success = false;
        }
    }
    success = success
        && write_snapshot_payload(
            ctx,
            file,
            &raw const header,
            &raw const core_state,
            apu_state,
            apu_state_size,
        );
    finish_snapshot_write(file, path, apu_state, success)
}
