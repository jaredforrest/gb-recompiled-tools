use super::{
    accelerator, emit_pages, polls_memory, trace, window, xtensa, BTreeMap, BTreeSet, Graph,
    Layout, Policy, Site,
};
type Weights = BTreeMap<Site, u64>;
type Loops = BTreeSet<(std::cmp::Reverse<u64>, Site, u16)>;
type Hooks = BTreeMap<Site, String>;
fn parse_counts(counts: &str) -> Result<Weights, String> {
    let mut weights = BTreeMap::new();
    for row in counts.lines() {
        let (n, addr) = row.split_once(' ').ok_or("bad count")?;
        let (bank, pc) = addr.split_once(':').ok_or("bad site")?;
        weights.insert(
            Site {
                bank: u16::from_str_radix(bank, 16).map_err(|_| "bank")?,
                pc: u16::from_str_radix(pc, 16).map_err(|_| "pc")?,
            },
            n.parse::<u64>().map_err(|_| "count")?,
        );
    }
    Ok(weights)
}
fn loop_sites(
    rom: &[u8],
    graph: &Graph,
    weights: &Weights,
    occupied: &mut BTreeSet<Site>,
) -> Loops {
    let mut loops = BTreeSet::new();
    for i in graph.values() {
        if !accelerator(window(rom, i.site), i.site.pc).is_empty() {
            occupied.insert(i.site);
        }
        if let Some(pc) = i
            .target()
            .filter(|&x| x <= i.site.pc && x >> 14 == i.site.pc >> 14)
        {
            let entry = Site { pc, ..i.site };
            if let Some(&n) = weights.get(&entry) {
                if n >= 500
                    && !polls_memory(rom, *i)
                    && !matches!(i.op, 0xcd | 0xc4 | 0xcc | 0xd4 | 0xdc)
                {
                    loops.insert((std::cmp::Reverse(n), entry, i.site.pc));
                }
            }
        }
    }
    loops
}
fn install_calls(rom: &[u8], graph: &Graph, occupied: &mut BTreeSet<Site>) -> Hooks {
    let mut hooks = BTreeMap::new();
    for &i in graph.values() {
        if i.op != 0xcd || i.value >= 0x8000 || (i.value >= 0x4000 && i.site.bank == 0) {
            continue;
        }
        let target = Site {
            bank: if i.value < 0x4000 { 0 } else { i.site.bank },
            pc: i.value,
        };
        if let [0xf0, n, 0xa7, 0xc8, ..] = window(rom, target) {
            if (128..255).contains(n) {
                let slot = n - 128;
                let next = i.next();
                hooks.insert(i.site,format!("if (*ctx).sp.wrapping_sub(0xc002)<=8190 && (*ctx).wram_bank==1 \
                    && *(*ctx).hram.add({slot})==0 && reserve(ctx,60){{stack_store(ctx,{next});(*ctx).sp+=2;\
                    (*ctx).af.bytes_mut().a=0;gb_and8(ctx,0);(*ctx).pc={next};pc={next};hit=1;continue;}}"));
                occupied.insert(i.site);
            }
        }
    }
    hooks
}
fn discover(
    rom: &[u8],
    loops: Loops,
    occupied: &mut BTreeSet<Site>,
    hooks: &Hooks,
) -> Vec<xtensa::Region> {
    let mut automatic = Vec::new();
    for (_, entry, end) in loops {
        if occupied.contains(&entry) {
            continue;
        }
        let Some(region) = xtensa::Region::discover(
            rom,
            entry,
            |_| true,
            |pc| pc < entry.pc || pc > end || occupied.contains(&Site { pc, ..entry }),
        ) else {
            continue;
        };
        if !region.sites.contains(&end)
            || region.blocks_len() > 24
            || region.assembly().lines().count() > 620
        {
            continue;
        }
        occupied.extend(region.sites.iter().map(|&pc| Site { pc, ..entry }));
        automatic.push(region);
        if hooks.len() + automatic.len() >= 64 {
            break;
        }
    }
    automatic
}
pub(super) fn compile(
    rom: &[u8],
    graph: &Graph,
    counts: &str,
    policy: &Policy,
    layout: Option<&Layout>,
) -> Result<(String, usize, String), String> {
    let weights = parse_counts(counts)?;
    let mut occupied = BTreeSet::new();
    let mut loops = loop_sites(rom, graph, &weights, &mut occupied);
    let mut hooks = install_calls(rom, graph, &mut occupied);
    let mut exits = BTreeSet::new();
    let mut asm = String::new();
    let mut regions = vec![];
    if let Some(plan) = layout {
        regions.extend(plan.regions.iter());
        if !plan.regions.is_empty() {
            loops.clear();
        }
    }
    let automatic = discover(rom, loops, &mut occupied, &hooks);
    regions.extend(&automatic);
    for &region in &regions {
        let entry = region.entry;
        exits.extend(region.exits().into_iter().map(|pc| Site { pc, ..entry }));
        hooks.insert(entry, region_hook(region));
        occupied.extend(region.sites.iter().map(|&pc| Site { pc, ..entry }));
        if !layout.is_some_and(Layout::persistent) {
            asm.push_str(&region.assembly());
        }
        if layout.is_none() && hooks.len() >= 64 {
            break;
        }
    }
    if !asm.is_empty() {
        eprintln!("{} native regions", asm.matches(".global ").count());
    }
    exits.extend(trace::install(
        graph,
        &weights,
        &mut occupied,
        &mut hooks,
        policy,
    ));
    for site in exits {
        if graph.contains_key(&site) {
            hooks
                .entry(site)
                .or_insert_with(|| accelerator(window(rom, site), site.pc));
        }
    }
    let profile = super::emitter::Profile {
        regions: &regions,
        hooks,
        weights: Some(&weights),
    };
    let (code, n) = emit_pages(rom, graph, profile, layout, &mut asm)?;
    Ok((code, n, asm))
}

pub(super) fn region_hook(region: &xtensa::Region) -> String {
    let entry = region.entry;
    let name = region.name();
    let pc = entry.pc;
    format!(
        "#[cfg(target_arch=\"xtensa\")] if (*ctx).safe_ticks!=0 && (*ctx).wram_bank==1 && \
            (*ctx).ime_pending==0 && !gb_stop_or_step(ctx){{extern \"C\"{{fn {name}(ctx:*mut GBContext);\
            }}{name}(ctx);if (*ctx).pc!={pc}{{pc=(*ctx).pc;hit=1;continue;}}}}"
    )
}
