#[inline]
unsafe fn boot_registers(ctx: *mut GBContext) {
    if (*ctx).config.model == GB_MODEL_DMG {
        super::audio::dmg_boot_audio((*ctx).apu);
    }
    (*ctx).pc = 0x100;
    (*ctx).sp = 0xfffe;
    if gb_is_cgb_mode(ctx) {
        (*ctx).af.word = 0x1180;
        (*ctx).bc.word = 0;
        (*ctx).de.word = 0xff56;
        (*ctx).hl.word = 0xd;
        (*ctx).div_counter = 0;
    } else if gb_is_cgb_compat_mode(ctx) {
        let compat_b: u8 = gb_compute_cgb_compat_b(ctx);
        (*ctx).af.word = 0x1180;
        (*ctx).bc.word = compat_b as u16;
        (*ctx).de.word = 0x8;
        (*ctx).hl.word = (if compat_b as i32 == 0x43 || compat_b as i32 == 0x58 {
            0x991a
        } else {
            0x7c
        }) as u16;
        (*ctx).div_counter = 0;
    } else {
        (*ctx).af.word = 0x1b0;
        (*ctx).bc.word = 0x13;
        (*ctx).de.word = 0xd8;
        (*ctx).hl.word = 0x14d;
        (*ctx).div_counter = 0xabcc;
    }
    (*ctx).unpack_flags();
}

#[inline]
unsafe fn boot_ports(ctx: *mut GBContext) {
    *(*ctx).io.add(0) = 0xcf;
    *(*ctx).io.add(0x1) = 0;
    *(*ctx).io.add(0x2) = (if gb_is_cgb_hardware(ctx) as i32 != 0 {
        0x7f
    } else {
        0x7e
    }) as u8;
    *(*ctx).io.add(0x4) = ((*ctx).div_counter as i32 >> 8) as u8;
    *(*ctx).io.add(0x5) = 0;
    *(*ctx).io.add(0x6) = 0;
    *(*ctx).io.add(0x7) = 0xf8;
    *(*ctx).io.add(0xf) = 0xe1;
    *(*ctx).io.add(0x10) = 0x80;
    *(*ctx).io.add(0x11) = 0xbf;
    *(*ctx).io.add(0x12) = 0xf3;
    *(*ctx).io.add(0x13) = 0xff;
    *(*ctx).io.add(0x14) = 0xbf;
    *(*ctx).io.add(0x16) = 0x3f;
    *(*ctx).io.add(0x17) = 0;
    *(*ctx).io.add(0x18) = 0xff;
    *(*ctx).io.add(0x19) = 0xbf;
    *(*ctx).io.add(0x1a) = 0x7f;
    *(*ctx).io.add(0x1b) = 0xff;
    *(*ctx).io.add(0x1c) = 0x9f;
    *(*ctx).io.add(0x1d) = 0xff;
    *(*ctx).io.add(0x1e) = 0xbf;
    *(*ctx).io.add(0x20) = 0xff;
    *(*ctx).io.add(0x21) = 0;
    *(*ctx).io.add(0x22) = 0;
    *(*ctx).io.add(0x23) = 0xbf;
    *(*ctx).io.add(0x24) = 0x77;
    *(*ctx).io.add(0x25) = 0xf3;
    *(*ctx).io.add(0x26) = 0xf1;
    *(*ctx).io.add(0x46) = (if gb_is_cgb_hardware(ctx) as i32 != 0 {
        0
    } else {
        0xff
    }) as u8;
    if gb_is_cgb_hardware(ctx) {
        *(*ctx).io.add(0x4d) = 0x7e;
        *(*ctx).io.add(0x4f) = 0xfe;
        *(*ctx).io.add(0x51) = 0xff;
        *(*ctx).io.add(0x52) = 0xff;
        *(*ctx).io.add(0x53) = 0xff;
        *(*ctx).io.add(0x54) = 0xff;
        *(*ctx).io.add(0x55) = 0xff;
        *(*ctx).io.add(0x56) = 0x3e;
        *(*ctx).io.add(0x68) = 0xc0;
        *(*ctx).io.add(0x6a) = 0xc0;
        *(*ctx).io.add(0x70) = 0xf8;
    }
    *(*ctx).io.add(0x80) = 0;
}
