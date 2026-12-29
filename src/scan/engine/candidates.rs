//! Heuristics used when the analyzer has no trace to distinguish code from data.
use super::super::analysis::control;
use super::{Rom, length, valid};

impl Rom<'_> {
    fn varied(&self, bank: usize, pc: usize) -> bool {
        if pc + 48 > 0x8000 {
            return false;
        }
        let mut counts = [0u8; 256];
        for i in pc..pc + 48 {
            counts[self.byte(bank, i) as usize] += 1;
        }
        let entropy = counts
            .iter()
            .filter(|&&n| n > 0)
            .map(|&n| {
                let p = f64::from(n) / 48.0;
                -p * p.log2()
            })
            .sum::<f64>();
        (1.8..=7.6).contains(&entropy)
    }

    fn repeats(&self, bank: usize, pc: usize) -> bool {
        pc + 128 < 0x8000
            && (1..=8).any(|period| {
                (pc..pc + period * 16).all(|i| self.byte(bank, i) == self.byte(bank, i + period))
            })
    }

    // Every three-byte opcode in this decoder has a 16-bit address or register
    // immediate. Echo RAM and the unusable range are poor evidence of code.
    fn plausible(&self, bank: usize, pc: usize, op: u8, nops: &mut usize) -> bool {
        *nops += usize::from(op == 0);
        valid(op)
            && *nops <= 4
            && (length(op) != 3
                || !matches!(self.word(bank, pc + 1), 0xe000..=0xfdff | 0xfea0..=0xfeff))
    }

    fn minimum_prefix(&self, op: u8) -> Option<usize> {
        match op {
            0xc9 | 0xd9 => Some(2),
            0x18 | 0xc3 | 0xe9 => Some(3),
            _ if op & 0xc7 == 0xc7 && self.table(op) => Some(1),
            _ => None,
        }
    }

    pub(super) fn code_len(&self, bank: usize, start: usize) -> usize {
        if !self.varied(bank, start) || self.repeats(bank, start) {
            return 0;
        }
        let mut pc = start;
        let mut nops = 0;
        for count in 0..64 {
            let op = self.byte(bank, pc);
            if !self.plausible(bank, pc, op, &mut nops) {
                break;
            }
            pc += length(op);
            if let Some(min) = self.minimum_prefix(op) {
                return if count >= min { pc - start } else { 0 };
            }
            if pc >= 0x8000 || suspicious(op, count) {
                break;
            }
        }
        0
    }

    fn prefix(&self, bank: usize, mut pc: usize) -> bool {
        let mut nops = 0;
        let mut seen = false;
        for count in 0..8 {
            if pc >= 0x8000 {
                return count >= 5 && seen;
            }
            let op = self.byte(bank, pc);
            if !self.plausible(bank, pc, op, &mut nops) {
                return false;
            }
            let kind = control(op);
            seen |= kind.is_some();
            if kind == Some("return") || self.minimum_prefix(op).is_some() {
                return true;
            }
            pc += length(op);
        }
        seen
    }

    pub(super) fn direct(&self, bank: usize, pc: usize) -> bool {
        if pc >= 0x8000 {
            return false;
        }
        let op = self.byte(bank, pc);
        if matches!(op, 0 | 0xff)
            && pc + 8 <= 0x8000
            && (pc + 1..pc + 8).all(|i| self.byte(bank, i) == op)
        {
            return false;
        }
        valid(op)
            && (control(op).is_some() || self.prefix(bank, pc) || self.code_len(bank, pc) != 0)
    }

    pub(super) fn stub(&self, bank: usize, pc: usize) -> bool {
        control(self.byte(bank, pc)).is_some() && self.direct(bank, pc)
    }
}

fn suspicious(op: u8, count: usize) -> bool {
    match op {
        0x27 | 0x2f | 0x37 | 0x3f => count < 4,
        0xc7 | 0xff => count < 2,
        _ => false,
    }
}
