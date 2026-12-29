#[no_mangle]
pub unsafe extern "C" fn gbrt_data_mod_is_active(mut context: *const GBContext) -> bool {
    return !context.is_null() && !(*context).data_mod_state.is_null();
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_data_mod_entry_count(mut context: *const GBContext) -> size_t {
    let mut state: *const GBDataModState = if context.is_null() {
        ::core::ptr::null::<GBDataModState>()
    } else {
        (*context).data_mod_state as *const GBDataModState
    };
    return if state.is_null() {
        0 as size_t
    } else {
        (*state).entry_count
    };
}
#[no_mangle]
pub unsafe extern "C" fn gbrt_data_mod_read_rom(
    mut context: *const GBContext,
    mut physical_offset: size_t,
    mut original: bool,
) -> uint8_t {
    if context.is_null() || (*context).rom.is_null() || physical_offset >= (*context).rom_size {
        return 0xff as uint8_t;
    }
    if !original {
        let mut state: *const GBDataModState = (*context).data_mod_state as *const GBDataModState;
        if !state.is_null() {
            let mut index: size_t = 0 as size_t;
            while index < (*state).entry_count {
                let mut entry: *const GBDataModEntry =
                    (*state).entries.offset(index as isize) as *mut GBDataModEntry;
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
    if context.is_null()
        || output.is_null()
        || width == 0 as size_t
        || physical_offset > (*context).rom_size
        || width > (*context).rom_size.wrapping_sub(physical_offset)
    {
        return 0 as ::core::ffi::c_int != 0;
    }
    if original as ::core::ffi::c_int != 0 || (*context).data_mod_state.is_null() {
        memcpy(
            output as *mut ::core::ffi::c_void,
            (*context).rom.offset(physical_offset as isize) as *const ::core::ffi::c_void,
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
