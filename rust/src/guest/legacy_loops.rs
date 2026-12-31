// Legacy cartridge-specific entry points. Keep their PC and stack guards separate from generic loop recognition.
#[no_mangle]
pub unsafe extern "C" fn fold(c: *mut GBContext, battle: i32) {
    commit_at!(c, app::barriers::FOLD);
    let p: *const GBPPU = (*c).ppu as *const GBPPU;
    if wrong_fold_entry(c, p, battle)
        || loop_cpu_blocked(c)
        || loop_devices_busy(c)
        || i32::from(*(*c).io.add(128)) & (2 | i32::from(*(*c).io.add(15)) & 31) != 0
    {
        return;
    }
    let Some(budget) = fold_budget(c, p) else {
        return;
    };
    let (blank, mask, period) = fold_period(c, battle);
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
    if fold_input_changed(h, w, keys, held) || fold_registers_changed(c, bank, scratch, s) {
        return;
    }
    if battle == 0 {
        if menu_stack_changed(c, held, h, keys, s) {
            return;
        }
    } else {
        if battle_state_changed(c, h, w, blank)
            || battle_memory_changed(c, w, keys, scratch, bank)
            || battle_stack_changed(s)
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
        commit_at!(c, app::barriers::STARTUP)
    }
}

#[inline]
unsafe fn fold_budget(c: *mut GBContext, p: *const GBPPU) -> Option<u32> {
    let mut budget = ((143 - i32::from((*p).scanline)) as u32).wrapping_mul(456);
    if (*c).run_cycle_budget != 0 {
        let used = (*c).cycles.wrapping_sub((*c).run_cycle_budget_start);
        if used >= (*c).run_cycle_budget {
            return None;
        }
        let left = (*c).run_cycle_budget.wrapping_sub(used);
        if left < budget {
            budget = left;
        }
    }
    Some(budget)
}

#[inline]
unsafe fn fold_period(c: *mut GBContext, battle: i32) -> (bool, u32, u32) {
    let blank: bool =
        battle != 0 && i32::from(*(*c).wram.add(0x4f2)) == 0x7f && *(*c).hram.add(0xb) == 0;
    let mask = *(*c).wram.add(0xd6b) as u32;
    let period = ((if battle != 0 {
        (if blank as i32 != 0 { 1356 } else { 1364 })
    } else {
        456
    }) + (if mask != 0 { 68 } else { 0 })) as u32;
    (blank, mask, period)
}
include!("legacy_loops/guards.rs");
