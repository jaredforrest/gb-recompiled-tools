use super::{tool, BTreeMap, Image, Result};
#[derive(Default)]
pub(super) struct Stats {
    instructions: usize,
    calls: usize,
    pub(super) stack: usize,
    literals: usize,
    frame: usize,
    pub(super) regs: u16,
    stream: Vec<(usize, String, Vec<u8>)>,
    pub(super) flow: Vec<(usize, String, Option<i64>)>,
    refs: BTreeMap<usize, String>,
}
impl Stats {
    pub(super) fn runtime_refs(&self) -> BTreeMap<&str, usize> {
        let mut counts = BTreeMap::new();
        for name in self
            .refs
            .values()
            .filter(|s| s.starts_with("gb_") || s.starts_with("gbrt_"))
        {
            *counts.entry(name.as_str()).or_default() += 1;
        }
        counts
    }
    #[cfg(test)]
    pub(super) fn record(&mut self, offset: usize, asm: &str) {
        self.at(0, offset, asm)
    }
    pub(super) fn at(&mut self, start: usize, offset: usize, asm: &str) {
        let mut fields = asm.split_whitespace();
        let Some(op) = fields.next() else { return };
        if op.starts_with('.') {
            return;
        }
        // Compare the position, opcode and relative destination of direct
        // branches. Indirect exits retain their position and opcode only.
        if op.starts_with('b') || matches!(op, "j" | "jx" | "ret" | "ret.n" | "retw" | "retw.n") {
            let target = fields
                .clone()
                .take_while(|s| !s.starts_with('<'))
                .last()
                .filter(|s| s.len() == 8)
                .and_then(|s| i64::from_str_radix(s, 16).ok())
                .map(|pc| pc - start as i64);
            self.flow.push((offset, op.into(), target));
        }
        let registers: Vec<u8> = fields
            .clone()
            .take_while(|s| !s.starts_with('<') && !s.starts_with('('))
            .filter_map(|s| s.trim_end_matches(',').strip_prefix('a')?.parse().ok())
            .filter(|&r| r < 16)
            .collect();
        for &r in &registers {
            self.regs |= 1 << r;
        }
        self.stream.push((offset, op.into(), registers));
        self.instructions += 1;
        self.calls += usize::from(op.starts_with("call"));
        fields.next();
        let base = fields.next();
        if op == "entry" {
            self.frame = base.and_then(|s| s.parse().ok()).unwrap_or_default();
        }
        if matches!(op, "l32i" | "s32i" | "l32i.n" | "s32i.n") && base == Some("a1,") {
            self.stack += 1
        }
        if op == "l32r" {
            self.literals += 1;
            if let Some(value) = literal(asm) {
                self.refs.insert(offset, value);
            }
        }
    }
    pub(super) fn csv(&self) -> String {
        format!(
            "{},{},{},{},{}",
            self.instructions, self.calls, self.stack, self.literals, self.frame
        )
    }
}
fn literal(asm: &str) -> Option<String> {
    // Accept identical resolved 32-bit values or the same named
    // target, never just the symbol containing the literal pool.
    let (_, value) = asm.rsplit_once(" (")?;
    let mut fields = value.strip_suffix(')')?.split_whitespace();
    let raw = u32::from_str_radix(fields.next()?, 16).ok()?;
    let symbol = fields
        .next()
        .and_then(|s| s.strip_prefix('<')?.strip_suffix('>'))
        .filter(|name| {
            !name.is_empty() && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
        });
    Some(symbol.map_or_else(|| format!("#{raw:x}"), String::from))
}
pub(super) fn stats(path: &str, image: &Image) -> Result<BTreeMap<usize, Stats>> {
    let ranges: BTreeMap<_, _> = image.values().map(|f| (f.addr, f.code.len())).collect();
    let mut out = BTreeMap::<usize, Stats>::new();
    for line in tool("objdump", &["-dz", path])?.lines() {
        let Some((pc, tail)) = line.split_once(':') else {
            continue;
        };
        let Ok(pc) = usize::from_str_radix(pc.trim(), 16) else {
            continue;
        };
        let Some((&start, &len)) = ranges.range(..=pc).next_back() else {
            continue;
        };
        if pc - start >= len {
            continue;
        }
        if let Some((_, asm)) = tail.trim().split_once(char::is_whitespace) {
            out.entry(start).or_default().at(start, pc - start, asm)
        }
    }
    Ok(out)
}
pub(super) fn literal_only(x: &[u8], y: &[u8], a: &Stats, b: &Stats) -> bool {
    if x.len() != y.len() || a.refs != b.refs || x == y {
        return false;
    }
    let mut i = 0;
    while i < x.len() {
        if x[i] != y[i] {
            return false;
        }
        // L32R byte zero contains both the opcode and destination.
        if x[i] & 15 == 1 && a.refs.contains_key(&i) && i + 3 <= x.len() {
            i += 3
        } else {
            i += 1
        }
    }
    true
}
// A prefix diagnostic only. Match mnemonics and explicit register
// operands in order. This deliberately ignores immediates and addresses.
pub(super) fn divergence(a: &Stats, b: &Stats) -> String {
    for (x, y) in a.stream.iter().zip(&b.stream) {
        let kind = if x.1 != y.1 {
            "opcode"
        } else if x.2 != y.2 {
            "register"
        } else {
            continue;
        };
        return format!("{kind},{:x},{:x},{},{}", x.0, y.0, x.1, y.1);
    }
    if a.stream.len() == b.stream.len() {
        "none,,,,".into()
    } else {
        "length,,,,".into()
    }
}
