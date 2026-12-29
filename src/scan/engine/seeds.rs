use super::{Addr, BTreeSet, Engine, PAGE};

impl Engine<'_> {
    fn enqueue_seed(&mut self, addr: Addr) {
        let bank = match addr {
            (0, 0x100) => Some(1),
            (0, _) => None,
            (bank, _) => Some(bank),
        };
        self.queue.push_back((addr, self.rom.seed(bank)));
    }

    fn pointer(&mut self, entries: &mut BTreeSet<Addr>, addr: Addr) {
        if !entries.contains(&addr) && self.rom.direct(addr.0, addr.1) {
            entries.insert(addr);
            self.enqueue_seed(addr);
        }
    }

    fn pointers(&mut self, entries: &mut BTreeSet<Addr>) {
        for bank in 0..self.rom.banks.min(self.rom.data.len() / PAGE) {
            let scan = if bank == 0 {
                0x150..0x3ffe
            } else {
                0x4000..0x7ffe
            };
            for pc in scan {
                let target = self.rom.word(bank, pc);
                match target {
                    0x150..0x4000 => self.pointer(entries, (0, target)),
                    0x4000..0x8000 if bank == 0 => self.probe_banks(entries, target),
                    0x4000..0x8000 => self.pointer(entries, (bank, target)),
                    _ => {}
                }
            }
        }
    }

    fn probe_banks(&mut self, entries: &mut BTreeSet<Addr>, target: usize) {
        for bank in 1..self.rom.banks.min(self.rom.data.len() / PAGE) {
            self.pointer(entries, (bank, target));
        }
    }

    pub(super) fn seed(&mut self, broad: bool) {
        let mut entries = BTreeSet::new();
        self.pointers(&mut entries);
        let skip = self.rom.table(0xef) && self.rom.data[0x30..0x38].contains(&0xe9);
        for v in (0..0x40).step_by(8) {
            if !(self.rom.padding(v) || v == 0x30 && skip) {
                entries.insert((0, v));
            }
        }
        entries.extend([0x40, 0x48, 0x50, 0x58, 0x60, 0x100].map(|pc| (0, pc)));
        for &addr in &entries {
            self.enqueue_seed(addr);
        }
        if broad && self.rom.mbc != 0 {
            let banks = self.rom.banks.max(2);
            eprintln!("Analyzing all {banks} banks");
            for bank in 1..banks {
                self.bank_entries(bank, &mut entries);
            }
        }
    }

    fn bank_entries(&mut self, bank: usize, entries: &mut BTreeSet<Addr>) {
        let mut seeded = false;
        for pc in PAGE..PAGE + 8 {
            let start =
                pc == PAGE && (self.rom.direct(bank, pc) || self.rom.code_len(bank, pc) > 0);
            if start || self.rom.stub(bank, pc) {
                seeded = true;
                if entries.insert((bank, pc)) {
                    self.enqueue_seed((bank, pc));
                }
            }
        }
        if !seeded && self.rom.code_len(bank, PAGE + 1) > 0 && entries.insert((bank, PAGE + 1)) {
            self.enqueue_seed((bank, PAGE + 1));
        }
    }

    pub(super) fn speculate(&mut self) {
        // All candidates depend only on immutable ROM bytes. Newly visited
        // instructions can only reduce the remaining set, so one pass suffices.
        for bank in 0..self.rom.banks.max(2).min(self.rom.data.len() / PAGE) {
            let start = if bank == 0 { 0 } else { PAGE };
            let mut pc = start;
            while pc < start + PAGE {
                let addr = (bank, pc);
                if self.inputs.contains_key(&addr) || matches!(self.rom.byte(bank, pc), 0 | 0xff) {
                    pc += 1;
                    continue;
                }
                let len = self.rom.code_len(bank, pc);
                if len > 0 {
                    self.diagnostics
                        .insert(("data_as_code_candidate", addr, None));
                    self.enqueue_seed(addr);
                }
                pc += len.max(1);
            }
        }
    }
}
