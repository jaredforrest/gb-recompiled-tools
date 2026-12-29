//! Bank-aware control flow and speculative ROM analysis, ported from
//! arcanite24/gb-recompiled 9150f87 (MIT, see LICENSE). The order of
//! discovery is observable in sites.csv. Keep the queue FIFO and seeds sorted.
mod branches;
mod candidates;
mod mapper;
mod registers;
mod seeds;
#[cfg(test)]
mod tests;

use super::{PAGE, analysis::valid, discovery::length};
use std::collections::{BTreeSet, HashMap, VecDeque, hash_map::Entry};

type Addr = (usize, usize);
type Diagnostic = (&'static str, Addr, Option<Addr>);

pub(super) struct Analysis {
    pub sites: Vec<Addr>,
    pub diagnostics: Vec<String>,
}

#[derive(Clone, Copy, Default, PartialEq)]
struct State {
    regs: [Option<u16>; 8], // B C D E H L SP A, in opcode order.
    mapper: mapper::Mapper,
}

impl State {
    fn without_regs(self) -> Self {
        Self {
            mapper: self.mapper,
            ..Self::default()
        }
    }

    // A second incoming edge can invalidate a known register but cannot
    // assign a new constant, so even loops converge.
    fn join(&mut self, other: Self) -> bool {
        let before = *self;
        for (reg, new) in self.regs.iter_mut().zip(other.regs) {
            if *reg != new {
                *reg = None;
            }
        }
        self.mapper.join(other.mapper);
        before != *self
    }
}

struct Rom<'a> {
    data: &'a [u8],
    banks: usize,
    mbc: u8,
    shift: usize,
}

impl Rom<'_> {
    fn byte(&self, bank: usize, pc: usize) -> u8 {
        if pc >= 0x8000 {
            return 0xff;
        }
        self.data
            .get(bank * PAGE + pc % PAGE)
            .copied()
            .unwrap_or(0xff)
    }

    fn word(&self, bank: usize, pc: usize) -> usize {
        u16::from_le_bytes([self.byte(bank, pc), self.byte(bank, pc + 1)]) as usize
    }

    fn padding(&self, vector: usize) -> bool {
        self.data[vector..vector + 8].iter().all(|&b| b == 0xff)
    }

    fn table(&self, op: u8) -> bool {
        match op {
            0xc7 => self.data[..3] == [0xe1, 0xcf, 0xe9] && self.data[8] == 0x87,
            0xef => self.data[0x28..0x2a] == [0x87, 0xe1] && self.data[0x2a..0x40].contains(&0xe9),
            _ => false,
        }
    }
}

struct Engine<'a> {
    rom: Rom<'a>,
    queue: VecDeque<(Addr, State)>,
    inputs: HashMap<Addr, State>,
    sites: Vec<Addr>,
    diagnostics: BTreeSet<Diagnostic>,
}

impl Engine<'_> {
    fn drain(&mut self) {
        while let Some(((mut bank, pc), state)) = self.queue.pop_front() {
            if pc >= 0x8000 {
                continue;
            }
            if bank == 0 && pc >= PAGE {
                bank = 1;
            }
            if bank >= self.rom.data.len() / PAGE {
                continue;
            }
            let addr = (bank, pc);
            match self.inputs.entry(addr) {
                Entry::Vacant(entry) => {
                    entry.insert(state);
                    self.visit(addr, state, true);
                }
                Entry::Occupied(mut entry) => {
                    if entry.get_mut().join(state) {
                        let joined = *entry.get();
                        self.visit(addr, joined, false);
                    }
                }
            }
        }
    }

    fn visit(&mut self, addr: Addr, mut state: State, first: bool) {
        let (bank, pc) = addr;
        let op = self.rom.byte(bank, pc);
        if bank > 0 && op == 0xff && (1..16).all(|i| self.rom.byte(bank, pc + i) == 0xff) {
            return;
        }
        if !valid(op) {
            self.diagnostics
                .insert(("undefined_instruction", addr, None));
            println!("[ERROR] Undefined instruction at {bank:x}:{pc:x}");
            return;
        }
        if first {
            self.sites.push(addr);
        }
        state.execute(&self.rom, addr, op);
        self.follow(addr, state, op);
    }
}

fn diagnostic((kind, (bank, pc), _): Diagnostic) -> String {
    let status = match kind {
        "data_as_code_candidate" => "candidate",
        "uncertain_entry_point" => "inferred",
        _ => "unresolved",
    };
    format!("{bank},{pc},{kind},{status}")
}

pub(super) fn analyze(rom: &[u8], broad: bool) -> Analysis {
    let mut engine = Engine {
        rom: Rom::new(rom),
        queue: VecDeque::new(),
        inputs: HashMap::new(),
        sites: Vec::new(),
        diagnostics: BTreeSet::new(),
    };
    engine.seed(broad);
    engine.drain();
    if broad {
        engine.speculate();
        engine.drain();
    }
    Analysis {
        sites: engine.sites,
        diagnostics: engine.diagnostics.into_iter().map(diagnostic).collect(),
    }
}
