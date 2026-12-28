use super::state::*;
extern "C" {
    fn gbrt_sha256(data: *const uint8_t, size: size_t, digest: *mut uint8_t);
    fn malloc(_: size_t) -> *mut ::core::ffi::c_void;
    fn calloc(_: size_t, _: size_t) -> *mut ::core::ffi::c_void;
    fn free(_: *mut ::core::ffi::c_void);
    fn fgetc(_: *mut ::core::ffi::c_void) -> ::core::ffi::c_int;
    fn fclose(_: *mut ::core::ffi::c_void) -> ::core::ffi::c_int;
    fn ferror(_: *mut ::core::ffi::c_void) -> ::core::ffi::c_int;
    fn fopen(
        _: *const ::core::ffi::c_char,
        _: *const ::core::ffi::c_char,
    ) -> *mut ::core::ffi::c_void;
    fn fread(
        _: *mut ::core::ffi::c_void,
        _: size_t,
        _: size_t,
        _: *mut ::core::ffi::c_void,
    ) -> size_t;
    fn memcpy(
        _: *mut ::core::ffi::c_void,
        _: *const ::core::ffi::c_void,
        _: size_t,
    ) -> *mut ::core::ffi::c_void;
    fn memcmp(
        _: *const ::core::ffi::c_void,
        _: *const ::core::ffi::c_void,
        _: size_t,
    ) -> ::core::ffi::c_int;
}
pub type size_t = usize;
pub type FILE = ();
pub type uint64_t = u64;
pub type int32_t = i32;
pub type uint32_t = u32;
pub type int16_t = i16;
pub type uint16_t = u16;
pub type uint8_t = u8;
pub type GBDataModStatus = ::core::ffi::c_uint;
pub const GB_DATA_MOD_OUT_OF_MEMORY: GBDataModStatus = 7;
pub const GB_DATA_MOD_SOURCE_MISMATCH: GBDataModStatus = 6;
pub const GB_DATA_MOD_ROM_MISMATCH: GBDataModStatus = 5;
pub const GB_DATA_MOD_ABI_MISMATCH: GBDataModStatus = 4;
pub const GB_DATA_MOD_INVALID_ARTIFACT: GBDataModStatus = 3;
pub const GB_DATA_MOD_IO_ERROR: GBDataModStatus = 2;
pub const GB_DATA_MOD_INVALID_ARGUMENT: GBDataModStatus = 1;
pub const GB_DATA_MOD_OK: GBDataModStatus = 0;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct GBDataModState {
    pub package_set_sha256: [uint8_t; 32],
    pub entry_count: size_t,
    pub entries: *mut GBDataModEntry,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct GBDataModEntry {
    pub offset: size_t,
    pub size: size_t,
    pub replacement: *mut uint8_t,
}
static mut gbrt_data_mod_magic: [uint8_t; 8] = [
    'G' as i32 as uint8_t,
    'B' as i32 as uint8_t,
    'D' as i32 as uint8_t,
    'M' as i32 as uint8_t,
    'O' as i32 as uint8_t,
    'D' as i32 as uint8_t,
    '1' as i32 as uint8_t,
    '\0' as i32 as uint8_t,
];
unsafe extern "C" fn read_le32(mut data: *const uint8_t) -> uint32_t {
    return *data.offset(0 as ::core::ffi::c_int as isize) as uint32_t
        | (*data.offset(1 as ::core::ffi::c_int as isize) as uint32_t)
            << 8 as ::core::ffi::c_uint
        | (*data.offset(2 as ::core::ffi::c_int as isize) as uint32_t)
            << 16 as ::core::ffi::c_uint
        | (*data.offset(3 as ::core::ffi::c_int as isize) as uint32_t)
            << 24 as ::core::ffi::c_uint;
}
unsafe extern "C" fn read_le64(mut data: *const uint8_t) -> uint64_t {
    let mut value: uint64_t = 0 as uint64_t;
    let mut index: size_t = 0 as size_t;
    while index < 8 as size_t {
        value
            |= (*data.offset(index as isize) as uint64_t)
                << index.wrapping_mul(8 as size_t);
        index = index.wrapping_add(1);
    }
    return value;
}
unsafe extern "C" fn read_exact(
    mut file: *mut ::core::ffi::c_void,
    mut output: *mut ::core::ffi::c_void,
    mut size: size_t,
) -> bool {
    return size == 0 as size_t
        || !file.is_null() && !output.is_null()
            && fread(output, 1 as size_t, size, file) == size;
}
unsafe extern "C" fn destroy_state(mut state: *mut GBDataModState) {
    if state.is_null() {
        return;
    }
    let mut index: size_t = 0 as size_t;
    while index < (*state).entry_count {
        free(
            (*(*state).entries.offset(index as isize)).replacement
                as *mut ::core::ffi::c_void,
        );
        index = index.wrapping_add(1);
    }
    free((*state).entries as *mut ::core::ffi::c_void);
    free(state as *mut ::core::ffi::c_void);
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_data_mod_unload(mut context: *mut GBContext) {
    if context.is_null() {
        return;
    }
    destroy_state((*context).data_mod_state as *mut GBDataModState);
    (*context).data_mod_state = ::core::ptr::null_mut::<::core::ffi::c_void>();
}
unsafe extern "C" fn fail(
    mut context: *mut GBContext,
    mut file: *mut ::core::ffi::c_void,
    mut state: *mut GBDataModState,
    mut status: GBDataModStatus,
) -> GBDataModStatus {
    if !file.is_null() {
        fclose(file);
    }
    destroy_state(state);
    if !context.is_null() {
        (*context).data_mod_state = ::core::ptr::null_mut::<::core::ffi::c_void>();
    }
    return status;
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_data_mod_load_file(
    mut context: *mut GBContext,
    mut path: *const ::core::ffi::c_char,
) -> GBDataModStatus {
    if context.is_null() || path.is_null()
        || *path.offset(0 as ::core::ffi::c_int as isize) as ::core::ffi::c_int
            == '\0' as i32 || (*context).rom.is_null()
        || (*context).rom_size == 0 as size_t
    {
        if !context.is_null() {
            gbrt_data_mod_unload(context);
        }
        return GB_DATA_MOD_INVALID_ARGUMENT;
    }
    gbrt_data_mod_unload(context);
    let mut file: *mut ::core::ffi::c_void = fopen(
        path,
        b"rb\0" as *const u8 as *const ::core::ffi::c_char,
    );
    if file.is_null() {
        return GB_DATA_MOD_IO_ERROR;
    }
    let mut header: [uint8_t; 92] = [0; 92];
    if !read_exact(
        file,
        &raw mut header as *mut uint8_t as *mut ::core::ffi::c_void,
        ::core::mem::size_of::<[uint8_t; 92]>() as size_t,
    )
        || memcmp(
            &raw mut header as *mut uint8_t as *const ::core::ffi::c_void,
            &raw const gbrt_data_mod_magic as *const uint8_t
                as *const ::core::ffi::c_void,
            ::core::mem::size_of::<[uint8_t; 8]>() as size_t,
        ) != 0 as ::core::ffi::c_int
    {
        return fail(
            context,
            file,
            ::core::ptr::null_mut::<GBDataModState>(),
            GB_DATA_MOD_INVALID_ARTIFACT,
        );
    }
    if read_le32(
        (&raw mut header as *mut uint8_t).offset(8 as ::core::ffi::c_uint as isize),
    ) != 1 as uint32_t
    {
        return fail(
            context,
            file,
            ::core::ptr::null_mut::<GBDataModState>(),
            GB_DATA_MOD_ABI_MISMATCH,
        );
    }
    if read_le32(
        (&raw mut header as *mut uint8_t).offset(12 as ::core::ffi::c_uint as isize),
    ) != 92 as uint32_t
    {
        return fail(
            context,
            file,
            ::core::ptr::null_mut::<GBDataModState>(),
            GB_DATA_MOD_INVALID_ARTIFACT,
        );
    }
    if read_le64(
        (&raw mut header as *mut uint8_t).offset(16 as ::core::ffi::c_uint as isize),
    ) != (*context).rom_size as uint64_t
    {
        return fail(
            context,
            file,
            ::core::ptr::null_mut::<GBDataModState>(),
            GB_DATA_MOD_ROM_MISMATCH,
        );
    }
    let mut actual_rom_sha256: [uint8_t; 32] = [0; 32];
    gbrt_sha256(
        (*context).rom,
        (*context).rom_size,
        &raw mut actual_rom_sha256 as *mut uint8_t,
    );
    if memcmp(
        &raw mut actual_rom_sha256 as *mut uint8_t as *const ::core::ffi::c_void,
        (&raw mut header as *mut uint8_t).offset(24 as ::core::ffi::c_uint as isize)
            as *const ::core::ffi::c_void,
        32 as size_t,
    ) != 0 as ::core::ffi::c_int
    {
        return fail(
            context,
            file,
            ::core::ptr::null_mut::<GBDataModState>(),
            GB_DATA_MOD_ROM_MISMATCH,
        );
    }
    let entry_count: uint32_t = read_le32(
        (&raw mut header as *mut uint8_t).offset(88 as ::core::ffi::c_uint as isize),
    ) as uint32_t;
    if entry_count == 0 as uint32_t || entry_count > 4096 as uint32_t {
        return fail(
            context,
            file,
            ::core::ptr::null_mut::<GBDataModState>(),
            GB_DATA_MOD_INVALID_ARTIFACT,
        );
    }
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
    let mut total_patch_bytes: size_t = 0 as size_t;
    let mut prior_end: size_t = 0 as size_t;
    let mut entry_header: [uint8_t; 8] = [0; 8];
    let mut index: uint32_t = 0 as uint32_t;
    while index < entry_count {
        if !read_exact(
            file,
            &raw mut entry_header as *mut uint8_t as *mut ::core::ffi::c_void,
            ::core::mem::size_of::<[uint8_t; 8]>() as size_t,
        ) {
            return fail(context, file, state, GB_DATA_MOD_INVALID_ARTIFACT);
        }
        let offset: size_t = read_le32(&raw mut entry_header as *mut uint8_t) as size_t;
        let size: size_t = read_le32(
            (&raw mut entry_header as *mut uint8_t)
                .offset(4 as ::core::ffi::c_uint as isize),
        ) as size_t;
        if size == 0 as size_t || offset > (*context).rom_size
            || size > (*context).rom_size.wrapping_sub(offset)
            || index != 0 as uint32_t && offset < prior_end
            || size
                > (1024 as size_t)
                    .wrapping_mul(1024 as size_t)
                    .wrapping_sub(total_patch_bytes)
        {
            return fail(context, file, state, GB_DATA_MOD_INVALID_ARTIFACT);
        }
        let mut expected: *mut uint8_t = malloc(size) as *mut uint8_t;
        let mut replacement: *mut uint8_t = malloc(size) as *mut uint8_t;
        if expected.is_null() || replacement.is_null() {
            free(expected as *mut ::core::ffi::c_void);
            free(replacement as *mut ::core::ffi::c_void);
            return fail(context, file, state, GB_DATA_MOD_OUT_OF_MEMORY);
        }
        if !read_exact(file, expected as *mut ::core::ffi::c_void, size)
            || !read_exact(file, replacement as *mut ::core::ffi::c_void, size)
        {
            free(expected as *mut ::core::ffi::c_void);
            free(replacement as *mut ::core::ffi::c_void);
            return fail(context, file, state, GB_DATA_MOD_INVALID_ARTIFACT);
        }
        if memcmp(
            (*context).rom.offset(offset as isize) as *const ::core::ffi::c_void,
            expected as *const ::core::ffi::c_void,
            size,
        ) != 0 as ::core::ffi::c_int
        {
            free(expected as *mut ::core::ffi::c_void);
            free(replacement as *mut ::core::ffi::c_void);
            return fail(context, file, state, GB_DATA_MOD_SOURCE_MISMATCH);
        }
        free(expected as *mut ::core::ffi::c_void);
        *(*state).entries.offset(index as isize) = GBDataModEntry {
            offset: offset,
            size: size,
            replacement: replacement,
        };
        (*state).entry_count = (*state).entry_count.wrapping_add(1);
        prior_end = offset.wrapping_add(size);
        total_patch_bytes = total_patch_bytes.wrapping_add(size);
        index = index.wrapping_add(1);
    }
    if fgetc(file) != -(1 as ::core::ffi::c_int) || ferror(file) != 0 {
        return fail(context, file, state, GB_DATA_MOD_INVALID_ARTIFACT);
    }
    fclose(file);
    (*context).data_mod_state = state as *mut ::core::ffi::c_void;
    return GB_DATA_MOD_OK;
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_data_mod_is_active(mut context: *const GBContext) -> bool {
    return !context.is_null() && !(*context).data_mod_state.is_null();
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_data_mod_entry_count(
    mut context: *const GBContext,
) -> size_t {
    let mut state: *const GBDataModState = if context.is_null() {
        ::core::ptr::null::<GBDataModState>()
    } else {
        (*context).data_mod_state as *const GBDataModState
    };
    return if state.is_null() { 0 as size_t } else { (*state).entry_count };
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_data_mod_read_rom(
    mut context: *const GBContext,
    mut physical_offset: size_t,
    mut original: bool,
) -> uint8_t {
    if context.is_null() || (*context).rom.is_null()
        || physical_offset >= (*context).rom_size
    {
        return 0xff as uint8_t;
    }
    if !original {
        let mut state: *const GBDataModState = (*context).data_mod_state
            as *const GBDataModState;
        if !state.is_null() {
            let mut index: size_t = 0 as size_t;
            while index < (*state).entry_count {
                let mut entry: *const GBDataModEntry = (*state)
                    .entries
                    .offset(index as isize) as *mut GBDataModEntry;
                if physical_offset < (*entry).offset {
                    break;
                }
                if physical_offset.wrapping_sub((*entry).offset) < (*entry).size {
                    return *(*entry)
                        .replacement
                        .offset(physical_offset.wrapping_sub((*entry).offset) as isize);
                }
                index = index.wrapping_add(1);
            }
        }
    }
    return *(*context).rom.offset(physical_offset as isize);
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_data_mod_copy_rom(
    mut context: *const GBContext,
    mut physical_offset: size_t,
    mut output: *mut uint8_t,
    mut width: size_t,
    mut original: bool,
) -> bool {
    if context.is_null() || output.is_null() || width == 0 as size_t
        || physical_offset > (*context).rom_size
        || width > (*context).rom_size.wrapping_sub(physical_offset)
    {
        return 0 as ::core::ffi::c_int != 0;
    }
    if original as ::core::ffi::c_int != 0 || (*context).data_mod_state.is_null() {
        memcpy(
            output as *mut ::core::ffi::c_void,
            (*context).rom.offset(physical_offset as isize)
                as *const ::core::ffi::c_void,
            width,
        );
        return 1 as ::core::ffi::c_int != 0;
    }
    let mut index: size_t = 0 as size_t;
    while index < width {
        *output.offset(index as isize) = gbrt_data_mod_read_rom(
            context,
            physical_offset.wrapping_add(index),
            0 as ::core::ffi::c_int != 0,
        );
        index = index.wrapping_add(1);
    }
    return 1 as ::core::ffi::c_int != 0;
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_data_mod_status_string(
    mut status: GBDataModStatus,
) -> *const ::core::ffi::c_char {
    match status as ::core::ffi::c_uint {
        0 => return b"ok\0" as *const u8 as *const ::core::ffi::c_char,
        1 => return b"invalid argument\0" as *const u8 as *const ::core::ffi::c_char,
        2 => return b"I/O error\0" as *const u8 as *const ::core::ffi::c_char,
        3 => return b"invalid artifact\0" as *const u8 as *const ::core::ffi::c_char,
        4 => return b"ABI mismatch\0" as *const u8 as *const ::core::ffi::c_char,
        5 => return b"ROM mismatch\0" as *const u8 as *const ::core::ffi::c_char,
        6 => return b"source byte mismatch\0" as *const u8 as *const ::core::ffi::c_char,
        7 => return b"out of memory\0" as *const u8 as *const ::core::ffi::c_char,
        _ => return b"unknown\0" as *const u8 as *const ::core::ffi::c_char,
    };
}
