use super::{
    accelerator, control, keep_boundary, window, Emitter, Instruction, Layout, Mode, Pages,
};
use crate::text::SourceText;
// A short chain keeps all original entry PCs and side exits. A jump
// to a later member can bypass the function's large switch. Back edges
// and exits to any other PC always re-enter the normal dispatch loop.
#[derive(Clone, Copy)]
struct Arm {
    pc: u16,
    start: usize,
    hooks: usize,
    body: usize,
    end: usize,
}

fn stitch(src: &mut String, chain: &mut Vec<Arm>) {
    if chain.len() > 1 {
        let base = chain[0].start;
        let old = src.split_off(base);
        for (i, arm) in chain.iter().enumerate() {
            if i != 0 {
                src.push('|');
            }
            src.emit(format_args!("{}", arm.pc));
        }
        src.push_str("=>{");
        for arm in chain.iter() {
            let hooks = &old[arm.hooks - base..arm.body - base];
            // Keep accelerator hooks outside the local step label. Only
            // the straight-line instruction emitter can exit to this label.
            let step = old[arm.body - base..arm.end - base].replace("continue;", "break 'step;");
            src.emit_line(format_args!("if pc=={}{{{hooks}'step:{{{step}}}}}", arm.pc));
        }
        src.push_str("continue 'page;}\n");
    }
    chain.clear();
}
impl Emitter<'_> {
    pub(super) fn arms(
        &self,
        key: u32,
        ops: &[Instruction],
        src: &mut String,
        entries: &mut Pages,
        candidate: &mut usize,
    ) {
        let mut rare = String::new();
        let mut hot = Vec::new();
        let split = self.split(ops);
        let mut chain = Vec::new();
        let mut n = 0;
        while n < ops.len() {
            let first = ops[n];
            let eligible = self.mode == Mode::Resident
                && ops.len() >= if self.expanded() { 8 } else { 16 }
                && self.hot(first.site);
            if !eligible || chain.len() == 4 {
                stitch(src, &mut chain);
            }
            let arm_start = src.len();
            if self.layout.is_some() {
                entries.entry(key).or_default().push(first);
            }
            let pc = first.site.pc;
            let (cold, hooks) = self.open(src, first);
            if split && !cold {
                hot.push(pc)
            }
            let body = src.len();
            let start = n;
            n = self.end(ops, start, cold);
            let last = ops[n - 1];
            self.emit_body(key, &ops[start..n], cold, src, candidate);
            if self.continuation(last, src) {
                if eligible {
                    chain.clear()
                }
            } else if eligible {
                chain.push(Arm {
                    pc,
                    start: arm_start,
                    hooks,
                    body,
                    // continuation finishes every chain member with a closing brace and newline.
                    end: src.len() - "}\n".len(),
                });
                if ends_chain(ops, n, last) {
                    stitch(src, &mut chain);
                }
            }
            if split && cold {
                rare.push_str(&src.split_off(arm_start));
            }
        }
        finish(self.layout, src, rare, hot);
    }
    fn open(&self, src: &mut String, first: Instruction) -> (bool, usize) {
        let Self {
            layout,
            rom,
            hooks,
            weights,
            mode,
            ..
        } = *self;
        let pc = first.site.pc;
        let hook = hooks
            .get(&first.site)
            .cloned()
            .unwrap_or_else(|| accelerator(window(rom, first.site), pc));
        src.emit(format_args!("{pc}=>{{"));
        let hooks = src.len();
        if layout.is_none() {
            src.push_str(&hook);
        }
        src.push('\n');
        // A cold entry keeps its scalar continuation. For hot runs
        // only, amortize event guards across adjacent operations.
        let cold = layout.is_some()
            && weights
                .and_then(|w| w.get(&first.site))
                .copied()
                .unwrap_or(0)
                < 100;
        // Let LLVM keep live guest registers across common timing guards.
        // Bound flash growth by leaving cold and memory helpers outlined.
        if cfg!(feature = "hot-registers")
            && mode == Mode::Resident
            && weights.and_then(|w| w.get(&first.site)).copied().unwrap_or(0) >= 4096
        {
            src.push_str("use self::{cold_load as load,cold_store as store};");
        } else if cold || matches!(mode, Mode::Compact | Mode::Resident) {
            src.push_str("use self::{cold_advance as advance,cold_jump as jump,cold_load as load,cold_store \
                as store};");
        }
        if layout.is_some() {
            src.push_str(&hook);
        }
        (cold, hooks)
    }
    pub(super) fn end(&self, ops: &[Instruction], mut n: usize, cold: bool) -> usize {
        let Self {
            rom,
            weights,
            hooks,
            ref targets,
            ..
        } = *self;
        loop {
            let i = ops[n];
            n += 1;
            if control(i)
                || cold
                || n == ops.len()
                || ops[n].site.pc != i.next()
                || keep_boundary(i.site, ops[n].site, weights)
                || targets.contains(&(0, i.next()))
                || targets.contains(&(i.site.bank, i.next()))
                || hooks.contains_key(&ops[n].site)
                || !accelerator(window(rom, ops[n].site), ops[n].site.pc).is_empty()
            {
                break;
            }
        }
        n
    }
}
fn finish(layout: Option<&Layout>, src: &mut String, rare: String, hot: Vec<u16>) {
    if layout.is_some() {
        if rare.is_empty() || hot.is_empty() {
            src.push_str(&rare);
            src.push_str("_=>return,} pc=(*ctx).pc; } }\n");
        } else {
            let targets = hot.iter().map(u16::to_string).collect::<Vec<_>>().join("|");
            let arms = rare
                .replace("return 1;", "return None;")
                .replace("return;", "return None;");
            src.emit_line(format_args!(r#"_=>{{
                    #[cold] #[inline(never)] unsafe fn rare(ctx:*mut GBContext,mut pc:u16)->Option<u16>{{
                        'page:loop{{match pc{{{arms}
                        {targets}=>return Some(pc),_=>return None,}}pc=(*ctx).pc;}}
                    }}
                    match rare(ctx,pc){{Some(next)=>{{pc=next;continue;}},None=>return,}}
                }} }}pc=(*ctx).pc; }} }}"#));
        }
    } else {
        src.push_str("_=>return hit,} hit=1;pc=(*ctx).pc; } }\n");
    }
}
fn ends_chain(ops: &[Instruction], n: usize, last: Instruction) -> bool {
    n == ops.len()
        || ops[n].site.pc != last.next()
        || matches!(last.op, 0xc3 | 0x18 | 0xc9 | 0xd9 | 0xe9)
}
