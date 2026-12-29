use super::fusion::memory_prefix;
use super::*;
#[derive(Default)]
struct Batch {
    delta: i32,
    low: i32,
    high: i32,
    ram: bool,
    total: u32,
    fast: String,
    address_guard: String,
}
impl Batch {
    fn collect(run: &[Instruction], mode: Mode, tail: bool) -> (Self, usize) {
        let mut batch = Self::default();
        let mut index = 0;
        if cfg!(feature = "wram-fusion")
            && mode == Mode::Resident
            && (index + 1 < run.len() || tail)
        {
            if let Some((guard, access, cost)) = memory_prefix(run[index]) {
                batch.address_guard = guard;
                batch.fast = access;
                batch.total = cost;
                batch.ram = true;
                index += 1;
            }
        }
        while index < run.len() {
            let i = run[index];
            if !batch.append(i) {
                break;
            }
            index += 1;
            if changes_sp(i) {
                break;
            }
        }
        (batch, index)
    }
    fn append(&mut self, i: Instruction) -> bool {
        let Some((code, t)) = plain(i) else {
            return false;
        };
        if changes_sp(i) && (self.low < 0 || self.high > 0) {
            return false;
        }
        match i.op {
            0xc5 | 0xd5 | 0xe5 | 0xf5 => {
                self.delta -= 2;
                self.low = self.low.min(self.delta);
            }
            0xc1 | 0xd1 | 0xe1 | 0xf1 => {
                self.delta += 2;
                self.high = self.high.max(self.delta);
            }
            0xfa | 0xea if (0xd000..0xe000).contains(&i.value) => self.ram = true,
            _ => {}
        }
        self.total += t;
        self.fast.push_str(&code);
        true
    }
    fn accepts(&self, candidate: &mut usize, layout: Option<&Layout>) -> bool {
        // Count only guards actually emitted by the unrestricted probe.
        // A rejected prefix consumes one scalar instruction. Reconsider
        // the suffix normally so it can still use register promotion.
        if self.address_guard.is_empty() {
            return true;
        }
        let site = *candidate;
        *candidate += 1;
        layout
            .and_then(|l| l.fusion.as_ref())
            .is_none_or(|mask| mask.get(site).copied().unwrap_or(false))
    }
    fn emit(
        self,
        run: &[Instruction],
        layout: Option<&Layout>,
        out: &mut String,
        tail: Option<Instruction>,
    ) {
        let Self {
            low,
            high,
            mut fast,
            address_guard,
            mut ram,
            total,
            ..
        } = self;
        let mut guard = address_guard;
        if guard.is_empty() && layout.is_some() {
            if let Some(body) = registers::lower(run) {
                fast = body;
            }
        }
        if low < 0 || high > 0 {
            write!(
                guard,
                "(*ctx).sp.wrapping_sub({})<={} && ",
                0xc000 - low,
                8192 + low - high
            )
            .unwrap();
            ram = true;
        }
        if ram {
            guard.push_str("(*ctx).wram_bank==1 && ")
        }
        // A hot conditional tail reserves the taken cost and refunds four dots when untaken.
        if let Some(branch) = tail {
            let cost = total + if branch.op < 0x40 { 12 } else { 16 };
            let cond = COND[usize::from(branch.op >> 3 & 3)];
            let target = branch.target().unwrap();
            let next = branch.next();
            writeln!(
                out,
                "if {guard}!gb_stop_or_step(ctx) && reserve(ctx,{cost}){{{fast}
                    pc=if {cond}{{{target}}}else{{(*ctx).safe_ticks+=4;{next}}};
                    (*ctx).pc=pc;continue;
                    }}else{{"
            )
            .unwrap();
        } else {
            writeln!(
                out,
                "if {guard}reserve(ctx,{total}){{{fast}(*ctx).pc={};}}else{{",
                run[run.len() - 1].next()
            )
            .unwrap();
        }
    }
}
fn changes_sp(i: Instruction) -> bool {
    matches!(i.op, 0x31 | 0x33 | 0x3b | 0xe8 | 0xf9)
}
fn fallback(run: &[Instruction], mode: Mode, out: &mut String) {
    // Separate the rare event-boundary path from the hot frame.
    // A true result propagates the original instruction side exit.
    let outline = mode == Mode::Outline && run.len() >= 2;
    if outline {
        out.push_str("#[cold] #[inline(never)] unsafe fn slow(ctx:*mut GBContext)->bool{");
    }
    for &i in run {
        let op = scalar(i, mode);
        if outline {
            out.push_str(&op.replace("return 1;", "return true;"))
        } else {
            out.push_str(&op)
        }
    }
    if outline {
        out.push_str("false}if slow(ctx){return 1;}");
    }
    out.push_str("}\n");
} // Bound the whole stack span before using direct loads. SP assignment
  // closes the run. If even one instruction might cross the event window,
  // preserve the scalar instruction boundaries for the entire group.
pub(super) fn emit_run(
    candidate: &mut usize,
    run: &[Instruction],
    out: &mut String,
    layout: Option<&Layout>,
    tail: Option<Instruction>,
) {
    let mode = layout.map_or(Mode::Standard, |l| l.mode);
    let mut index = 0;
    while index < run.len() {
        let start = index;
        let (batch, len) = Batch::collect(&run[start..], mode, tail.is_some());
        index += len;
        let branch = tail.filter(|_| index == run.len());
        let single = len == 1
            && branch.is_none()
            && !matches!(
                run[start].op,
                0xf0 | 0xfa | 0xe0 | 0xea | 0xc1 | 0xd1 | 0xe1 | 0xf1 | 0xc5 | 0xd5 | 0xe5 | 0xf5
            );
        if len == 0 || single || !batch.accepts(candidate, layout) {
            out.push_str(&scalar(run[start], mode));
            index = start + 1;
            continue;
        }
        batch.emit(&run[start..index], layout, out, branch);
        fallback(&run[start..index], mode, out);
    }
}
