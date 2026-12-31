use super::state::GBContext;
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
include!("gbrt_data_mod/load.rs");
include!("gbrt_data_mod/access.rs");
include!("gbrt_data_mod/read.rs");
