//! Interprocedural paths. Any exit writes the guest PC and charges only
//! completed work. A failed initial guard falls through to scalar code.
use super::{plain, BTreeMap, BTreeSet, Graph, Instruction, Policy, Site, COND, PAIR, REG};
use crate::text::SourceText;

struct Path {
    entry: Site,
    body: String,
    cost: u32,
    maximum: u32,
    used: Vec<Site>,
    exits: BTreeSet<Site>,
    calls: usize,
    indirect: usize,
}
impl Path {
    fn exit(&mut self, condition: &str, dest: Site, extra: u32) {
        let cost = self.cost + extra;
        self.maximum = self.maximum.max(cost);
        self.exits.insert(dest);
        let pc = dest.pc;
        if cost == 0 {
            self.body
                .emit_line(format_args!("if {condition}{{break 'trace;}}"));
        } else {
            let resume = if self.entry.key() >> 9 == dest.key() >> 9 {
                format!("pc={pc};hit=1;continue 'page;")
            } else {
                "return 1;".into()
            };
            self.body.emit_line(format_args!(
                "if {condition}{{(*ctx).pc={pc};(*ctx).safe_ticks-={cost};{resume}}}"
            ));
        }
    }
    fn build(entry: Site, graph: &Graph, blocked: &BTreeSet<Site>) -> Option<Self> {
        let mut path = Self {
            entry,
            body: String::new(),
            cost: 0,
            maximum: 0,
            used: vec![],
            exits: BTreeSet::new(),
            calls: 0,
            indirect: 0,
        };
        let mut stack = vec![];
        let mut site = entry;
        while path.used.len() < 42 && !blocked.contains(&site) && !path.used.contains(&site) {
            let Some(&i) = graph.get(&site) else { break };
            let op = i.op;
            let mut dest = i.next();
            if dest >= 0x8000 || (site.pc < 0x4000 && dest >= 0x4000) {
                break;
            }
            let resolve = |pc| Site {
                bank: if pc < 0x4000 { 0 } else { entry.bank },
                pc,
            };
            let Some((code, t)) = path.step(i, site, &mut dest, &mut stack, graph) else {
                break;
            };
            path.body.push_str(&code);
            path.cost += t;
            path.used.push(site);
            site = resolve(dest);
            if op == 0xc9 && stack.is_empty() {
                break;
            }
        }
        if path.used.len() < 5 || path.indirect + path.calls == 0 || !stack.is_empty() {
            return None;
        }
        path.exit("true", site, 0);
        Some(path)
    }
}
mod step;
pub(super) fn install(
    graph: &Graph,
    weights: &BTreeMap<Site, u64>,
    blocked: &mut BTreeSet<Site>,
    hooks: &mut BTreeMap<Site, String>,
    policy: &Policy,
) -> BTreeSet<Site> {
    let mut exits = BTreeSet::new();
    let mut candidates = vec![];
    for (&entry, &n) in weights {
        if n < 1000 || !graph.contains_key(&entry) {
            continue;
        }
        if let Some(path) = Path::build(entry, graph, blocked) {
            let score = n
                .saturating_mul(path.used.len().min(18) as u64)
                .saturating_mul(if graph[&entry].op == 0xcd {
                    8
                } else if path.calls != 0 {
                    2
                } else {
                    1
                });
            candidates.push((std::cmp::Reverse(score), entry));
        }
    }
    candidates.sort_unstable();
    const LIMIT: usize = 480;
    let mut budget = LIMIT;
    for (_, entry) in candidates {
        let Some(path) = Path::build(entry, graph, blocked) else {
            continue;
        };
        if path.used.len() > budget {
            continue;
        }
        budget -= path.used.len();
        blocked.extend(path.used);
        if let Policy::Measured(keep) = policy {
            if !keep.contains(&entry.key()) {
                continue;
            }
        }
        exits.extend(path.exits);
        let Path { body, maximum, .. } = path;
        let probe = if matches!(policy, Policy::Train) {
            format!(
                "let _sample=crate::profile::Trial::begin({},&raw const (*ctx).safe_ticks);",
                entry.key()
            )
        } else {
            String::new()
        };
        hooks.insert(entry,format!("if (*ctx).safe_ticks>{maximum} && (*ctx).wram_bank==1 && \
            (*ctx).ime_pending==0 && !gb_stop_or_step(ctx){{{probe}'trace:{{{body}}}}}"));
    }
    eprintln!("{} instructions in cross-block paths", LIMIT - budget);
    exits
}
