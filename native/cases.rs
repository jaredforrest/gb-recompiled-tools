// This module is linked into the generated guest for host tests only.
use super::super::state::GB_EXECUTION_GENERATED;
use super::{
    cartridge, gb_context_create, gb_context_destroy, gb_debug_step,
    gbrt_dispatch_fallback_tracking_enabled, GBContext, GB_EXECUTION_INTERPRETER,
};
#[path = "chains.rs"]
mod chains;
#[path = "compare.rs"]
mod compare;

struct Random(u32);
impl Random {
    fn sample(&mut self) -> u16 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 16) as u16
    }
}

unsafe fn create() -> *mut GBContext {
    let c = gb_context_create(cartridge::cart_default_config());
    assert!(!c.is_null());
    cartridge::cart_init(c);
    c
}

struct Pair {
    compiled: *mut GBContext,
    reference: *mut GBContext,
}

impl Pair {
    unsafe fn prepare(&self, bank: u16, pc: u16, rng: &mut Random) {
        let a = rng.sample() as u8;
        let [bc, de, hl] = [rng.sample(), rng.sample(), 0xc000 + (rng.sample() & 8191)];
        let flags = rng.sample() as u8 & 0xf0;
        for ptr in [self.compiled, self.reference] {
            let c = &mut *ptr;
            c.rom_bank = bank.max(1);
            c.rom_bank_low = c.rom_bank as u8;
            c.rom_bank_upper = (c.rom_bank >> 8) as u8;
            c.pc = pc;
            c.ime = 0;
            c.af.word = u16::from_le_bytes([flags, a]);
            c.unpack_flags();
            c.bc.word = bc;
            c.de.word = de;
            c.hl.word = hl;
            c.sp = 0xdff0;
        }
    }

    unsafe fn step(&self, trace: bool) {
        let a = self.compiled;
        let before = (*a).total_interpreter_instructions;
        let ticks = gb_debug_step(a, GB_EXECUTION_GENERATED);
        assert_ne!(ticks, 0);
        assert_eq!(
            ticks,
            gb_debug_step(self.reference, GB_EXECUTION_INTERPRETER)
        );
        assert_eq!((*a).used_dispatch_fallback, 0);
        assert_eq!(before, (*a).total_interpreter_instructions);
        compare::check(a, self.reference, trace);
    }
}

struct Arm {
    bank: u16,
    source: u16,
    first: u16,
    join: u16,
    length: u16,
}

unsafe fn trial(pair: &Pair, arm: &Arm, rng: &mut Random, branches: bool, trace: bool) -> u64 {
    pair.prepare(arm.bank, if branches { arm.source } else { arm.first }, rng);
    if branches {
        pair.step(trace);
        // The already observed successor need not be the arm's rejoin.
        // Both machines must agree on that successor, then this trial ends.
        if (*pair.compiled).pc != arm.first {
            return 1;
        }
    }
    for _ in 0..arm.length {
        pair.step(trace);
    }
    assert_eq!((*pair.compiled).pc, arm.join);
    u64::from(arm.length) + u64::from(branches)
}

unsafe fn arms(pair: &Pair, branches: bool, trace: bool, fixture: bool, rows: &[[u16; 6]]) {
    let mut rng = Random(187);
    let mut steps = 0;
    let mut count = 0u64;
    for &[bank, source, first, join, length, selected] in rows {
        if selected == 0 {
            continue;
        }
        assert!((1..=8).contains(&length) && first < join && join < 0x8000);
        let arm = Arm {
            bank,
            source,
            first,
            join,
            length,
        };
        count += 1;
        for _ in 0..1024 {
            steps += trial(pair, &arm, &mut rng, branches, trace);
        }
    }
    assert!(count > 0, "no selected arms");
    if fixture {
        assert_eq!(count, 16);
        assert_eq!(steps, if branches { 24547 } else { 16384 });
    }
    println!(
        "{count} arms, {} trials, {steps} steps passed",
        count * 1024
    );
}

unsafe fn sites(pair: &Pair, masks: &[u8]) {
    let mut rng = Random(997);
    let mut count = 0u64;
    for (index, mask) in masks.iter().copied().enumerate() {
        if mask == 0 {
            continue;
        }
        let bank = (index / 0x4000) as u16;
        let pc = (index % 0x4000) as u16 + if bank > 0 { 0x4000 } else { 0 };
        pair.prepare(bank, pc, &mut rng);
        pair.step(false);
        count += 1;
    }
    assert_eq!(count, 84);
    println!("{count} selected sites stepped without fallback");
}

unsafe fn verify_identity(rom: &[u8]) {
    assert!(cartridge::cart_matches(rom.as_ptr(), rom.len()));
    assert!(!cartridge::cart_matches(rom.as_ptr(), rom.len() - 1));
    let mut other = rom.to_vec();
    other[0x100] ^= 1;
    assert!(!cartridge::cart_matches(other.as_ptr(), other.len()));
    cartridge::rom_data = other.as_ptr();
    let rejected = create();
    assert_eq!((*rejected).control.bytes.stopped, 1);
    assert!((*rejected).rom.is_null());
    gb_context_destroy(rejected);
    cartridge::rom_data = std::ptr::null();
}

unsafe fn verify_fallback(pair: &Pair) {
    // A legal instruction outside the trace must take the interpreter path.
    pair.prepare(0, 0x200, &mut Random(19));
    let a = pair.compiled;
    let cost = gb_debug_step(a, GB_EXECUTION_GENERATED);
    assert_ne!(cost, 0);
    assert_eq!(
        cost,
        gb_debug_step(pair.reference, GB_EXECUTION_INTERPRETER)
    );
    assert_ne!((*a).used_dispatch_fallback, 0);
    compare::check(a, pair.reference, false);
}

pub unsafe fn run(rom: &[u8], rows: &[[u16; 6]], masks: Option<&[u8]>) {
    let mut strips: [[crate::ppu::Strip; 12]; 12] = core::mem::zeroed();
    for (i, row) in strips.iter_mut().enumerate() {
        crate::ppu::strip_mem[i] = row.as_mut_ptr().cast();
    }
    assert_eq!(rom.len(), cartridge::rom_size);
    verify_identity(rom);
    cartridge::rom_data = rom.as_ptr();
    gbrt_dispatch_fallback_tracking_enabled = true;
    let trace = std::env::var_os("GB_TRACE_STATES").is_some();
    for branches in [false, true] {
        let pair = Pair {
            compiled: create(),
            reference: create(),
        };
        arms(&pair, branches, trace, masks.is_some(), rows);
        if let (true, Some(masks)) = (branches, masks) {
            sites(&pair, masks);
            chains::exercise(&pair);
            verify_fallback(&pair);
        }
        gb_context_destroy(pair.compiled);
        gb_context_destroy(pair.reference);
    }
    crate::ppu::strip_mem = [std::ptr::null_mut(); 12];
    cartridge::rom_data = std::ptr::null();
}
