#[no_mangle]
pub unsafe extern "C" fn sys_rows(c: *mut GBContext, words: u32, copies: u32, adjust: u32) -> i32 {
    if s3_cpu.owner != c
        || i32::from((*c).wram_bank) != 1
        || !s3_cpu.vram_safe
        || i32::from((*c).vram_bank) != 0
        || i32::from((*c).ime_pending) != 0
    {
        return 0;
    }
    let width = 2u32.wrapping_mul(words).wrapping_mul(copies);
    let ticks = 12u32
        .wrapping_mul(words)
        .wrapping_add(12u32.wrapping_mul(width))
        .wrapping_sub(4)
        .wrapping_add((if adjust != 0 { 28 } else { 8 }) as u32)
        .wrapping_add(4);
    while ((*c).sp as u32).wrapping_sub(0xc000) <= 8192u32.wrapping_sub(2u32.wrapping_mul(words))
        && ((*c).hl.word as u32).wrapping_sub(0x8000) <= 8192u32.wrapping_sub(width)
        && ((*c).hl.bytes().l as u32).wrapping_add(width) <= 256
    {
        let cost: u32 = ticks.wrapping_add(
            (if i32::from((*c).bc.bytes().b) == 1 {
                8
            } else {
                12
            }) as u32,
        );
        if !s3_take(c, cost) {
            break;
        }
        copy_video_row(c, words, copies, width);
        if adjust != 0 {
            (*c).af.bytes_mut().a = adjust as u8;
            gb_add8(c, (*c).hl.bytes().l);
            (*c).hl.bytes_mut().l = (*c).af.bytes().a;
            if (*c).f_c != 0 {
                (*c).hl.bytes_mut().h = (*c).hl.bytes().h.wrapping_add(1);
            }
        } else {
            (*c).hl.word = (*c).hl.word.wrapping_add(1);
        }
        (*c).bc.bytes_mut().b = gb_dec8(c, (*c).bc.bytes().b);
        if (*c).bc.bytes().b == 0 {
            return 1;
        }
    }
    0
}

#[inline]
unsafe fn copy_video_row(c: *mut GBContext, words: u32, copies: u32, width: u32) {
    let mut off = (i32::from((*c).hl.word) - 0x8000) as u32;
    let src = (*c).wram.offset((i32::from((*c).sp) - 0xc000) as isize);
    // One or two consecutive stores per popped byte.
    let mut j: u32 = 0;
    while j < width {
        let pixel_byte: u8 = *src.offset(j.wrapping_div(copies) as isize);
        if *(*c).vram.offset(off as isize) as i32 != pixel_byte as i32 {
            video_changed(c, off);
            *(*c).vram.offset(off as isize) = pixel_byte;
        }
        j = j.wrapping_add(1);
        off = off.wrapping_add(1);
    }
    (*c).de.word = (*src.offset(2u32.wrapping_mul(words).wrapping_sub(2) as isize) as i32
        | (*src.offset(2u32.wrapping_mul(words).wrapping_sub(1) as isize) as i32) << 8)
        as u16;
    (*c).sp = ((*c).sp as u32).wrapping_add(2u32.wrapping_mul(words)) as u16;
    (*c).hl.word = ((*c).hl.word as u32).wrapping_add(width.wrapping_sub(1)) as u16;
}
