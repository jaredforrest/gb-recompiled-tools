// Scan key/value pairs. A match or sentinel must execute normally to take its exit branch.
#[no_mangle]
pub unsafe extern "C" fn s3_scan_pairs(c: *mut GBContext) {
    if s3_cpu.owner != c || i32::from((*c).wram_bank) != 1 {
        return;
    }
    while ((*c).hl.word as u32).wrapping_sub(0xc000) < 8191 && (*c).safe_ticks > 48 {
        let src = (*c)
            .wram
            .offset((i32::from((*c).hl.word) - 0xc000) as isize);
        if i32::from(*src.add(0)) == 255
            || i32::from(*src.add(0)) == i32::from((*c).bc.bytes().b)
            || !s3_take(c, 48)
        {
            return;
        }
        (*c).af.bytes_mut().a = *src.add(0);
        gb_cp8(c, (*c).bc.bytes().b);
        (*c).af.bytes_mut().a = *src.add(1);
        (*c).hl.word = (i32::from((*c).hl.word) + 2) as u16;
    }
}
#[no_mangle]
pub unsafe extern "C" fn gb_fuse_reserve(c: *mut GBContext, n: u32) -> i32 {
    i32::from(s3_take(c, n))
}
