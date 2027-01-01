#[inline]
unsafe fn read_mod_header(
    context: *mut GBContext,
    file: *mut ::core::ffi::c_void,
) -> Result<([u8; 92], u32), GBDataModStatus> {
    let mut header: [uint8_t; 92] = [0; 92];
    if !read_exact(
        file,
        &raw mut header as *mut uint8_t as *mut ::core::ffi::c_void,
        ::core::mem::size_of::<[uint8_t; 92]>() as size_t,
    ) || memcmp(
        &raw mut header as *mut uint8_t as *const ::core::ffi::c_void,
        &raw const gbrt_data_mod_magic as *const uint8_t as *const ::core::ffi::c_void,
        ::core::mem::size_of::<[uint8_t; 8]>() as size_t,
    ) != 0 as ::core::ffi::c_int
    {
        return Err(GB_DATA_MOD_INVALID_ARTIFACT);
    }
    if read_le32((&raw mut header as *mut uint8_t).offset(8 as ::core::ffi::c_uint as isize))
        != 1 as uint32_t
    {
        return Err(GB_DATA_MOD_ABI_MISMATCH);
    }
    if read_le32((&raw mut header as *mut uint8_t).offset(12 as ::core::ffi::c_uint as isize))
        != 92 as uint32_t
    {
        return Err(GB_DATA_MOD_INVALID_ARTIFACT);
    }
    if read_le64((&raw mut header as *mut uint8_t).offset(16 as ::core::ffi::c_uint as isize))
        != (*context).rom_size as uint64_t
    {
        return Err(GB_DATA_MOD_ROM_MISMATCH);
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
        return Err(GB_DATA_MOD_ROM_MISMATCH);
    }
    let entry_count: uint32_t =
        read_le32((&raw mut header as *mut uint8_t).offset(88 as ::core::ffi::c_uint as isize))
            as uint32_t;
    if entry_count == 0 as uint32_t || entry_count > 4096 as uint32_t {
        return Err(GB_DATA_MOD_INVALID_ARTIFACT);
    }
    Ok((header, entry_count))
}

#[inline]
unsafe fn read_mod_entries(
    context: *mut GBContext,
    file: *mut ::core::ffi::c_void,
    state: *mut GBDataModState,
    entry_count: u32,
) -> Result<(), GBDataModStatus> {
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
            return Err(GB_DATA_MOD_INVALID_ARTIFACT);
        }
        let offset: size_t = read_le32(&raw mut entry_header as *mut uint8_t) as size_t;
        let size: size_t = read_le32(
            (&raw mut entry_header as *mut uint8_t).offset(4 as ::core::ffi::c_uint as isize),
        ) as size_t;
        if size == 0 as size_t
            || offset > (*context).rom_size
            || size > (*context).rom_size.wrapping_sub(offset)
            || index != 0 as uint32_t && offset < prior_end
            || size
                > (1024 as size_t)
                    .wrapping_mul(1024 as size_t)
                    .wrapping_sub(total_patch_bytes)
        {
            return Err(GB_DATA_MOD_INVALID_ARTIFACT);
        }
        read_replacement(context, file, state, index, (offset, size))?;
        prior_end = offset.wrapping_add(size);
        total_patch_bytes = total_patch_bytes.wrapping_add(size);
        index = index.wrapping_add(1);
    }
    if fgetc(file) != -(1 as ::core::ffi::c_int) || ferror(file) != 0 {
        return Err(GB_DATA_MOD_INVALID_ARTIFACT);
    }
    Ok(())
}
