// Legacy bank-one record path. The generic compiler emits records for matching instruction sequences.
#[no_mangle]
pub unsafe extern "C" fn s3_sprite_list(c: *mut GBContext) -> i32 {
    if sprite_bank_unavailable(c) {
        return 0;
    }
    while ((*c).hl.word as u32).wrapping_sub(0x4000) < 0x3ffe
        && ((*c).bc.word as u32).wrapping_sub(0x4000) < 0x4000
        && ((*c).de.word as u32).wrapping_sub(0xc300) <= 156
    {
        let src = (*c).rom.offset(i32::from((*c).hl.word) as isize);
        let tile = (i32::from(*(*c).wram.add(0x15cd)) >> 4) as u32;
        let mut flags = *src.add(2) as u32;
        let combine = flags & 2;
        if combine != 0 {
            flags |= *(*c).hram.add(0x14) as u32;
        }
        let cost = (312 - (if tile == 11 { 16 } else { 0 }) + (if combine != 0 { 16 } else { 0 })
            - (if flags & 1 != 0 { 4 } else { 0 })) as u32;
        if !s3_take(c, cost) {
            return 0;
        }
        let out = (*c)
            .wram
            .offset((i32::from((*c).de.word) - 0xc000) as isize);
        *out.add(0) = (i32::from(*(*c).hram.add(0x12)) + 16 + i32::from(*src.add(0))) as u8;
        *out.add(1) = (i32::from(*(*c).hram.add(0x11)) + 8 + i32::from(*src.add(1))) as u8;
        let sum: u32 = (if tile == 11 {
            124
        } else {
            12u32.wrapping_mul(tile)
        })
        .wrapping_add(*(*c).rom.offset((*c).bc.word as isize) as u32);
        (*c).bc.word = (*c).bc.word.wrapping_add(1);
        *(*c).wram.offset((i32::from((*c).sp) - 0xc001) as isize) = (*c).bc.bytes().b;
        *(*c).wram.offset((i32::from((*c).sp) - 0xc002) as isize) = (*c).bc.bytes().c;
        *out.add(2) = sum as u8;
        (*c).af.bytes_mut().a = flags as u8;
        *out.add(3) = (*c).af.bytes().a;
        (*c).hl.word = (i32::from((*c).hl.word) + 3) as u16;
        (*c).de.bytes_mut().e = (i32::from((*c).de.bytes().e) + 4) as u8;
        (*c).f_c = (combine == 0 && sum > 255) as i32 as u8;
        gb_bit(c, 0, (*c).af.bytes().a);
        if (*c).f_z == 0 {
            (*c).pc = 0x4baa;
            return 1;
        }
    }
    0
}

#[inline]
unsafe fn sprite_bank_unavailable(c: *mut GBContext) -> bool {
    s3_cpu.owner != c
        || (*c).safe_ticks == 0
        || i32::from((*c).wram_bank) != 1
        || i32::from((*c).rom_bank) != 1
        || i32::from((*c).rom_bank_low) != 1
        || (i32::from((*c).sp)) < 0xdf02
        || i32::from((*c).sp) > 0xe000
}
