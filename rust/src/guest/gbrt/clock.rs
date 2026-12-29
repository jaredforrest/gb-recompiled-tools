unsafe extern "C" fn gb_rtc_tick(ctx: *mut GBContext, cycles: u32) {
    if !(*ctx).rtc.active {
        return;
    }
    (*ctx).rtc.last_time = (*ctx).rtc.last_time.wrapping_add(cycles as u64);
    while (*ctx).rtc.last_time >= 4194304 {
        (*ctx).rtc.last_time = (*ctx).rtc.last_time.wrapping_sub(4194304);
        advance_clock_second(ctx);
    }
}

#[inline]
unsafe fn advance_clock_second(ctx: *mut GBContext) {
    (*ctx).rtc.s = (*ctx).rtc.s.wrapping_add(1);
    if (*ctx).rtc.s as i32 >= 60 {
        (*ctx).rtc.s = 0;
        (*ctx).rtc.m = (*ctx).rtc.m.wrapping_add(1);
        if (*ctx).rtc.m as i32 >= 60 {
            (*ctx).rtc.m = 0;
            (*ctx).rtc.h = (*ctx).rtc.h.wrapping_add(1);
            if (*ctx).rtc.h as i32 >= 24 {
                (*ctx).rtc.h = 0;
                let mut d: u16 = ((*ctx).rtc.dl as i32 | ((*ctx).rtc.dh as i32 & 1) << 8) as u16;
                d = d.wrapping_add(1);
                (*ctx).rtc.dl = (d as i32 & 0xff) as u8;
                if d as i32 > 0x1ff {
                    (*ctx).rtc.dh = ((*ctx).rtc.dh as i32 | 0x80) as u8;
                    (*ctx).rtc.dh = ((*ctx).rtc.dh as i32 & 0xfe) as u8;
                } else {
                    (*ctx).rtc.dh = ((*ctx).rtc.dh as i32 & 0xfe | d as i32 >> 8 & 1) as u8;
                }
            }
        }
    }
}
