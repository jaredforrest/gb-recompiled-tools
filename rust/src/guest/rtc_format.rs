// Battery RTC data is a fixed 40-byte little-endian record.

unsafe extern "C" fn gbrt_read_le32(data: *const u8) -> u32 {
    return *data.add(0) as u32
        | (*data.add(1) as u32) << 8
        | (*data.add(2) as u32) << 16
        | (*data.add(3) as u32) << 24;
}
unsafe extern "C" fn gbrt_read_le64(data: *const u8) -> u64 {
    let mut value: u64 = 0;
    let mut shift: u32 = 0;
    while shift < 64 {
        value |= (*data.offset(shift.wrapping_div(8) as isize) as u64) << shift;
        shift = shift.wrapping_add(8);
    }
    return value;
}
unsafe extern "C" fn gbrt_write_le32(data: *mut u8, value: u32) {
    let mut shift: u32 = 0;
    while shift < 32 {
        *data.offset(shift.wrapping_div(8) as isize) = (value >> shift) as u8;
        shift = shift.wrapping_add(8);
    }
}
unsafe extern "C" fn gbrt_write_le64(data: *mut u8, value: u64) {
    let mut shift: u32 = 0;
    while shift < 64 {
        *data.offset(shift.wrapping_div(8) as isize) = (value >> shift) as u8;
        shift = shift.wrapping_add(8);
    }
}
unsafe extern "C" fn gbrt_decode_rtc_persistence(
    serialized: *const u8,
    persisted: *mut GBRTCPersistedState,
    version_out: *mut u32,
) -> bool {
    let magic: u32 = gbrt_read_le32(serialized as *const u8) as u32;
    let version: u32 = gbrt_read_le32(serialized.add(4)) as u32;
    if magic != 0x47525443 || version != 1 && version != 2 {
        return false;
    }
    memset(
        persisted as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<GBRTCPersistedState>() as size_t,
    );
    (*persisted).saved_unix_time = gbrt_read_le64(serialized.add(8));
    (*persisted).cycle_remainder = gbrt_read_le64(serialized.add(16));
    (*persisted).s = *serialized.add(24);
    (*persisted).m = *serialized.add(25);
    (*persisted).h = *serialized.add(26);
    (*persisted).dl = *serialized.add(27);
    (*persisted).dh = *serialized.add(28);
    (*persisted).latched_s = *serialized.add(29);
    (*persisted).latched_m = *serialized.add(30);
    (*persisted).latched_h = *serialized.add(31);
    (*persisted).latched_dl = *serialized.add(32);
    (*persisted).latched_dh = *serialized.add(33);
    (*persisted).latch_state = *serialized.add(34);
    if !version_out.is_null() {
        *version_out = version;
    }
    return true;
}
unsafe extern "C" fn gbrt_encode_rtc_persistence(
    serialized: *mut u8,
    persisted: *const GBRTCPersistedState,
) {
    memset(serialized as *mut ::core::ffi::c_void, 0, 40);
    gbrt_write_le32(serialized as *mut u8, 0x47525443);
    gbrt_write_le32(serialized.add(4), 2);
    gbrt_write_le64(serialized.add(8), (*persisted).saved_unix_time);
    gbrt_write_le64(serialized.add(16), (*persisted).cycle_remainder);
    *serialized.add(24) = (*persisted).s;
    *serialized.add(25) = (*persisted).m;
    *serialized.add(26) = (*persisted).h;
    *serialized.add(27) = (*persisted).dl;
    *serialized.add(28) = (*persisted).dh;
    *serialized.add(29) = (*persisted).latched_s;
    *serialized.add(30) = (*persisted).latched_m;
    *serialized.add(31) = (*persisted).latched_h;
    *serialized.add(32) = (*persisted).latched_dl;
    *serialized.add(33) = (*persisted).latched_dh;
    *serialized.add(34) = (*persisted).latch_state;
}
