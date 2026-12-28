//! Interprocedural paths. Any exit writes the guest PC and charges only
//! completed work. A failed initial guard falls through to scalar code.
use super::*;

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
            writeln!(self.body, "if {condition}{{break 'trace;}}").unwrap();
        } else {
            let resume = if self.entry.key() >> 9 == dest.key() >> 9 {
                format!("pc={pc};hit=1;continue 'page;")
            } else {
                "return 1;".into()
            };
            writeln!(
                self.body,
                "if {condition}{{(*ctx).pc={pc};(*ctx).safe_ticks-={cost};{resume}}}"
            )
            .unwrap();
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
        let a = REG[7];
        while path.used.len() < 42 && !blocked.contains(&site) && !path.used.contains(&site) {
            let Some(&i) = graph.get(&site) else { break };
            let op = i.op;
            let mut dest = i.next();
            if dest >= 0x8000 || (site.pc < 0x4000 && dest >= 0x4000) {
                break;
            }
            let pair = PAIR[usize::from((op >> 4).min(2))];
            let sp = "(*ctx).sp";
            let push = format!("{sp}.wrapping_sub(0xc002)>8190");
            let pop = format!("{sp}.wrapping_sub(0xc000)>8190");
            let valid = |pc| pc < 0x4000 || (pc < 0x8000 && site.bank != 0);
            let resolve = |pc| Site {
                bank: if pc < 0x4000 { 0 } else { entry.bank },
                pc,
            };
            let (code, t) = match op {
                0xcd if valid(i.value) && graph.contains_key(&resolve(i.value)) => {
                    path.calls += 1;
                    path.exit(&push, site, 0);
                    stack.push(i.next());
                    dest = i.value;
                    (format!("stack_store(ctx,{});", i.next()), 24)
                }
                0xc0 | 0xc8 | 0xd0 | 0xd8 => {
                    let cond = COND[usize::from(op >> 3 & 3)];
                    let cost = path.cost + 20;
                    path.maximum = path.maximum.max(cost);
                    path.exit(&format!("({cond}) && {pop}"), site, 0);
                    writeln!(path.body,"if {cond}{{(*ctx).pc=stack_load(ctx);(*ctx).safe_ticks-={cost};return 1;}}").unwrap();
                    (String::new(), 8)
                }
                0xc9 if !stack.is_empty() => {
                    dest = stack.pop().unwrap();
                    path.exit(&format!("{pop} || trace_top(ctx)!={dest}"), site, 0);
                    ("(*ctx).sp+=2;".into(), 16)
                }
                0xc5 | 0xd5 | 0xe5 | 0xf5 | 0xc1 | 0xd1 | 0xe1 | 0xf1 => {
                    path.exit(if op & 4 != 0 { &push } else { &pop }, site, 0);
                    plain(i)?
                }
                0x18 | 0x20 | 0x28 | 0x30 | 0x38 | 0xc2 | 0xc3 | 0xca | 0xd2 | 0xda => {
                    let q = i.target()?;
                    if !valid(q) {
                        break;
                    }
                    let t = if op < 64 { 12 } else { 16 };
                    if matches!(op, 0x18 | 0xc3) {
                        dest = q;
                        (String::new(), t)
                    } else {
                        path.exit(COND[usize::from(op >> 3 & 3)], resolve(q), t);
                        (String::new(), t - 4)
                    }
                }
                3 | 11 | 19 | 27 | 35 | 43 => {
                    path.exit(&format!("{pair}>>8==254"), site, 0);
                    let f = if op & 8 == 0 { "add" } else { "sub" };
                    (format!("{pair}={pair}.wrapping_{f}(1);"), 8)
                }
                2 | 10 | 18 | 26 | 34 | 42 | 50 | 58 | 119 | 70 | 78 | 86 | 94 | 102 | 110
                | 126 | 134 | 142 | 150 | 158 | 166 | 174 | 182 | 190 => {
                    path.indirect += 1;
                    let mut code = if matches!(op, 2 | 18 | 34 | 50 | 119) {
                        path.exit(&format!("{pair}.wrapping_sub(0xc000)>=8192"), site, 0);
                        format!("*(*ctx).wram.add(usize::from({pair}-0xc000))={a};")
                    } else {
                        path.exit(&format!("{pair}>=32768 && {pair}.wrapping_sub(0xc000)>=8192 && {pair}.wrapping_sub(0xff80)>=127"),site,0);
                        let r = usize::from(op >> 3 & 7);
                        if op < 128 {
                            let dst = if op < 64 { a } else { REG[r] };
                            format!("{dst}=trace_read(ctx,{pair});")
                        } else {
                            let f = ["add", "adc", "sub", "sbc", "and", "xor", "or", "cp"][r];
                            format!("gb_{f}8(ctx,trace_read(ctx,{pair}));")
                        }
                    };
                    if matches!(op, 34 | 42 | 50 | 58) {
                        let f = if op < 48 { "add" } else { "sub" };
                        write!(code, "{pair}={pair}.wrapping_{f}(1);").unwrap();
                    }
                    (code, 8)
                }
                // A mapper change invalidates the resolved call path.
                0xea if i.value < 0x8000 => break,
                _ => {
                    let Some(p) = plain(i) else { break };
                    p
                }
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

pub(super) fn install(
    graph: &Graph,
    weights: &BTreeMap<Site, u64>,
    blocked: &mut BTreeSet<Site>,
    hooks: &mut BTreeMap<Site, String>,
    exits: &mut BTreeSet<Site>,
    policy: &Policy,
) {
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
        hooks.insert(entry,format!("if (*ctx).safe_ticks>{maximum} && (*ctx).wram_bank==1 && (*ctx).ime_pending==0 && !gb_stop_or_step(ctx){{{probe}'trace:{{{body}}}}}"));
    }
    eprintln!("{} instructions in cross-block paths", LIMIT - budget);
}
