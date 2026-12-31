use super::{lower, BTreeMap, BTreeSet, Block, Lines, Node, Region, Site, VecDeque};
// Only the scratch registers are dead at a block exit. A store reads its
// apparent destination, so it and the instruction producing its data survive.
pub(super) fn eliminate(code: &mut Lines) {
    let mut live: u16 = 0xffc;
    let mask = |x: &str| {
        x.strip_prefix('a')
            .and_then(|n| n.parse::<u8>().ok())
            .map_or(0, |n| 1u16 << n)
    };
    code.reverse();
    code.retain(|s| {
        let Some((mnemonic, args)) = s.split_once(' ') else {
            // An opaque instruction may read any register, so retain its inputs.
            live = u16::MAX;
            return true;
        };
        let mut it = args.split(',');
        let dst = it.next().map_or(0, mask);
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
impl Region {
    pub(crate) fn needs_guard(&self) -> bool {
        self.blocks.values().any(|block| block.guard.is_some())
    }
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
        Self::discover_path(rom, entry, allowed, avoid, true)
    }
    pub(crate) fn discover_path(
        rom: &[u8],
        entry: Site,
        allowed: impl Fn(u16) -> bool,
        avoid: impl Fn(u16) -> bool,
        require_loop: bool,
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
        if nodes.len() < 5
            || !nodes.contains_key(&entry.pc)
            || require_loop
                && !nodes
                    .iter()
                    .any(|(p, n)| n.edges.iter().any(|q| q <= p && nodes.contains_key(q)))
        {
            return None;
        }
        select_heads(&mut heads, &nodes, &incoming);
        let blocks = build_blocks(&nodes, &heads);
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
}
fn build_blocks(nodes: &BTreeMap<u16, Node>, heads: &BTreeSet<u16>) -> BTreeMap<u16, Block> {
    let mut blocks = BTreeMap::new();
    for &head in heads {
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
    blocks
}
fn select_heads(
    heads: &mut BTreeSet<u16>,
    nodes: &BTreeMap<u16, Node>,
    incoming: &BTreeMap<u16, usize>,
) {
    heads.extend(
        nodes
            .keys()
            .copied()
            .filter(|p| incoming.get(p) != Some(&1)),
    );
    heads.retain(|p| nodes.contains_key(p));
}
