// Fuse one guarded interrupt return and the polling branch back to HALT.
// Decode only immutable bank zero. The untaken branch may contain
// arbitrary code. Never cache a guest HRAM value across iterations.
#[derive(Debug, Clone, Copy, PartialEq)]
struct IdlePath {
    test: u8,
    wait: u8,
    on_zero: bool,
    and_wait: bool,
    ticks: u32,
}

fn hram_slot(n: u8) -> Option<u8> {
    (0x80..=0xfe).contains(&n).then_some(n.wrapping_sub(0x80))
}

fn decode_idle(rom: &[u8], vector: usize, pc: usize) -> Option<IdlePath> {
    let [0x76, 0xf0, wait, op @ (0xa7 | 0xb7), 0x20, 0xfa, ..] = *rom.get(pc.checked_sub(1)?..)?
    else {
        return None;
    };
    let (handler, jump) = match *rom.get(vector..)? {
        [0xc3, l, h, ..] => (usize::from(u16::from_le_bytes([l, h])), 16),
        _ => (vector, 0),
    };
    // PUSH AF, LDH A,(n), test A, JR cc, POP AF, RETI.
    let [0xf5, 0xf0, test, 0xa7 | 0xb7, cc @ (0x20 | 0x28), offset, ..] = *rom.get(handler..)?
    else {
        return None;
    };
    let target = (handler + 6).checked_add_signed(offset as i8 as isize)?;
    if !rom.get(target..)?.starts_with(&[0xf1, 0xd9]) {
        return None;
    }
    Some(IdlePath {
        test: hram_slot(test)?,
        wait: hram_slot(wait)?,
        on_zero: cc == 0x28,
        and_wait: op == 0xa7,
        // Entry, optional JP, handler, LDH/test/JR NZ, HALT.
        ticks: 20 + jump + (16 + 12 + 4 + 12 + 12 + 16) + (12 + 4 + 12 + 4),
    })
}

#[inline]
unsafe fn idle_path(c: *mut GBContext) -> Option<IdlePath> {
    if (*c).halted == 0
        || (*c).halt_bug != 0
        || (*c).stop_mode_active != 0
        || (*c).safe_ticks != 0
        || !compatible_window_cartridge(c)
        || (*c).sp.wrapping_sub(0xc004) > 0x1ffc
        || (*c).wram_bank != 1
        || !can_enter_irq(c)
        || capture_audio(c) == 0
    {
        return None;
    }
    let io = (*c).io;
    let pending = *io.add(15) & *io.add(128) & 31;
    if pending.count_ones() != 1 {
        return None;
    }
    let vector = 0x40 + pending.trailing_zeros() as usize * 8;
    let rom = core::slice::from_raw_parts((*c).rom, 0x4000);
    let path = decode_idle(rom, vector, usize::from((*c).pc))?;
    stable_registers(c, path).then_some(path)
}

#[inline(always)]
unsafe fn stable_registers(c: *const GBContext, path: IdlePath) -> bool {
    let tested = *(*c).hram.add(usize::from(path.test));
    let waited = *(*c).hram.add(usize::from(path.wait));
    if (tested == 0) != path.on_zero || waited == 0 {
        return false;
    }
    // Only fuse the fixed point. AF (including packed F) is restored by
    // POP AF and re-created by the polling loop. No register changes.
    let half = u8::from(path.and_wait);
    let packed = u16::from_be_bytes([waited, half << 5]);
    (*c).af.word == packed && (*c).f_h == half && (*c).f_z | (*c).f_n | (*c).f_c == 0
}

#[inline(never)]
unsafe fn service_idle(c: *mut GBContext, start: u32, max: u32) -> bool {
    let Some(path) = idle_path(c) else {
        return false;
    };
    let p = (*c).ppu.cast::<GBPPU>();
    let io = (*c).io;
    let mask = *io.add(15) & *io.add(128) & 31;
    let mut ran = false;
    // No DMA, serial, timer, tracing, callbacks into the guest, or LCD
    // transitions inside the handler. A single WRAM stack is observable
    // only after return. A new pending source exits the loop immediately.
    while (*p).mode == PPU_MODE_HBLANK
        && within_display_mode(p, path.ticks)
        && (max == 0 || max.saturating_sub((*c).cycles.wrapping_sub(start)) > path.ticks)
    {
        let stack = (*c).wram.add(usize::from((*c).sp - 0xc004));
        let [lo, hi] = (*c).pc.to_le_bytes();
        let [f, a] = (*c).af.word.to_le_bytes();
        stack.cast::<[u8; 4]>().write([f, a, lo, hi]);
        *io.add(15) &= !mask;
        (*c).control.bytes.stopped = 0;
        s3_step_cycles = s3_step_cycles.wrapping_add(path.ticks - 20);
        s3_tick_devices(c, path.ticks);
        ran = true;
        if (*c).frame_done != 0 || irq_pending(c) {
            break;
        }
        let wait = gb_halt_fast_forward_cycles(c, start, max);
        s3_halt_cycles = s3_halt_cycles.wrapping_add(wait);
        s3_tick_devices(c, wait);
        if (*c).frame_done != 0 || *io.add(15) & *io.add(128) & 31 != mask {
            break;
        }
    }
    ran
}

#[cfg(test)]
#[test]
fn decode_only_fixed_bank_poll_and_hram_guard() {
    let mut rom = [0u8; 0x4000];
    rom[0x50..0x53].copy_from_slice(&[0xc3, 0, 2]);
    rom[0x200..0x206].copy_from_slice(&[0xf5, 0xf0, 0x82, 0xb7, 0x20, 5]);
    rom[0x20b..0x20d].copy_from_slice(&[0xf1, 0xd9]);
    rom[0x300..0x306].copy_from_slice(&[0x76, 0xf0, 0x80, 0xa7, 0x20, 0xfa]);
    let decode = |data: &[u8]| decode_idle(data, 0x50, 0x301);
    let path = decode(&rom).unwrap();
    assert_eq!(path.ticks, 140);
    assert_eq!((path.wait, path.test), (0, 2));
    assert!(path.and_wait && !path.on_zero);
    for (index, invalid) in [
        (0x52, 0x40),
        (0x202, 0xff),
        (0x205, 4),
        (0x20c, 0xc9),
        (0x302, 0x44),
        (0x305, 0xfb),
    ] {
        let old = core::mem::replace(&mut rom[index], invalid);
        assert!(decode(&rom).is_none());
        rom[index] = old;
    }
    assert!(decode(&rom[..0x305]).is_none());
    assert!(decode_idle(&rom, 0x50, 0).is_none());
}

#[cfg(test)]
#[test]
fn guard_reads_live_hram_and_both_flag_representations() {
    let path = IdlePath {
        test: 3,
        wait: 5,
        on_zero: true,
        and_wait: true,
        ticks: 140,
    };
    let mut hram = [0u8; 127];
    let mut c: GBContext = unsafe { core::mem::zeroed() };
    c.hram = hram.as_mut_ptr();
    c.af.word = 0x7220;
    c.f_h = 1;
    let ok = |c: &GBContext| unsafe { stable_registers(c, path) };
    assert!(!ok(&c));
    hram[5] = 0x72;
    assert!(ok(&c));
    hram[3] = 1;
    assert!(!ok(&c));
    hram[3] = 0;
    c.f_n = 1;
    assert!(!ok(&c));
    c.f_n = 0;
    c.af.word = 0x7200;
    assert!(!ok(&c));
}

#[cfg(test)]
#[path = "idle_tests.rs"]
mod idle_tests;
