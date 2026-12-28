// Legacy cartridge-specific entry points. Keep their PC and stack guards separate from generic loop recognition.
#[no_mangle]
pub unsafe extern "C" fn fold(c: *mut GBContext, battle: i32) {
    s3_commit(c);
    let p: *const GBPPU = (*c).ppu as *const GBPPU;
    if p.is_null()
        || (*c).config.model != GB_MODEL_DMG
        || i32::from((*c).mbc_type) != 0x13
        || i32::from((*c).wram_bank) != 1
        || (i32::from((*c).sp)) < 0xdf08
        || i32::from((*c).sp) > 0xe000
        || i32::from((*c).pc) != (if battle != 0 { 0x3872 } else { 0x38f6 })
        || i32::from((*p).scanline) >= 143
        || i32::from((*p).lcdc) & 0x80 == 0
        || i32::from((*p).lcd_startup_phase) != 0
        || i32::from((*c).frame_done) != 0
        || i32::from((*c).control.bytes.stopped) != 0
        || i32::from((*c).control.bytes.single_step_mode) != 0
        || i32::from((*c).halted) != 0
        || i32::from((*c).halt_bug) != 0
        || i32::from((*c).stop_mode_active) != 0
        || i32::from((*c).ime_pending) != 0
        || i32::from((*c).cgb_double_speed) != 0
        || gbrt_benchmark_fast_tick_enabled
        || gbrt_instruction_limit != 0
        || gbrt_trace_enabled
        || (*c).cycles != (*c).last_sync_cycles
        || !(*c).trace_file.is_null()
        || !(*c).ppu_trace_file.is_null()
        || i32::from((*c).dma.pending) != 0
        || i32::from((*c).dma.active) != 0
        || i32::from((*c).hdma.cpu_stall_cycles) != 0
        || i32::from((*c).serial_transfer.active) != 0
        || i32::from((*c).tima_reload_pending) != 0
        || i32::from(*(*c).io.add(7)) & 4 != 0
        || i32::from(*(*c).io.add(128)) & (2 | i32::from(*(*c).io.add(15)) & 31) != 0
    {
        return;
    }
    let mut budget = ((143 - i32::from((*p).scanline)) as u32).wrapping_mul(456);
    if (*c).run_cycle_budget != 0 {
        let used = (*c).cycles.wrapping_sub((*c).run_cycle_budget_start);
        if used >= (*c).run_cycle_budget {
            return;
        }
        let left = (*c).run_cycle_budget.wrapping_sub(used);
        if left < budget {
            budget = left;
        }
    }
    let blank: bool =
        battle != 0 && i32::from(*(*c).wram.add(0x4f2)) == 0x7f && *(*c).hram.add(0xb) == 0;
    let mask = *(*c).wram.add(0xd6b) as u32;
    let period = ((if battle != 0 {
        (if blank as i32 != 0 { 1356 } else { 1364 })
    } else {
        456
    }) + (if mask != 0 { 68 } else { 0 })) as u32;
    let mut n = budget.wrapping_sub(1).wrapping_div(period);
    if n == 0 {
        return;
    }
    let h = (*c).hram;
    let w = (*c).wram;
    let s = w.offset((i32::from((*c).sp) - 0xc000) as isize);
    let bank = *h.add(0x38) as u32;
    let keys = *h.add(0x78) as u32;
    let held = keys & !mask;
    let scratch: u32 = if mask != 0 { mask ^ 255 } else { keys };
    if keys == 15
        || *h.add(0x31) as u32 != keys
        || i32::from(*h.add(0x32)) != 0
        || i32::from(*h.add(0x33)) != 0
        || *h.add(0x34) as u32 != held
        || *h.add(0x55) == 0
        || i32::from(*w.add(0x1730)) & 32 != 0
        || bank == 0
        || bank >= 64
        || (*c).rom_bank as u32 != bank
        || (*c).rom_bank_low as u32 != bank
        || (*c).bc.bytes().b as u32 != scratch
        || i32::from((*c).f_n) != 0
        || (*c).f_h == 0
        || i32::from((*c).f_c) != 0
        || *s.sub(3) as u32 != bank
    {
        return;
    }
    if battle == 0 {
        if held & 3 != 0
            || i32::from((*c).af.bytes().a) != i32::from(*h.add(0x55))
            || i32::from((*c).af.bytes().f) != 0x20
            || i32::from((*c).f_z) != 0
            || (*c).de.word as u32 != keys
            || *s.sub(1) as i32 != 0x38
            || *s.sub(2) as i32 != 0xf9
            || *s.sub(4) as i32 != 0x20
            || *s.sub(5) as i32 != 1
            || *s.sub(6) as i32 != 0xa7
        {
            return;
        }
    } else {
        if i32::from((*c).af.bytes().a) != 0
            || i32::from((*c).af.bytes().f) != 0x80
            || (*c).f_z == 0
            || i32::from((*c).de.word) != 0x3e8d
            || i32::from((*c).hl.word) != 0x5a5f
            || i32::from(*h.add(0x35)) != 0
            || i32::from(*h.add(0x37)) != 0
            || i32::from(*w.add(0x109b)) != 0
            || !blank && ((i32::from(*h.add(0xb))) < 2 || i32::from(*w.add(0x4f2)) != 0xee)
            || i32::from(*w.add(0x112b)) != 0
            || i32::from(*w.add(0xc4e)) != 0x2d
            || i32::from(*w.add(0xc4f)) != 0x5a
            || i32::from(*w.add(0xc50)) != 0x5f
            || i32::from(*w.add(0xc51)) != 0
            || *w.add(0xc52) as u32 != keys
            || *w.add(0xc53) as u32 != scratch
            || i32::from(*w.add(0xc54)) != i32::from((*c).bc.bytes().c)
            || *w.add(0xf12) as u32 != bank
            || i32::from(*w.add(0x10b7)) != 1
            || *s.sub(1) as i32 != 0x38
            || *s.sub(2) as i32 != 0x8b
            || *s.sub(4) as i32 != 0x80
            || *s.sub(5) as i32 != 0x3e
            || *s.sub(6) as i32 != 0x8d
            || *s.sub(7) as i32 != 1
            || *s.sub(8) as i32 != 0xa7
        {
            return;
        }
        if !blank {
            if n >= *h.add(0xb) as u32 {
                n = (i32::from(*h.add(0xb)) - 1) as u32;
            }
            let counter = &mut *h.add(0xb);
            *counter = (*counter as u32).wrapping_sub(n) as u8;
        }
    }
    gb_tick(c, (n).wrapping_mul(period));
}
#[no_mangle]
pub unsafe extern "C" fn s3_startup(c: *mut GBContext, fill: i32) {
    if (*c).pc == (if fill != 0 { 0x36e2 } else { 0x614d }) && (fill != 0 || (*c).rom_bank == 0x1c)
    {
        batch_counter(c, fill);
    } else {
        s3_commit(c)
    }
}
