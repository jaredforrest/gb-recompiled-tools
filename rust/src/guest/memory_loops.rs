// Scan key/value pairs. A match or sentinel must execute normally to take its exit branch.
#[no_mangle]
pub unsafe extern "C" fn s3_scan_pairs(c: *mut GBContext) {
    if s3_cpu.owner != c || (*c).wram_bank != 1 || (*c).ime_pending != 0 {
        return;
    }
    let start = (*c).hl.word.wrapping_sub(0xc000) as usize;
    let mut pos = start;
    let mut left = (*c).safe_ticks;
    let target = (*c).bc.bytes().b;
    let ram = (*c).wram;
    while pos < 8191 && left > 48 {
        let key = *ram.add(pos);
        if key == 255 || key == target {
            break;
        }
        pos += 2;
        left -= 48;
    }
    if pos != start {
        (*c).safe_ticks = left;
        (*c).hl.word = 0xc000 + pos as u16;
        (*c).af.bytes_mut().a = *ram.add(pos - 2);
        gb_cp8(c, target);
        (*c).af.bytes_mut().a = *ram.add(pos - 1);
    }
}

// LD (HL),B / ADD HL,DE / CP L / JR NZ. CP replaces all ADD flags.
unsafe fn gb_loop_stride_compare(c: *mut GBContext) {
    if (*c).wram_bank != 1 {
        return;
    }
    let mut hl = (*c).hl.word;
    let before = (*c).safe_ticks;
    while (0xc000..0xe000).contains(&hl) {
        let next = hl.wrapping_add((*c).de.word);
        if next as u8 == (*c).af.bytes().a || !s3_take(c, 32) {
            break;
        }
        *(*c).wram.add(usize::from(hl - 0xc000)) = (*c).bc.bytes().b;
        hl = next;
    }
    if before != (*c).safe_ticks {
        (*c).hl.word = hl;
        gb_cp8(c, hl as u8);
    }
}
#[no_mangle]
pub unsafe extern "C" fn gb_fuse_reserve(c: *mut GBContext, n: u32) -> i32 {
    i32::from(s3_take(c, n))
}
