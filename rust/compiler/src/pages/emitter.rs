use super::{
    accelerator, control, emit_run, functions, keep_boundary, leaf, native, polls_memory,
    profile_lower, window, xtensa, BTreeMap, BTreeSet, Graph, Instruction, Layout, Mode, Site,
    COND,
};
use crate::text::SourceText;

mod arms;
mod jump;
mod native_paths;
mod persistent;
mod routing;
use routing::{pair, partition, table};
type Pages = BTreeMap<u32, Vec<Instruction>>;
type Targets = BTreeSet<(u16, u16)>;
type Aliases = BTreeMap<u32, u32>;
struct Emitter<'a> {
    rom: &'a [u8],
    hooks: &'a BTreeMap<Site, String>,
    weights: Option<&'a BTreeMap<Site, u64>>,
    layout: Option<&'a Layout>,
    mode: Mode,
    targets: Targets,
    aliases: Aliases,
    compiled: BTreeSet<u32>,
}
#[derive(Default)]
pub(super) struct Profile<'a> {
    pub(super) regions: &'a [&'a xtensa::Region],
    pub(super) hooks: BTreeMap<Site, String>,
    pub(super) weights: Option<&'a BTreeMap<Site, u64>>,
}
pub(super) fn emit_pages(
    rom: &[u8],
    graph: &Graph,
    profile: Profile<'_>,
    layout: Option<&Layout>,
    asm: &mut String,
) -> Result<(String, usize), String> {
    let mut candidate = 0;
    let (mut pages, count, targets) = partition(graph, layout);
    let mut aliases = Aliases::new();
    let mut dispatch = if layout.is_some() {
        String::new()
    } else {
        pair(graph, &mut pages, &mut aliases);
        table(rom, &pages, &aliases)
    };
    let compiled: BTreeSet<_> = pages.keys().copied().collect();
    let mut src = String::new();
    let mode = layout.map_or(Mode::Standard, |l| l.mode);
    let mut entries = BTreeMap::<u32, Vec<Instruction>>::new();
    let emitter = Emitter {
        rom,
        hooks: &profile.hooks,
        weights: profile.weights,
        layout,
        mode,
        targets,
        aliases,
        compiled,
    };
    let expanded;
    let emitter = if cfg!(feature = "whole-native") && emitter.profiled() {
        expanded = emitter.native_paths(&pages, asm);
        Emitter {
            hooks: &expanded,
            ..emitter
        }
    } else {
        emitter
    };
    for page in pages {
        emitter.emit_page(page, asm, &mut src, &mut entries, &mut candidate);
    }
    if let Some(plan) = layout {
        if plan.persistent() {
            plan.emit_persistent(profile.regions, rom, &entries, asm);
        }
        dispatch = plan.dispatch(&entries, rom);
        // Page templates return a progress flag for unknown entries. Body
        // lookups already checked the entry, so the optimized ABI is void.
        src = src.replace("return 1;", "return;").replace("hit=1;", "");
    }
    verify_candidates(layout, candidate)?;
    Ok((dispatch + &src, count))
}
fn verify_candidates(layout: Option<&Layout>, candidate: usize) -> Result<(), String> {
    if let Some(mask) = layout.and_then(|l| l.fusion.as_ref()) {
        if mask.len() != candidate {
            return Err(format!(
                "expected {candidate} WRAM counts, got {}",
                mask.len()
            ));
        }
    }
    Ok(())
}
impl Emitter<'_> {
    fn name(&self, key: u32) -> String {
        let layout = self.layout;
        if layout.is_some() {
            functions::symbol(Site::from_key(key))
        } else {
            format!("page_{key}")
        }
    }
    fn leaf(&self, ops: &[Instruction], fun: &str, asm: &mut String, src: &mut String) {
        let Self {
            mode, rom, hooks, ..
        } = *self;
        if mode == Mode::Leaf
            && ops.len() == 2
            && ops.iter().all(|i| {
                !hooks.contains_key(&i.site)
                    && accelerator(window(rom, i.site), i.site.pc).is_empty()
            })
            && leaf::emit(ops, fun, asm)
        {
            src.emit_line(format_args!(
                r#"#[cfg(target_arch="xtensa")] extern "C" {{fn {fun}(ctx:*mut GBContext);}}
#[cfg(target_arch="xtensa")] const _:()={{
assert!(core::mem::offset_of!(GBContext,control.stop_or_step)==24);
}};
#[cfg(not(target_arch="xtensa"))]"#
            ));
        }
    }
}
impl Emitter<'_> {
    fn profiled(&self) -> bool {
        self.layout.is_some_and(|l| l.fusion.is_some())
    }
    fn expanded(&self) -> bool {
        cfg!(feature = "expanded-chain") && self.profiled()
    }
    fn hot(&self, site: Site) -> bool {
        self.weights
            .and_then(|w| w.get(&site))
            .copied()
            .unwrap_or(0)
            >= if self.expanded() { 100 } else { 1000 }
    }
    fn split(&self, ops: &[Instruction]) -> bool {
        self.mode == Mode::Split && ops.len() >= 48 && ops.iter().any(|i| self.hot(i.site))
    }
    fn header(&self, fun: &str, src: &mut String) {
        if self.layout.is_some() {
            src.emit_line(format_args!(
                "#[no_mangle] #[inline(never)] unsafe extern \"C\" fn {fun}(ctx:*mut \
                GBContext){{let mut pc=(*ctx).pc;'page:loop{{match pc{{"
            ));
        } else {
            src.emit_line(format_args!(
                "#[inline(never)] unsafe fn {fun}(ctx:*mut GBContext,mut pc:u16,\
                depth:u8)->i32 {{let mut hit=0;'page:loop{{match pc{{"
            ));
        }
    }
}

impl Emitter<'_> {
    fn emit_page(
        &self,
        (key, ops): (u32, Vec<Instruction>),
        asm: &mut String,
        src: &mut String,
        entries: &mut Pages,
        candidate: &mut usize,
    ) {
        let fun = self.name(key);
        self.leaf(&ops, &fun, asm, src);
        if self.layout.is_some() && ops.len() == 1 && ops[0].op == 0xc9 {
            entries.insert(key, ops);
            src.emit_line(format_args!(
                "#[no_mangle] #[inline(never)] unsafe extern \"C\" fn {fun}(ctx:*mut \
                GBContext){{gbrt_timed_ret(ctx);}}"
            ));
            return;
        }
        let start = src.len();
        self.header(&fun, src);
        self.arms(key, &ops, src, entries, candidate);
        if cfg!(feature = "word-dispatch")
            && self.mode == Mode::Resident
            && self.profiled()
            && ops.len() >= 32
        {
            // Keep only the local selector in a native word. All entries
            // and indirect continuations come from the 16-bit context.
            // Other assignments are already resolved 16-bit destinations.
            let body = src.split_off(start);
            src.push_str(
                &body
                    .replace("pc=(*ctx).pc;", "pc=u32::from((*ctx).pc);")
                    .replace("(*ctx).pc=pc;", "(*ctx).pc=pc as u16;"),
            );
        }
    }
}
