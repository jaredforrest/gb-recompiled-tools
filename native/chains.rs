// Exercise the same three straight-line examples as the legacy fusion fixture.
// The Rust emitter links adjacent instructions while a CPU window is reserved.
use super::super::{gb_interpret, s3_cpu, s3_leave};
use super::{cartridge, compare, Pair, Random};

unsafe fn check_group(pair: &Pair, start: u16, count: usize, stop: bool) {
    let a = pair.compiled;
    let b = pair.reference;
    for c in [a, b] {
        // The first group adds BC to HL before a store. Bound both operands
        // so that even the resulting destination remains ordinary DMG WRAM.
        (*c).hl.word = 0xc000 | ((*c).hl.word & 1023);
        let low = (*c).bc.word as u8;
        (*c).bc.word = u16::from_le_bytes([low, low.wrapping_neg()]);
        (*c).control.stop_or_step = 0;
        (*c).control.bytes.single_step_mode = u8::from(stop || c == b);
        (*c).safe_ticks = 128;
        s3_cpu.owner = c;
        s3_cpu.span = 128;
        if c == a {
            assert_eq!(cartridge::extra_rom(c, 0, start.into()), 1);
        } else {
            for _ in 0..if stop { 1 } else { count } {
                gb_interpret(c, (*c).pc);
            }
        }
        assert!(
            (*c).safe_ticks > 0 && (*c).safe_ticks < 128,
            "start={start:x}, stop={stop}, native={}, pc={:x} ticks={}",
            c == a,
            (*c).pc,
            (*c).safe_ticks
        );
        s3_leave(c);
        (*c).control.bytes.single_step_mode = 0;
    }
    compare::check(a, b, false);
}

pub(super) unsafe fn exercise(pair: &Pair) {
    let mut rng = Random(241);
    for (start, count) in [(0x500, 7), (0x510, 5), (0x520, 7)] {
        for trial in 0..1024 {
            pair.prepare(0, start, &mut rng);
            check_group(pair, start, count, trial % 2 == 0);
        }
    }
    println!("3 instruction groups, 1536 chains and 1536 single-step exits passed");
}
