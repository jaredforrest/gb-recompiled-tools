//! Exercise instruction entry points with the same registers as the recompiler.
#[path = "../src/guest/state.rs"]
mod state;
use state::GBContext;

impl GBContext {
    fn new(a: u8, flags: u8) -> Self {
        // SAFETY: The zeroed context has no attached devices or callbacks. These
        // arithmetic entry points only access initialized register bytes.
        let mut cpu: Self = unsafe { core::mem::zeroed() };
        cpu.af.word = u16::from_be_bytes([a, flags << 4]);
        cpu.unpack_flags();
        cpu
    }
    fn state(&self) -> (u8, u8) {
        (
            self.af.bytes().a,
            self.f_z << 3 | self.f_n << 2 | self.f_h << 1 | self.f_c,
        )
    }
}
#[path = "../src/guest/alu.rs"]
mod alu;
use alu::*;
#[test]
fn decimal_adjust_matches_two_stage_reference() {
    for a in 0..=255u8 {
        for flags in 0..16 {
            let mut cpu = GBContext::new(a, flags);
            let mut v = i16::from(a);
            if flags & 4 == 0 {
                if flags & 2 != 0 || v & 15 > 9 {
                    v += 6;
                }
                if flags & 1 != 0 || v > 0x9f {
                    v += 96;
                }
            } else {
                if flags & 2 != 0 {
                    v = (v - 6) & 255;
                }
                if flags & 1 != 0 {
                    v -= 96;
                }
            }
            let expected = flags & 5 | u8::from(v & 256 != 0) | u8::from(v as u8 == 0) << 3;
            // SAFETY: DAA accesses only the local CPU accumulator and flag fields initialized by new.
            unsafe { gb_daa(&mut cpu) }
            assert_eq!(cpu.state(), (v as u8, expected));
        }
    }
}
#[test]
fn shifts_and_flags() {
    for v in 0..=255u8 {
        for carry in [0, 1] {
            for (index, op) in [
                gb_rlc, gb_rrc, gb_rl, gb_rr, gb_sla, gb_sra, gb_swap, gb_srl,
            ]
            .into_iter()
            .enumerate()
            {
                let mut cpu = GBContext::new(v, 14 | carry);
                let (value, out) = match index {
                    0 => (v << 1 | v >> 7, v >> 7),
                    1 => (v >> 1 | v << 7, v & 1),
                    2 => (v << 1 | carry, v >> 7),
                    3 => (v >> 1 | carry << 7, v & 1),
                    4 => (v << 1, v >> 7),
                    5 => (v >> 1 | v & 128, v & 1),
                    6 => (v >> 4 | v << 4, 0),
                    _ => (v >> 1, v & 1),
                };
                assert_eq!(unsafe { op(&mut cpu, v) }, value);
                assert_eq!(cpu.state(), (v, out | u8::from(value == 0) << 3));
            }
            for bit in 0..8 {
                let mut cpu = GBContext::new(v, 14 | carry);
                // SAFETY: The bit index is below eight and the flag register is exclusively borrowed.
                unsafe { gb_bit(&mut cpu, bit, v) }
                assert_eq!(
                    cpu.state(),
                    (v, 2 | carry | u8::from(v >> bit & 1 == 0) << 3)
                );
            }
        }
    }
}
