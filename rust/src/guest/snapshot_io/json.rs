// Host snapshots. Keep the serialized field order and version checks stable.

unsafe extern "C" fn gbrt_semantic_transaction_outcome_name(
    outcome: GBSemanticTransactionOutcome,
) -> *const ::core::ffi::c_char {
    match outcome as u32 {
        1 => return b"committed\0" as *const u8 as *const ::core::ffi::c_char,
        2 => return b"aborted\0" as *const u8 as *const ::core::ffi::c_char,
        3 => return b"validation_failed\0" as *const u8 as *const ::core::ffi::c_char,
        4 => return b"commit_failed\0" as *const u8 as *const ::core::ffi::c_char,
        _ => return b"none\0" as *const u8 as *const ::core::ffi::c_char,
    };
}
#[no_mangle]
pub unsafe extern "C" fn gb_context_write_state_json(
    ctx: *const GBContext,
    path: *const ::core::ffi::c_char,
) -> bool {
    if ctx.is_null() || path.is_null() || *path.add(0) == 0 {
        return false;
    }
    let file: *mut ::core::ffi::c_void =
        fopen(path, b"wb\0" as *const u8 as *const ::core::ffi::c_char);
    if file.is_null() {
        return false;
    }
    let mut success = json_registers(ctx, file)
        && json_memory(ctx, file)
        && json_host_config(ctx, file)
        && json_ranges(ctx, file);
    success = success as i32 != 0 && fflush(file) == 0 && ferror(file) == 0;
    if fclose(file) != 0 {
        return false;
    }
    if !success {
        remove(path);
    }
    return success;
}

#[inline]
unsafe fn json_host_config(ctx: *const GBContext, file: *mut core::ffi::c_void) -> bool {
    fprintf(
            file,
            b"],\n  \"host_configuration\": {\"present\": %s, \"applied\": %s, \
                \"enabled\": %s, \"policy_id\": \"%s\", \"sha256\": \"%s\"},\n  \"semantic_transaction\": \
                {\"sequence\": %llu, \"outcome\": \"%s\", \"dirty_ranges\": [\0"
                as *const u8 as *const ::core::ffi::c_char,
            (if (*ctx).config.host_configuration.present as i32 != 0 {
                b"true\0" as *const u8 as *const ::core::ffi::c_char
            } else {
                b"false\0" as *const u8 as *const ::core::ffi::c_char
            }),
            (if (*ctx).config.host_configuration.applied as i32 != 0 {
                b"true\0" as *const u8 as *const ::core::ffi::c_char
            } else {
                b"false\0" as *const u8 as *const ::core::ffi::c_char
            }),
            (if (*ctx).config.host_configuration.enabled as i32 != 0 {
                b"true\0" as *const u8 as *const ::core::ffi::c_char
            } else {
                b"false\0" as *const u8 as *const ::core::ffi::c_char
            }),
            (if (*ctx).config.host_configuration.present as i32 != 0 {
                &raw const (*ctx).config.host_configuration.policy_id
                    as *const ::core::ffi::c_char
            } else {
                b"\0" as *const u8 as *const ::core::ffi::c_char
            }),
            (if (*ctx).config.host_configuration.present as i32 != 0 {
                &raw const (*ctx).config.host_configuration.sha256
                    as *const ::core::ffi::c_char
            } else {
                b"\0" as *const u8 as *const ::core::ffi::c_char
            }),
            (*ctx).semantic_transaction_sequence as ::core::ffi::c_ulonglong,
            gbrt_semantic_transaction_outcome_name((*ctx).semantic_transaction_outcome),
        ) > 0
}

#[inline]
unsafe fn json_ranges(ctx: *const GBContext, file: *mut core::ffi::c_void) -> bool {
    let mut success = true;
    let mut index: size_t = 0;
    while success as i32 != 0 && index < (*ctx).semantic_transaction_dirty_count as size_t {
        let range: *const GBSemanticTransactionRangeMetadata =
            (&raw const (*ctx).semantic_transaction_dirty
                as *const GBSemanticTransactionRangeMetadata)
                .offset(index as isize) as *const GBSemanticTransactionRangeMetadata;
        success = fprintf(
            file,
            b"%s{\"space\": %u, \"bank\": %u, \"address\": %u, \"width\": %u}\0" as *const u8
                as *const ::core::ffi::c_char,
            (if index != 0 {
                b", \0" as *const u8 as *const ::core::ffi::c_char
            } else {
                b"\0" as *const u8 as *const ::core::ffi::c_char
            }),
            (*range).space as i32,
            (*range).bank as i32,
            (*range).address as i32,
            (*range).width,
        ) > 0;
        index = index.wrapping_add(1);
    }
    if success {
        success = fprintf(
            file,
            b"]},\n  \"dispatch_fallbacks\": %llu\n}\n\0" as *const u8
                as *const ::core::ffi::c_char,
            (*ctx).total_dispatch_fallbacks as ::core::ffi::c_ulonglong,
        ) > 0;
    }
    success
}
