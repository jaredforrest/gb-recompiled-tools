#[no_mangle]
pub unsafe extern "C" fn gbrt_data_mod_load_file(
    mut context: *mut GBContext,
    mut path: *const ::core::ffi::c_char,
) -> GBDataModStatus {
    if context.is_null()
        || path.is_null()
        || *path.offset(0 as ::core::ffi::c_int as isize) as ::core::ffi::c_int == '\0' as i32
        || (*context).rom.is_null()
        || (*context).rom_size == 0 as size_t
    {
        if !context.is_null() {
            gbrt_data_mod_unload(context);
        }
        return GB_DATA_MOD_INVALID_ARGUMENT;
    }
    gbrt_data_mod_unload(context);
    let mut file: *mut ::core::ffi::c_void =
        fopen(path, b"rb\0" as *const u8 as *const ::core::ffi::c_char);
    if file.is_null() {
        return GB_DATA_MOD_IO_ERROR;
    }
    let (mut header, entry_count) = match read_mod_header(context, file) {
        Ok(pair) => pair,
        Err(status) => return fail(context, file, core::ptr::null_mut(), status),
    };
    let mut state: *mut GBDataModState = calloc(
        1 as size_t,
        ::core::mem::size_of::<GBDataModState>() as size_t,
    ) as *mut GBDataModState;
    if state.is_null() {
        return fail(
            context,
            file,
            ::core::ptr::null_mut::<GBDataModState>(),
            GB_DATA_MOD_OUT_OF_MEMORY,
        );
    }
    memcpy(
        &raw mut (*state).package_set_sha256 as *mut uint8_t as *mut ::core::ffi::c_void,
        (&raw mut header as *mut uint8_t).offset(56 as ::core::ffi::c_uint as isize)
            as *const ::core::ffi::c_void,
        32 as size_t,
    );
    (*state).entries = calloc(
        entry_count as size_t,
        ::core::mem::size_of::<GBDataModEntry>() as size_t,
    ) as *mut GBDataModEntry;
    if (*state).entries.is_null() {
        return fail(context, file, state, GB_DATA_MOD_OUT_OF_MEMORY);
    }
    if let Err(status) = read_mod_entries(context, file, state, entry_count) {
        return fail(context, file, state, status);
    }
    fclose(file);
    (*context).data_mod_state = state as *mut ::core::ffi::c_void;
    return GB_DATA_MOD_OK;
}

#[inline]
unsafe fn read_replacement(
    context: *mut GBContext,
    file: *mut ::core::ffi::c_void,
    state: *mut GBDataModState,
    index: u32,
    (offset, size): (usize, usize),
) -> Result<(), GBDataModStatus> {
    let mut expected: *mut uint8_t = malloc(size) as *mut uint8_t;
    let mut replacement: *mut uint8_t = malloc(size) as *mut uint8_t;
    if expected.is_null() || replacement.is_null() {
        free(expected as *mut ::core::ffi::c_void);
        free(replacement as *mut ::core::ffi::c_void);
        return Err(GB_DATA_MOD_OUT_OF_MEMORY);
    }
    if !read_exact(file, expected as *mut ::core::ffi::c_void, size)
        || !read_exact(file, replacement as *mut ::core::ffi::c_void, size)
    {
        free(expected as *mut ::core::ffi::c_void);
        free(replacement as *mut ::core::ffi::c_void);
        return Err(GB_DATA_MOD_INVALID_ARTIFACT);
    }
    if memcmp(
        (*context).rom.offset(offset as isize) as *const ::core::ffi::c_void,
        expected as *const ::core::ffi::c_void,
        size,
    ) != 0 as ::core::ffi::c_int
    {
        free(expected as *mut ::core::ffi::c_void);
        free(replacement as *mut ::core::ffi::c_void);
        return Err(GB_DATA_MOD_SOURCE_MISMATCH);
    }
    free(expected as *mut ::core::ffi::c_void);
    *(*state).entries.offset(index as isize) = GBDataModEntry {
        offset: offset,
        size: size,
        replacement: replacement,
    };
    (*state).entry_count = (*state).entry_count.wrapping_add(1);
    Ok(())
}
