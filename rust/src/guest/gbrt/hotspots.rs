unsafe extern "C" fn gbrt_compare_hotspots_desc(
    lhs: *const GBInterpreterHotspot,
    rhs: *const GBInterpreterHotspot,
) -> i32 {
    if (*lhs).valid as i32 != (*rhs).valid as i32 {
        return if (*lhs).valid as i32 != 0 { -(1) } else { 1 };
    }
    if (*lhs).valid == 0 && (*rhs).valid == 0 {
        return 0;
    }
    if (*lhs).cycles != (*rhs).cycles {
        return if (*lhs).cycles > (*rhs).cycles {
            -(1)
        } else {
            1
        };
    }
    if (*lhs).entries != (*rhs).entries {
        return if (*lhs).entries > (*rhs).entries {
            -(1)
        } else {
            1
        };
    }
    if (*lhs).instructions != (*rhs).instructions {
        return if (*lhs).instructions > (*rhs).instructions {
            -(1)
        } else {
            1
        };
    }
    if (*lhs).bank as i32 != (*rhs).bank as i32 {
        return if ((*lhs).bank as i32) < (*rhs).bank as i32 {
            -(1)
        } else {
            1
        };
    }
    if (*lhs).addr as i32 != (*rhs).addr as i32 {
        return if ((*lhs).addr as i32) < (*rhs).addr as i32 {
            -(1)
        } else {
            1
        };
    }
    return 0;
}
unsafe extern "C" fn gbrt_sort_interpreter_hotspots(ctx: *mut GBContext) {
    if ctx.is_null() {
        return;
    }
    let mut i: size_t = 1;
    while i < 16 {
        let mut candidate: GBInterpreterHotspot = (*ctx).interpreter_hotspots[i as usize];
        let mut j: size_t = i;
        while j > 0
            && gbrt_compare_hotspots_desc(
                &raw mut candidate,
                (&raw mut (*ctx).interpreter_hotspots as *mut GBInterpreterHotspot)
                    .offset(j.wrapping_sub(1) as isize)
                    as *mut GBInterpreterHotspot,
            ) < 0
        {
            (*ctx).interpreter_hotspots[j as usize] =
                (*ctx).interpreter_hotspots[j.wrapping_sub(1) as usize];
            j = j.wrapping_sub(1);
        }
        (*ctx).interpreter_hotspots[j as usize] = candidate;
        i = i.wrapping_add(1);
    }
}
unsafe extern "C" fn gbrt_find_or_allocate_interpreter_hotspot(
    ctx: *mut GBContext,
    bank: u16,
    addr: u16,
) -> size_t {
    let mut replacement: size_t = 0;
    let mut i: size_t = 0;
    while i < 16 {
        let hotspot: *mut GBInterpreterHotspot =
            (&raw mut (*ctx).interpreter_hotspots as *mut GBInterpreterHotspot).offset(i as isize)
                as *mut GBInterpreterHotspot;
        if (*hotspot).valid as i32 != 0
            && (*hotspot).bank as i32 == bank as i32
            && (*hotspot).addr as i32 == addr as i32
        {
            return i;
        }
        if (*hotspot).valid == 0 {
            (*hotspot).valid = 1;
            (*hotspot).bank = bank;
            (*hotspot).addr = addr;
            (*hotspot).entries = 0;
            (*hotspot).instructions = 0;
            (*hotspot).cycles = 0;
            (*hotspot).last_frame = 0;
            return i;
        }
        if gbrt_compare_hotspots_desc(
            hotspot,
            (&raw mut (*ctx).interpreter_hotspots as *mut GBInterpreterHotspot)
                .offset(replacement as isize) as *mut GBInterpreterHotspot,
        ) > 0
        {
            replacement = i;
        }
        i = i.wrapping_add(1);
    }
    memset(
        (&raw mut (*ctx).interpreter_hotspots as *mut GBInterpreterHotspot)
            .offset(replacement as isize) as *mut GBInterpreterHotspot
            as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<GBInterpreterHotspot>() as size_t,
    );
    (*ctx).interpreter_hotspots[replacement as usize].valid = 1;
    (*ctx).interpreter_hotspots[replacement as usize].bank = bank;
    (*ctx).interpreter_hotspots[replacement as usize].addr = addr;
    return replacement;
}
