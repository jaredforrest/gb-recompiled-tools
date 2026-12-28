//! Windowed Xtensa ABI. a2 holds the context, a3 the event budget, a4..a7
//! A/BC/DE/HL and a8..a11 inverted Z, N, H and C. No calls or literal pools.
use super::*;
use std::collections::BTreeSet;
type Lines = Vec<String>;
macro_rules! emit { ($v:expr,$($s:literal),+ $(,)?)=>{{ $($v.push(format!($s));)+ }} }
fn imm(v: &mut Lines, dst: &str, n: u16) {
    if n <= 2047 {
        emit!(v, "movi {dst},{n}");
        return;
    }
    let high = (u32::from(n) + 128) >> 8;
    let low = n as i8;
    emit!(v, "movi {dst},{high}", "slli {dst},{dst},8");
    if low != 0 {
        emit!(v, "addi {dst},{dst},{low}");
    }
}
fn get(v: &mut Lines, i: u8) -> &'static str {
    if i == 7 {
        return "a4";
    }
    let base = 5 + i / 2;
    let shift = if i & 1 == 1 { 0 } else { 8 };
    emit!(v, "extui a12,a{base},{shift},8");
    "a12"
}
fn put(v: &mut Lines, i: u8, x: &str) {
    let p = 5 + i / 2;
    if i == 7 {
        if x != "a4" {
            emit!(v, "mov a4,{x}")
        }
    } else if i & 1 == 1 {
        emit!(
            v,
            "srli a{p},a{p},8",
            "slli a{p},a{p},8",
            "or a{p},a{p},{x}"
        )
    } else {
        emit!(
            v,
            "extui a{p},a{p},0,8",
            "slli a15,{x},8",
            "or a{p},a{p},a15"
        )
    }
}
fn alu(v: &mut Lines, r: u8, x: &str) {
    if (4..=6).contains(&r) {
        let half = u8::from(r == 4);
        let op = ["and", "xor", "or"][usize::from(r - 4)];
        if x != "a4" {
            emit!(v, "{op} a4,a4,{x}")
        } else if r == 5 {
            emit!(v, "movi a4,0")
        }
        emit!(v, "mov a8,a4", "movi a9,0", "movi a10,{half}", "movi a11,0");
    } else {
        let sub = u8::from(r >= 2);
        let op = if sub == 1 { "sub" } else { "add" };
        emit!(v, "{op} a13,a4,{x}");
        if r == 1 || r == 3 {
            emit!(v, "{op} a13,a13,a11")
        }
        emit!(
            v,
            "xor a10,a4,{x}",
            "xor a10,a10,a13",
            "extui a10,a10,4,1",
            "extui a11,a13,8,1",
            "movi a9,{sub}",
            "extui a8,a13,0,8"
        );
        if r != 7 {
            put(v, 7, "a8")
        }
    }
}
fn cb(v: &mut Lines, op: u8) {
    let i = op & 7;
    let k = op >> 3 & 7;
    let x = get(v, i);
    match op >> 6 {
        1 => {
            emit!(v, "extui a8,{x},{k},1", "movi a9,0", "movi a10,1");
            return;
        }
        2 | 3 => {
            let m = 1u8 << k;
            let (mask, ins) = if op < 192 { (!m, "and") } else { (m, "or") };
            emit!(v, "movi a13,{mask}", "{ins} a13,{x},a13");
            put(v, i, "a13");
            return;
        }
        _ => {}
    }
    match k {
        0 | 2 | 4 => {
            emit!(v, "slli a13,{x},1");
            if k == 2 {
                emit!(v, "or a13,a13,a11")
            }
            emit!(v, "extui a11,{x},7,1");
            if k == 0 {
                emit!(v, "or a13,a13,a11")
            }
        }
        6 => emit!(
            v,
            "slli a13,{x},4",
            "srli a14,{x},4",
            "or a13,a13,a14",
            "movi a11,0"
        ),
        _ => {
            emit!(v, "srli a13,{x},1");
            if k == 3 {
                emit!(v, "slli a14,a11,7", "or a13,a13,a14")
            }
            emit!(v, "extui a11,{x},0,1");
            if k == 1 {
                emit!(v, "slli a14,a11,7", "or a13,a13,a14")
            }
            if k == 5 {
                emit!(v, "extui a14,{x},7,1", "slli a14,a14,7", "or a13,a13,a14")
            }
        }
    }
    emit!(v, "extui a8,a13,0,8", "movi a9,0", "movi a10,0");
    put(v, i, "a8");
}
#[derive(Clone, Copy)]
enum Guard {
    Ram(u8),
    Oam(u8),
}
impl Guard {
    fn pair(self) -> u8 {
        match self {
            Self::Ram(p) | Self::Oam(p) => p,
        }
    }
    fn code(self, v: &mut Lines, fail: &str) {
        let p = self.pair();
        match self {
            Self::Oam(_) => emit!(v, "srli a12,a{p},8", "movi a13,254", "beq a12,a13,{fail}"),
            Self::Ram(_) => emit!(v, "extui a12,a{p},13,3", "bnei a12,6,{fail}"),
        }
    }
}
struct Node {
    ticks: u16,
    guard: Option<Guard>,
    code: Lines,
    branch: Option<&'static str>,
    edges: Vec<u16>,
}
fn lower(i: Instruction) -> Option<Node> {
    let o = i.op;
    let n = i.value;
    let s = o & 7;
    let r = o >> 3 & 7;
    let p = 5 + (o >> 4).min(2);
    let mut v = vec![];
    let mut guard = None;
    let mut edges = vec![i.next()];
    let mut branch = None;
    let ticks = match o {
        0x18 | 0x20 | 0x28 | 0x30 | 0x38 | 0xc2 | 0xc3 | 0xca | 0xd2 | 0xda => {
            edges[0] = i.target()?;
            if !matches!(o, 0x18 | 0xc3) {
                branch = Some(["bnez a8", "beqz a8", "beqz a11", "bnez a11"][usize::from(r & 3)]);
                edges.push(i.next());
            }
            if o < 64 {
                12
            } else {
                16
            }
        }
        64..=127 if r != 6 && s != 6 => {
            let x = get(&mut v, s);
            put(&mut v, r, x);
            4
        }
        1 | 17 | 33 => {
            imm(&mut v, &format!("a{p}"), n);
            12
        }
        0..=63 if s == 6 && r != 6 => {
            imm(&mut v, "a12", n);
            put(&mut v, r, "a12");
            8
        }
        3 | 11 | 19 | 27 | 35 | 43 => {
            guard = Some(Guard::Oam(p));
            let by = if o & 8 == 0 { 1 } else { -1 };
            emit!(v, "addi a{p},a{p},{by}", "extui a{p},a{p},0,16");
            8
        }
        9 | 25 | 41 => {
            emit!(
                v,
                "xor a10,a7,a{p}",
                "add a7,a7,a{p}",
                "xor a10,a10,a7",
                "extui a10,a10,12,1",
                "extui a11,a7,16,1",
                "extui a7,a7,0,16",
                "movi a9,0"
            );
            8
        }
        0..=63 if (s == 4 || s == 5) && r != 6 => {
            let x = get(&mut v, r);
            let sub = s - 4;
            let by = if sub == 1 { -1 } else { 1 };
            emit!(
                v,
                "addi a13,{x},{by}",
                "xor a10,a13,{x}",
                "extui a10,a10,4,1",
                "movi a9,{sub}",
                "extui a8,a13,0,8"
            );
            put(&mut v, r, "a8");
            4
        }
        // The address is captured before a load can change H or L.
        // Only bank-one WRAM may be accessed within the reserved interval.
        0x36 | 0x70..=0x75 | 0x77 => {
            guard = Some(Guard::Ram(7));
            emit!(v, "l32i a13,a2,780", "extui a14,a7,0,13", "add a14,a14,a13");
            let value = if o == 0x36 {
                imm(&mut v, "a12", n);
                "a12"
            } else {
                get(&mut v, s)
            };
            emit!(v, "s8i {value},a14,0");
            if o == 0x36 {
                12
            } else {
                8
            }
        }
        0x40..=0xbf if s == 6 && o != 0x76 => {
            guard = Some(Guard::Ram(7));
            emit!(
                v,
                "l32i a13,a2,780",
                "extui a12,a7,0,13",
                "add a12,a12,a13",
                "l8ui a12,a12,0"
            );
            if o < 0x80 {
                put(&mut v, r, "a12");
            } else {
                alu(&mut v, r, "a12");
            }
            8
        }
        2 | 10 | 18 | 26 | 34 | 42 | 50 | 58 => {
            guard = Some(Guard::Ram(p));
            let op = if matches!(o, 10 | 26 | 42 | 58) {
                "l8ui"
            } else {
                "s8i"
            };
            emit!(
                v,
                "l32i a13,a2,780",
                "extui a12,a{p},0,13",
                "add a12,a12,a13",
                "{op} a4,a12,0"
            );
            if matches!(o, 34 | 42 | 50 | 58) {
                let by = if o < 48 { 1 } else { -1 };
                emit!(v, "addi a7,a7,{by}")
            }
            8
        }
        224 | 240 if (128..255).contains(&n) => {
            let off = n - 128;
            let op = if o == 240 { "l8ui" } else { "s8i" };
            emit!(v, "l32i a12,a2,792", "{op} a4,a12,{off}");
            12
        }
        234 | 250 if (0xc000..0xe000).contains(&n) => {
            let page = (n - 0xc000) & 0xff00;
            let off = n & 255;
            let op = if o == 250 { "l8ui" } else { "s8i" };
            emit!(v, "l32i a12,a2,780");
            if page != 0 {
                emit!(v, "addmi a12,a12,{page}")
            }
            emit!(v, "{op} a4,a12,{off}");
            16
        }
        128..=191 if s != 6 => {
            let x = get(&mut v, s);
            alu(&mut v, r, x);
            4
        }
        192..=255 if s == 6 => {
            imm(&mut v, "a12", n);
            alu(&mut v, r, "a12");
            8
        }
        203 if n & 7 != 6 => {
            cb(&mut v, n as u8);
            8
        }
        _ => return None,
    };
    Some(Node {
        ticks,
        guard,
        code: v,
        branch,
        edges,
    })
}

