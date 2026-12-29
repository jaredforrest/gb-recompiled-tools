// Compare the actual linked instructions, including relocated operands.
// A body byte match alone does not establish the values of out-of-line literals.
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    error::Error,
    fs,
    process::{Command, ExitCode},
};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
#[derive(Default)]
struct Function {
    addr: usize,
    code: Vec<u8>,
}
type Image = BTreeMap<String, Function>;
fn tool(tool: &str, args: &[&str]) -> Result<String> {
    let prefix = env::var("CROSS_COMPILE").unwrap_or("xtensa-esp32s3-elf-".into());
    let out = Command::new(format!("{prefix}{tool}"))
        .args(args)
        .output()?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned().into());
    }
    Ok(String::from_utf8(out.stdout)?)
}
fn load(path: &str) -> Result<Image> {
    let file = fs::read(path)?;
    if file.get(..6) != Some(b"\x7fELF\x01\x01") || file.get(18..20) != Some(&[94, 0]) {
        return Err("expected little-endian Xtensa ELF32".into());
    }
    let mut sections = vec![];
    let hex = |n: &str| usize::from_str_radix(n, 16);
    let description = tool("objdump", &["-h", path])?;
    let lines: Vec<_> = description.lines().collect();
    for pair in lines.windows(2) {
        if pair[1].contains("CODE") && pair[1].contains("LOAD") {
            let fields: Vec<_> = pair[0].split_whitespace().collect();
            if let [_, _, size, addr, _, offset, ..] = fields.as_slice() {
                sections.push((hex(addr)?, hex(size)?, hex(offset)?));
            }
        }
    }
    let mut result = Image::new();
    for line in tool("nm", &["-S", "--defined-only", path])?.lines() {
        let cols: Vec<_> = line.split_whitespace().collect();
        let [address, size, "T" | "t", name] = cols.as_slice() else {
            continue;
        };
        if !(name.starts_with("body_") || name.starts_with("native_")) {
            continue;
        }
        let addr = hex(address)?;
        let size = hex(size)?;
        let &(base, _, offset) = sections
            .iter()
            .find(|&&(base, len, _)| addr >= base && addr + size <= base + len)
            .ok_or("outside code section")?;
        let start = offset + (addr - base);
        let code = file
            .get(start..start + size)
            .ok_or("truncated image")?
            .to_vec();
        if size == 0
            || result
                .insert(name.to_string(), Function { addr, code })
                .is_some()
        {
            return Err(format!("zero size or duplicate {name}").into());
        }
    }
    if !result.keys().any(|k| k.starts_with("body_")) {
        return Err("no function symbols, use an unstripped function build".into());
    }
    Ok(result)
}
fn compare(a: &Image, b: &Image, mut out: impl std::io::Write) -> Result<bool> {
    writeln!(out,"symbol,reference_address,candidate_address,reference_bytes,candidate_bytes,first_difference,status")?;
    let mut equal = true;
    for prefix in ["body_", "native_"] {
        let mut total = 0;
        let mut same = 0;
        let mut located = 0;
        let mut sizes = [0usize; 2];
        for name in a
            .keys()
            .chain(b.keys())
            .filter(|s| s.starts_with(prefix))
            .collect::<BTreeSet<_>>()
        {
            total += 1;
            let empty = Function::default();
            let x = a.get(name).unwrap_or(&empty);
            let y = b.get(name).unwrap_or(&empty);
            let (m, n) = (x.code.len(), y.code.len());
            sizes[0] += m;
            sizes[1] += n;
            let first = x
                .code
                .iter()
                .zip(&y.code)
                .position(|(x, y)| x != y)
                .or_else(|| (m != n).then_some(m.min(n)));
            let status = if m == 0 {
                "extra"
            } else if n == 0 {
                "missing"
            } else if first.is_some() {
                "changed"
            } else {
                same += 1;
                if x.addr == y.addr {
                    located += 1;
                    "exact"
                } else {
                    "moved"
                }
            };
            writeln!(
                out,
                "{name},{:08x},{:08x},{m},{n},{},{status}",
                x.addr,
                y.addr,
                first.map_or(String::new(), |v| v.to_string())
            )?;
        }
        eprintln!("{prefix} {same}/{total} identical bytes, {located} at identical addresses, {} -> {} bytes",sizes[0],sizes[1]);
        equal &= located == total;
    }
    Ok(equal)
}
#[derive(Default)]
struct Stats {
    instructions: usize,
    calls: usize,
    stack: usize,
    literals: usize,
    frame: usize,
    regs: u16,
    stream: Vec<(usize, String, Vec<u8>)>,
    flow: Vec<(usize, String, Option<i64>)>,
    refs: BTreeMap<usize, String>,
}
impl Stats {
    fn runtime_refs(&self) -> BTreeMap<&str, usize> {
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
    fn record(&mut self, offset: usize, asm: &str) {
        self.at(0, offset, asm)
    }
    fn at(&mut self, start: usize, offset: usize, asm: &str) {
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
            // Accept identical resolved 32-bit values or the same named
            // target, never just the symbol containing the literal pool.
            if let Some((_, value)) = asm.rsplit_once(" (") {
                if let Some(value) = value.strip_suffix(')') {
                    let mut fields = value.split_whitespace();
                    if let Some(raw) = fields.next().and_then(|s| u32::from_str_radix(s, 16).ok()) {
                        let symbol = fields
                            .next()
                            .and_then(|s| s.strip_prefix('<')?.strip_suffix('>'))
                            .filter(|name| {
                                !name.is_empty()
                                    && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
                            });
                        self.refs.insert(
                            offset,
                            symbol.map_or_else(|| format!("#{raw:x}"), String::from),
                        );
                    }
                }
            }
        }
    }
    fn csv(&self) -> String {
        format!(
            "{},{},{},{},{}",
            self.instructions, self.calls, self.stack, self.literals, self.frame
        )
    }
}
fn stats(path: &str, image: &Image) -> Result<BTreeMap<usize, Stats>> {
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
fn literal_only(x: &[u8], y: &[u8], a: &Stats, b: &Stats) -> bool {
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
fn divergence(a: &Stats, b: &Stats) -> String {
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
fn lowering(left: &str, right: &str) -> Result<bool> {
    let a = load(left)?;
    let b = load(right)?;
    let sa = stats(left, &a)?;
    let sb = stats(right, &b)?;
    println!("symbol,ref_insns,ref_calls,ref_stack_words,ref_l32r,ref_frame_bytes,new_insns,new_calls,new_stack_words,new_l32r,new_frame_bytes,ref_reg_mask,new_reg_mask,first_shape_change,ref_offset,new_offset,ref_op,new_op,ref_branches,new_branches,same_flow,same_runtime_literals,body");
    for (name, x) in &a {
        let Some(y) = b.get(name) else { continue };
        let u = sa.get(&x.addr).ok_or("missing reference disassembly")?;
        let v = sb.get(&y.addr).ok_or("missing candidate disassembly")?;
        let status = if x.code == y.code {
            "same_bytes"
        } else if literal_only(&x.code, &y.code, u, v) {
            "literal_displacement"
        } else {
            "different"
        };
        println!(
            "{name},{},{},{:04x},{:04x},{},{},{},{},{},{status}",
            u.csv(),
            v.csv(),
            u.regs,
            v.regs,
            divergence(u, v),
            u.flow.len(),
            v.flow.len(),
            u.flow == v.flow,
            u.runtime_refs() == v.runtime_refs()
        );
    }
    Ok(true)
}

fn run() -> Result<bool> {
    let args: Vec<_> = env::args().skip(1).collect();
    if let [a, b, flag] = args.as_slice() {
        if flag == "--lowering" {
            return lowering(a, b);
        }
    }
    let [a, b] = args.as_slice() else {
        return Err("usage: compare-functions reference.elf candidate.elf".into());
    };
    compare(&load(a)?, &load(b)?, std::io::stdout().lock())
}
fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn literals_and_registers() {
        let mut a = Stats::default();
        let mut b = Stats::default();
        a.record(0, "l32r a8, 4000 <pool> (5000 <helper>)");
        b.record(0, "l32r a8, 4100 <pool> (6000 <helper>)");
        let x = [0x81, 2, 3, 4];
        let y = [0x81, 5, 6, 4];
        assert!(literal_only(&x, &y, &a, &b));
        assert!(!literal_only(&x, &[0x91, 5, 6, 4], &a, &b));
        assert!(!literal_only(&x, &[0x81, 5, 6, 7], &a, &b));
        b.record(0, "l32r a8, 4100 <pool> (6000 <other>)");
        assert!(!literal_only(&x, &y, &a, &b));
        let mut c = Stats::default();
        c.record(0, "l32r a9, 4100 <pool> (6000 <helper>)");
        assert_eq!(divergence(&a, &c), "register,0,0,l32r,l32r");
        c.record(3, "s32i.n a10, a1, 12");
        assert_eq!((c.stack, c.regs), (1, 0x602));
    }
    #[test]
    fn control_edges_are_relative() {
        let mut a = Stats::default();
        let mut b = Stats::default();
        a.at(0x42000000, 4, "bnez a8, 42000010 <leaf+0x10>");
        b.at(0x42000100, 4, "bnez a8, 42000110 <leaf+0x10>");
        assert_eq!(a.flow, b.flow);
        a.at(0x42000000, 7, "j 42000010");
        b.at(0x42000100, 7, "j 42000112");
        assert_ne!(a.flow, b.flow);
        a.record(15, "l32r a8, 4000 <pool> (5000 <gb_tick>)");
        assert_ne!(a.runtime_refs(), b.runtime_refs());
    }
    fn image(addr: usize, code: &[u8]) -> Image {
        BTreeMap::from([(
            "body_0001".into(),
            Function {
                addr,
                code: code.to_vec(),
            },
        )])
    }
    #[test]
    fn check_lengths_locations_and_names() {
        let a = image(8, &[1, 2]);
        assert!(compare(&a, &a, Vec::new()).unwrap());
        for (b, status) in [
            (image(9, &[1, 2]), "moved"),
            (image(8, &[1, 3]), "changed"),
            (image(8, &[1]), "changed"),
            (Image::new(), "missing"),
        ] {
            let mut csv = Vec::new();
            assert!(!compare(&a, &b, &mut csv).unwrap());
            assert!(String::from_utf8(csv)
                .unwrap()
                .ends_with(&format!(",{status}\n")));
        }
        assert!(!compare(&Image::new(), &a, Vec::new()).unwrap());
    }
}
