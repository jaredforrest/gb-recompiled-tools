use super::{Addr, Engine, PAGE, State, length};

impl Engine<'_> {
    pub(super) fn follow(&mut self, addr: Addr, state: State, op: u8) {
        let (bank, pc) = addr;
        let next = (bank, pc + length(op));
        match op {
            _ if op & 0xc7 == 0xc7 => return self.restart(addr, state, op),
            0xc4 | 0xcc | 0xcd | 0xd4 | 0xdc => {
                self.direct(addr, state.without_regs(), true);
                self.queue.push_back((next, state.without_regs()));
                return;
            }
            0xc2 | 0xc3 | 0xca | 0xd2 | 0xda => self.direct(addr, state, false),
            0x18 | 0x20 | 0x28 | 0x30 | 0x38 => {
                let offset = self.rom.byte(bank, pc + 1) as i8;
                let target = (next.1 as u16).wrapping_add_signed(i16::from(offset));
                self.queue.push_back(((bank, target as usize), state));
            }
            0xe9 => return self.indirect(addr, state),
            _ => {}
        }
        if !matches!(op, 0xc9 | 0xd9 | 0xc3 | 0x18) {
            self.queue.push_back((next, state));
        }
    }

    fn infer(&mut self, addr: Addr) {
        self.diagnostics
            .insert(("uncertain_entry_point", addr, None));
    }

    fn direct(&mut self, addr: Addr, state: State, call: bool) {
        let (bank, pc) = addr;
        let target = self.rom.word(bank, pc + 1);
        let destination = state.mapper.bank(&self.rom, target).map(|b| (b, target));
        if let Some((b, _)) = destination {
            let probe = call || (PAGE..0x8000).contains(&target);
            if !probe || b == 0 || b == bank || self.rom.direct(b, target) {
                if !call && b != bank {
                    self.infer((b, target));
                }
                self.queue.push_back(((b, target), state));
                return;
            }
        }
        self.diagnostics
            .insert(("unresolved_direct_target", addr, destination));
    }

    fn restart(&mut self, (bank, pc): Addr, state: State, op: u8) {
        let vector = (op & 0x38) as usize;
        if self.rom.padding(vector) {
            return;
        }
        let Some(home) = state.mapper.bank(&self.rom, vector) else {
            return;
        };
        self.queue.push_back(((home, vector), state.without_regs()));
        if !self.rom.table(op) {
            self.queue.push_back(((bank, pc + 1), state));
            return;
        }
        for i in 0..64 {
            let target = self.rom.word(bank, pc + 1 + i * 2);
            if !(1..0x8000).contains(&target) {
                break;
            }
            if let Some(b) = state.mapper.bank(&self.rom, target)
                && self.rom.direct(b, target)
            {
                self.infer((b, target));
                self.queue.push_back(((b, target), self.rom.seed(Some(b))));
            }
        }
    }

    fn synthetic_return(&mut self, (bank, pc): Addr, state: State) {
        if pc == 0 {
            return;
        }
        let pair = match self.rom.byte(bank, pc - 1) {
            0xc5 => 0,
            0xd5 => 2,
            0xe5 => 4,
            _ => return,
        };
        let Some(target) = state.pair(pair).map(usize::from) else {
            return;
        };
        if let Some(b) = state.mapper.bank(&self.rom, target)
            && self.rom.direct(b, target)
        {
            self.queue.push_back(((b, target), state.without_regs()));
        }
    }

    fn indirect(&mut self, addr: Addr, state: State) {
        let (bank, pc) = addr;
        self.synthetic_return(addr, state);
        if let Some(target) = state.pair(4).map(usize::from) {
            let selected = state.mapper.bank(&self.rom, target);
            let b = selected.unwrap_or(0xffff);
            println!("[ANALYSIS] Resolved static JP HL at {bank:x}:{pc:x} -> {b:x}:{target:x}");
            if selected.is_some() {
                self.infer((b, target));
                self.queue.push_back(((b, target), state));
            }
            return;
        }
        for back in 1..=pc.min(9) {
            if self.rom.byte(bank, pc - back) == 0x26 {
                let high = self.rom.byte(bank, pc - back + 1);
                println!(
                    "[ANALYSIS] Heuristic: Found potential jump table at {high:x}00 near {bank:x}:{pc:x}"
                );
                if self.table_targets(high, state) {
                    return;
                }
            }
        }
        self.diagnostics
            .insert(("unresolved_indirect_jump", addr, None));
        println!("[ANALYSIS] Unresolved JP HL at {bank:x}:{pc:x}");
    }

    fn table_targets(&mut self, high: u8, state: State) -> bool {
        let start = usize::from(high) << 8;
        let before = self.queue.len();
        for i in (start..start + 256).step_by(2) {
            // This heuristic reads an unbanked page from the physical image.
            let Some(bytes) = self.rom.data.get(i..i + 2) else {
                break;
            };
            let target = u16::from_le_bytes([bytes[0], bytes[1]]) as usize;
            if (0x100..0x8000).contains(&target)
                && let Some(bank) = state.mapper.bank(&self.rom, target)
                && self.rom.code_len(bank, target) > 0
            {
                self.infer((bank, target));
                self.queue.push_back(((bank, target), state.without_regs()));
            }
        }
        self.queue.len() != before
    }
}