// Only the scratch registers are dead at a block exit. A store reads its
// apparent destination, so it and the instruction producing its data survive.
fn eliminate(code: &mut Lines) {
    let mut live: u16 = 0xffc;
    let mask = |x: &str| {
        x.strip_prefix('a')
            .and_then(|n| n.parse::<u8>().ok())
            .map_or(0, |n| 1u16 << n)
    };
    code.reverse();
    code.retain(|s| {
        let (mnemonic, args) = s.split_once(' ').unwrap();
        let mut it = args.split(',');
        let dst = mask(it.next().unwrap());
        if mnemonic == "s8i" {
            live |= dst
        } else if live & dst == 0 {
            return false;
        } else {
            live &= !dst
        }
        for x in it {
            live |= mask(x)
        }
        true
    });
    code.reverse();
}
struct Block {
    cost: u16,
    guard: Option<Guard>,
    code: Lines,
    branch: Option<&'static str>,
    edges: Vec<u16>,
}
pub struct Region {
    pub entry: Site,
    pub sites: BTreeSet<u16>,
    blocks: BTreeMap<u16, Block>,
}
impl Region {
    pub fn blocks_len(&self) -> usize {
        self.blocks.len()
    }
    /// The permitted edges and protected boundaries are compiler policy.
    /// Code and timing always come from the decoded instruction stream.
    pub fn discover(
        rom: &[u8],
        entry: Site,
        allowed: impl Fn(u16) -> bool,
        avoid: impl Fn(u16) -> bool,
    ) -> Option<Self> {
        let mut nodes = BTreeMap::new();
        let mut todo = VecDeque::from([entry.pc]);
        let mut incoming = BTreeMap::<u16, usize>::new();
        let mut heads = BTreeSet::from([entry.pc]);
        while let Some(pc) = todo.pop_front() {
            if nodes.len() >= 104 {
                break;
            }
            if nodes.contains_key(&pc) || avoid(pc) || !allowed(pc) {
                continue;
            }
            let Some(node) = (Site { pc, ..entry }).decode(rom).and_then(lower) else {
                continue;
            };
            if !node
                .edges
                .iter()
                .all(|&q| q >> 14 == entry.pc >> 14 && allowed(q))
            {
                continue;
            }
            if node.guard.is_some() {
                heads.insert(pc);
            }
            for &q in &node.edges {
                *incoming.entry(q).or_default() += 1;
                if node.code.is_empty() {
                    heads.insert(q);
                }
                todo.push_back(q);
            }
            nodes.insert(pc, node);
        }
        if nodes.len() < 7
            || !nodes.contains_key(&entry.pc)
            || !nodes
                .iter()
                .any(|(p, n)| n.edges.iter().any(|q| q <= p && nodes.contains_key(q)))
        {
            return None;
        }
        heads.extend(
            nodes
                .keys()
                .copied()
                .filter(|p| incoming.get(p) != Some(&1)),
        );
        heads.retain(|p| nodes.contains_key(p));
        let mut blocks = BTreeMap::new();
        for &head in &heads {
            let mut code = vec![];
            let mut cost = 0;
            let mut node = &nodes[&head];
            loop {
                cost += node.ticks;
                code.extend_from_slice(&node.code);
                let to = node.edges[0];
                if node.branch.is_some() || heads.contains(&to) || !nodes.contains_key(&to) {
                    break;
                }
                node = &nodes[&to];
            }
            eliminate(&mut code);
            blocks.insert(
                head,
                Block {
                    cost,
                    guard: nodes[&head].guard,
                    code,
                    branch: node.branch,
                    edges: node.edges.clone(),
                },
            );
        }
        Some(Self {
            entry,
            sites: nodes.into_keys().collect(),
            blocks,
        })
    }
    pub fn name(&self) -> String {
        format!("native_{:02x}_{:04x}", self.entry.bank, self.entry.pc)
    }
    pub fn exits(&self) -> BTreeSet<u16> {
        let mut exits: BTreeSet<_> = self.blocks.keys().copied().collect();
        for block in self.blocks.values() {
            exits.extend(
                block
                    .edges
                    .iter()
                    .copied()
                    .filter(|x| !self.blocks.contains_key(x)),
            );
        }
        exits
    }
    pub fn assembly(&self) -> String {
        let start = self.entry.pc;
        let name = self.name();
        let l = format!(".L{name}_");
        let label = |q| {
            format!(
                "{l}{}{q}",
                if self.blocks.contains_key(&q) {
                    "b"
                } else {
                    "x"
                }
            )
        };
        let mut pro = vec![];
        let mut v = vec![];
        emit!(
            pro,
            ".pushsection .text.{name},\"ax\",@progbits",
            ".align 4",
            ".global {name}",
            ".type {name},@function",
            "{name}:",
            "entry a1,32",
            "l32i a3,a2,12"
        );
        let first = self.blocks[&start].guard.map(Guard::pair);
        if let Some(p) = first {
            let off = 2 * (p - 4);
            emit!(pro, "l16ui a{p},a2,{off}")
        }
        let order: Vec<_> = std::iter::once(start)
            .chain(self.blocks.keys().copied().filter(|&p| p != start))
            .collect();
        for (index, &pc) in order.iter().enumerate() {
            let b = &self.blocks[&pc];
            let cost = b.cost;
            let fail = format!("{l}x{pc}");
            emit!(v, "{l}b{pc}:", "movi a12,{cost}", "bgeu a12,a3,{fail}");
            if let Some(g) = b.guard {
                g.code(&mut v, &fail)
            }
            if pc == start {
                pro.extend(
                    v[1..]
                        .iter()
                        .map(|s| s.replace(&fail, &format!("{l}early"))),
                );
                emit!(v, "{l}go:");
            }
            v.extend_from_slice(&b.code);
            if cost <= 128 {
                emit!(v, "addi a3,a3,-{cost}")
            } else {
                emit!(v, "movi a12,{cost}", "sub a3,a3,a12")
            }
            if let Some(cond) = b.branch {
                let target = label(b.edges[0]);
                emit!(v, "{cond},{target}", "addi a3,a3,4")
            }
            let fall = b.edges.last().unwrap();
            if order.get(index + 1) != Some(fall) {
                let dest = label(*fall);
                emit!(v, "j {dest}")
            }
        }
        for q in self.exits() {
            emit!(v, "{l}x{q}:");
            imm(&mut v, "a12", q);
            emit!(v, "j {l}out")
        }
        emit!(v, "{l}out:", "s16i a12,a2,10", "s32i a3,a2,12");
        for (p, offset) in (4u8..12).zip([1, 2, 4, 6, 16, 17, 18, 19]) {
            let reg = format!("a{p}");
            if !v.iter().any(|s| {
                s.split_once(' ')
                    .is_some_and(|(_, args)| args.split(',').any(|a| a == reg))
            }) {
                continue;
            }
            let w = if (5..8).contains(&p) { 16 } else { 8 };
            if Some(p) != first {
                emit!(pro, "l{w}ui {reg},a2,{offset}")
            }
            if p == 8 {
                emit!(pro, "addi a8,a8,-1");
            }
            // Guard inputs, branch flags and store sources can be read-only.
            // Only write back guest registers that some block can modify.
            let dirty = self.blocks.values().any(|b| {
                b.code.iter().any(|s| {
                    s.split_once(' ').is_some_and(|(op, args)| {
                        op != "s8i" && args.split(',').next() == Some(reg.as_str())
                    })
                })
            });
            if !dirty {
                continue;
            }
            if p == 8 {
                emit!(
                    v,
                    "movi a12,1",
                    "movi a13,0",
                    "moveqz a13,a12,a8",
                    "s8i a13,a2,16"
                )
            } else {
                emit!(v, "s{w}i {reg},a2,{offset}")
            }
        }
        emit!(pro, "j {l}go");
        emit!(v, "retw", "{l}early:");
        imm(&mut v, "a12", start);
        emit!(
            v,
            "s16i a12,a2,10",
            "retw",
            ".size {name},.-{name}",
            ".popsection"
        );
        pro.extend(v);
        pro.join("\n") + "\n"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deterministic_loop_and_protected_boundary() {
        let mut rom = vec![0x76; 16384];
        rom[..8].copy_from_slice(&[0x1a, 0x13, 0x22, 0x0b, 0x78, 0xb1, 0x20, 0xf8]);
        let entry = Site { pc: 0, bank: 0 };
        let discover = |protect| Region::discover(&rom, entry, |_| true, |p| p == protect);
        assert!(discover(2).is_none());
        let r = discover(8).unwrap();
        assert_eq!(r.exits(), BTreeSet::from([0, 1, 2, 3, 8]));
        let asm = r.assembly();
        assert!(asm.contains("bnez a8") && asm.contains("retw") && !asm.contains("l32r"));
        assert_eq!(asm, discover(8).unwrap().assembly());
    }
    #[test]
    fn reject_io_and_unbounded_access() {
        for bytes in [[0xf0, 0x44], [0xe0, 0xff], [0xcb, 0x06], [0x76, 0]] {
            assert!(lower(Site { bank: 0, pc: 0 }.decode(&bytes).unwrap()).is_none());
        }
    }
    #[test]
    fn native_hl_access_is_guarded_and_timed() {
        let site = Site { bank: 0, pc: 0 };
        for op in 0x40..=0xbf {
            if op & 7 != 6 && !(0x70..=0x77).contains(&op) {
                continue;
            }
            let node = lower(site.decode(&[op]).unwrap());
            if op == 0x76 {
                assert!(node.is_none());
                continue;
            }
            let mut node = node.unwrap();
            assert!(matches!(node.guard, Some(Guard::Ram(7))));
            assert_eq!(node.ticks, 8);
            eliminate(&mut node.code);
            let access = if (0x70..=0x77).contains(&op) {
                "s8i "
            } else {
                "l8ui "
            };
            assert!(node.code.iter().any(|line| line.starts_with(access)));
        }
        let imm = lower(site.decode(&[0x36, 0x9a]).unwrap()).unwrap();
        assert!(matches!(imm.guard, Some(Guard::Ram(7))));
        assert_eq!(imm.ticks, 12);
    }
    #[test]
    fn dead_values_and_live_stores() {
        let mut lines = ["movi a12,9", "movi a12,4", "s8i a12,a2,1", "movi a13,0"]
            .map(String::from)
            .to_vec();
        eliminate(&mut lines);
        assert_eq!(lines, ["movi a12,4", "s8i a12,a2,1"]);
    }
}
