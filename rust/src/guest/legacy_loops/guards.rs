#[inline]
unsafe fn wrong_fold_entry(c: *mut GBContext, p: *const GBPPU, battle: i32) -> bool {
    p.is_null()
        || (*c).config.model != GB_MODEL_DMG
        || i32::from((*c).mbc_type) != 0x13
        || i32::from((*c).wram_bank) != 1
        || (i32::from((*c).sp)) < 0xdf08
        || i32::from((*c).sp) > 0xe000
        || i32::from((*c).pc) != (if battle != 0 { 0x3872 } else { 0x38f6 })
        || i32::from((*p).scanline) >= 143
        || i32::from((*p).lcdc) & 0x80 == 0
        || i32::from((*p).lcd_startup_phase) != 0
}

#[inline]
unsafe fn fold_input_changed(h: *mut u8, w: *mut u8, keys: u32, held: u32) -> bool {
    keys == 15
        || *h.add(0x31) as u32 != keys
        || i32::from(*h.add(0x32)) != 0
        || i32::from(*h.add(0x33)) != 0
        || *h.add(0x34) as u32 != held
        || *h.add(0x55) == 0
        || i32::from(*w.add(0x1730)) & 32 != 0
}

#[inline]
unsafe fn fold_registers_changed(c: *mut GBContext, bank: u32, scratch: u32, s: *mut u8) -> bool {
    bank == 0
        || bank >= 64
        || (*c).rom_bank as u32 != bank
        || (*c).rom_bank_low as u32 != bank
        || (*c).bc.bytes().b as u32 != scratch
        || i32::from((*c).f_n) != 0
        || (*c).f_h == 0
        || i32::from((*c).f_c) != 0
        || *s.sub(3) as u32 != bank
}

#[inline]
unsafe fn menu_stack_changed(
    c: *mut GBContext,
    held: u32,
    h: *mut u8,
    keys: u32,
    s: *mut u8,
) -> bool {
    held & 3 != 0
        || i32::from((*c).af.bytes().a) != i32::from(*h.add(0x55))
        || i32::from((*c).af.bytes().f) != 0x20
        || i32::from((*c).f_z) != 0
        || (*c).de.word as u32 != keys
        || *s.sub(1) as i32 != 0x38
        || *s.sub(2) as i32 != 0xf9
        || *s.sub(4) as i32 != 0x20
        || *s.sub(5) as i32 != 1
        || *s.sub(6) as i32 != 0xa7
}

#[inline]
unsafe fn battle_state_changed(c: *mut GBContext, h: *mut u8, w: *mut u8, blank: bool) -> bool {
    i32::from((*c).af.bytes().a) != 0
        || i32::from((*c).af.bytes().f) != 0x80
        || (*c).f_z == 0
        || i32::from((*c).de.word) != 0x3e8d
        || i32::from((*c).hl.word) != 0x5a5f
        || i32::from(*h.add(0x35)) != 0
        || i32::from(*h.add(0x37)) != 0
        || i32::from(*w.add(0x109b)) != 0
        || !blank && ((i32::from(*h.add(0xb))) < 2 || i32::from(*w.add(0x4f2)) != 0xee)
}

#[inline]
unsafe fn battle_memory_changed(
    c: *mut GBContext,
    w: *mut u8,
    keys: u32,
    scratch: u32,
    bank: u32,
) -> bool {
    i32::from(*w.add(0x112b)) != 0
        || i32::from(*w.add(0xc4e)) != 0x2d
        || i32::from(*w.add(0xc4f)) != 0x5a
        || i32::from(*w.add(0xc50)) != 0x5f
        || i32::from(*w.add(0xc51)) != 0
        || *w.add(0xc52) as u32 != keys
        || *w.add(0xc53) as u32 != scratch
        || i32::from(*w.add(0xc54)) != i32::from((*c).bc.bytes().c)
        || *w.add(0xf12) as u32 != bank
        || i32::from(*w.add(0x10b7)) != 1
}

#[inline]
unsafe fn battle_stack_changed(s: *mut u8) -> bool {
    *s.sub(1) as i32 != 0x38
        || *s.sub(2) as i32 != 0x8b
        || *s.sub(4) as i32 != 0x80
        || *s.sub(5) as i32 != 0x3e
        || *s.sub(6) as i32 != 0x8d
        || *s.sub(7) as i32 != 1
        || *s.sub(8) as i32 != 0xa7
}
