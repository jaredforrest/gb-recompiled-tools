//! Physical function ownership, independent of the source language used to
//! discover it. All operands come from the ROM, including native hot loops.
use super::*;

/// Non-composable policies keep comparisons attributable and reproducible.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Mode {
    #[default]
    Standard,
    Compact,
    Resident,
    Outline,
    Split,
    Link,
    Leaf,
}
impl std::str::FromStr for Mode {
    type Err = String;
    fn from_str(name: &str) -> Result<Self, String> {
        match name {
            "standard" => Ok(Self::Standard),
            "resident" => Ok(Self::Resident),
            "compact" => Ok(Self::Compact),
            "outline" => Ok(Self::Outline),
            "split" => Ok(Self::Split),
            "link" => Ok(Self::Link),
            "leaf" => Ok(Self::Leaf),
            _ => Err(format!("unknown function mode {name}")),
        }
    }
}
#[derive(Default)]
pub(super) struct Layout {
    pub(super) mode: Mode,
    pub(super) fusion: Option<Vec<bool>>,
    pub(super) owners: BTreeMap<Site, Site>,
    pub(super) regions: Vec<xtensa::Region>,
    ram: BTreeMap<u16, usize>,
}
fn address(v: &str) -> Result<Site, String> {
    let (b, p) = v.split_once(':').ok_or("expected bank:pc")?;
    Ok(Site {
        bank: u16::from_str_radix(b, 16).map_err(|_| "bank")?,
        pc: u16::from_str_radix(p, 16).map_err(|_| "pc")?,
    })
}
pub(crate) fn symbol(s: Site) -> String {
    if s.bank == 0 {
        format!("body_{:04x}", s.pc)
    } else {
        format!("body_{:02x}_{:04x}", s.bank, s.pc)
    }
}
/// Parse and lower in a single operation so the ROM cannot change
/// between recovery of native regions and selection of continuations.
pub fn generate(rom: &[u8], map: &str, counts: &str) -> Result<(String, usize, String), String> {
    generate_with_mode(rom, map, counts, Mode::Standard)
}
pub fn generate_with_mode(
    rom: &[u8],
    map: &str,
    counts: &str,
    mode: Mode,
) -> Result<(String, usize, String), String> {
    let (mut layout, graph) = Layout::parse(rom, map)?;
    layout.mode = mode;
    layout.compile(rom, &graph, counts)
}
/// Counters follow emission order. Stable ties prefer earlier sites.
/// Counts affect only code size policy, never memory or timing guards.
fn select_fusions(profile: &str, limit: usize) -> Result<Vec<bool>, String> {
    let mut order = Vec::new();
    for (i, line) in profile.lines().enumerate() {
        let hits = line.parse::<u64>().map_err(|_| format!("bad WRAM count on line {}", i + 1))?;
        order.push((std::cmp::Reverse(hits), i));
    }
    if order.is_empty() {
        return Err("empty WRAM profile".into());
    }
    order.sort_unstable();
    let mut enabled = vec![false; order.len()];
    for (std::cmp::Reverse(hits), i) in order.into_iter().take(limit) {
        enabled[i] = hits != 0;
    }
    Ok(enabled)
}

pub fn generate_profiled(
    rom: &[u8],
    map: &str,
    counts: &str,
    profile: &str,
    limit: usize,
) -> Result<(String, usize, String), String> {
    if !cfg!(feature = "wram-fusion") {
        return Err("profile requires the wram-fusion feature".into());
    }
    let (mut layout, graph) = Layout::parse(rom, map)?;
    layout.mode = Mode::Resident;
    layout.fusion = Some(select_fusions(profile, limit)?);
    layout.compile(rom, &graph, counts)
}

pub fn validate(rom: &[u8], map: &str) -> Result<(), String> {
    Layout::parse(rom, map).map(|_| ())
}
impl Layout {
    /// Resolve only edges whose physical destination is statically known.
    pub(super) fn tail(&self, from: Site, pc: u16, owner: u32) -> Option<(String, u16)> {
        let bank = match pc {
            0..=0x3fff => 0,
            0x4000..=0x7fff if from.bank != 0 => from.bank,
            _ => return None,
        };
        let dest = *self.owners.get(&Site { bank, pc })?;
        (dest.key() != owner).then(|| (symbol(dest), bank))
    }
    fn parse(rom: &[u8], map: &str) -> Result<(Self, Graph), String> {
        if !(32768..=8 * 1024 * 1024).contains(&rom.len())
            || !rom.len().is_multiple_of(16384)
            || rom[0x143] == 0xc0
        {
            return Err("expected a complete DMG cartridge".into());
        }
        let mut result = Self::default();
        let mut graph = Graph::new();
        let mut names = BTreeSet::new();
        for line in map.lines() {
            let items: Vec<_> = line.split_whitespace().collect();
            match items.as_slice() {
                ["fn", head, pcs @ ..] if !pcs.is_empty() => {
                    let entry = address(head)?;
                    if !names.insert(entry) {
                        return Err("duplicate function".into());
                    }
                    for pc in pcs {
                        let pc = u16::from_str_radix(pc, 16)
                            .map_err(|_| "invalid instruction address")?;
                        let site = Site { pc, ..entry };
                        if pc >= 0x8000
                            || (pc < 0x4000) != (site.bank == 0)
                            || result.owners.insert(site, entry).is_some()
                        {
                            return Err(format!("invalid or overlapping site {site:?}"));
                        }
                        let i = site.decode(rom).ok_or("invalid or truncated instruction")?;
                        if profile_lower(i).is_none() {
                            return Err(format!("unsupported instruction {i:?}"));
                        }
                        graph.insert(site, i);
                    }
                    if result.owners.get(&entry) != Some(&entry) {
                        return Err("function head missing".into());
                    }
                }
                ["native", head, ends @ ..] if !ends.is_empty() => {
                    let entry = address(head)?;
                    let exits = ends
                        .iter()
                        .map(|s| u16::from_str_radix(s, 16))
                        .collect::<Result<BTreeSet<_>, _>>()
                        .map_err(|_| "invalid exit")?;
                    let region =
                        xtensa::Region::discover(rom, entry, |_| true, |pc| exits.contains(&pc))
                            .ok_or("invalid native region")?;
                    if result.regions.iter().any(|r| r.entry == entry) {
                        return Err("duplicate native head".into());
                    }
                    result.regions.push(region);
                }
                ["dma", pc, offset] => {
                    let pc = u16::from_str_radix(pc, 16).map_err(|_| "invalid RAM address")?;
                    let offset = offset.parse::<usize>().map_err(|_| "bad source offset")?;
                    if !(0xff80..=0xfff5).contains(&pc)
                        || !matches!(
                            rom.get(offset..),
                            Some([0x3e, _, 0xe0, 0x46, 0x3e, 0x28, 0x3d, 0x20, 0xfd, 0xc9, ..])
                        )
                        || result.ram.insert(pc, offset).is_some()
                    {
                        return Err("invalid DMA stub".into());
                    }
                }
                [] => (),
                _ => return Err("invalid function map".into()),
            }
        }
        if names.is_empty()
            || names.len() > 65535
            || result.regions.iter().any(|r| !graph.contains_key(&r.entry))
        {
            return Err("invalid function set".into());
        }
        Ok((result, graph))
    }
    fn compile(
        &self,
        rom: &[u8],
        graph: &Graph,
        counts: &str,
    ) -> Result<(String, usize, String), String> {
        let (mut code, n, asm) = super::compile(rom, graph, counts, &Policy::All, Some(self))?;
        let mut template =
            include_str!("../cartridge.rs.in").replace("ROM_BYTES", &rom.len().to_string());
        // Single-owner runtime. One nested call bounds target stack usage.
        template.push_str("\nstatic mut NESTED:bool=false;\n");
        // Keep rare scalar paths small without penalizing hot paths.
        template.push_str(
            r#"
#[inline(never)] unsafe fn cold_advance(ctx:*mut GBContext,n:u32){advance(ctx,n)}
#[inline(never)] unsafe fn cold_jump(ctx:*mut GBContext,to:u16,n:u8){jump(ctx,to,n)}
#[inline(never)] unsafe fn cold_load(ctx:*mut GBContext,a:u16,n:u8)->u8{load(ctx,a,n)}
#[inline(never)] unsafe fn cold_store(ctx:*mut GBContext,a:u16,value:u8,n:u8){store(ctx,a,value,n)}
"#,
        );
        if self.mode == Mode::Resident {
            template.push_str(r#"
// Keep the one-level nested dispatch guard in a single instruction-RAM copy.
// A zero bank denotes the fixed window, never a switched mapping test.
#[inline(never)] unsafe fn cold_nested(ctx:*mut GBContext, callee:unsafe extern "C" fn(*mut GBContext),
    target_bank:u16, return_bank:u16, next:u16)->bool {
    let mapped=|bank:u16| bank==0 || u16::from(((*ctx).rom_bank_low&127).max(1)&63)==bank;
    if NESTED || (*ctx).safe_ticks==0 || !mapped(target_bank) { return false; }
    NESTED=true;
    callee(ctx);
    NESTED=false;
    (*ctx).pc==next && (*ctx).safe_ticks!=0 && !gb_stop_or_step(ctx) && (*ctx).halted==0 && mapped(return_bank)
}
"#);
        }
        if matches!(self.mode, Mode::Compact | Mode::Resident) {
            template.push_str(r#"
#[inline(never)] unsafe fn cold_call(ctx:*mut GBContext,to:u16,next:u16){gbrt_timed_call(ctx,to,next)}
#[inline(never)] unsafe fn cold_ret(ctx:*mut GBContext){gbrt_timed_ret(ctx)}
#[inline(never)] unsafe fn cold_ret_cc(ctx:*mut GBContext){gbrt_timed_ret_cc(ctx)}
"#);
            // Keep shared bus paths near the timed CPU helpers. Code and
            // constants are independent of the cartridge and training route.
            template = template.replace(
                "#[inline(never)] unsafe fn cold_",
                "#[cfg_attr(target_arch=\"xtensa\",link_section=\".iram1\")] #[inline(never)] unsafe fn cold_",
            );
        }
        // Code copied to HRAM is mutable. Only use the decoded source
        // after checking the live bytes, and retain normal timed DMA handling.
        for (&pc, &offset) in &self.ram {
            let name = symbol(Site { bank: 0, pc });
            let value = rom[offset + 1];
            writeln!(code,r#"#[no_mangle] #[inline(never)] unsafe fn {name}(ctx:*mut GBContext)->bool{{
                s3_leave(ctx);
                if (*ctx).halt_bug!=0 || gbrt_match_hram_bytes(ctx,{pc},rom_data.add({offset}),10)==0{{return false}}
                (*ctx).af.bytes_mut().a={value};
                (*ctx).pc={};gb_tick(ctx,8);
                if !gb_stop_or_step(ctx){{gbrt_try_execute_hram_stub(ctx,(*ctx).pc);}}
                true
            }}"#,pc+2).unwrap();
            template=template.replace("} else if gbrt_try_execute_hram_stub", &format!("}} else if pc=={pc} && {name}(ctx) {{if gb_stop_or_step(ctx){{break;}}continue;}} else if gbrt_try_execute_hram_stub"));
        }
        Ok((template + &code, n, asm))
    }
    pub(super) fn dispatch(&self, pages: &BTreeMap<u32, Vec<Instruction>>, rom: &[u8]) -> String {
        let mut functions = String::new();
        let mut lookup = vec![0usize; rom.len() / 128];
        let mut chunks = vec![[0u16; 128]];
        for (index, (&key, ops)) in pages.iter().enumerate() {
            write!(functions, "{},", symbol(Site::from_key(key))).unwrap();
            for op in ops {
                let slot = usize::from(op.site.bank) * 16384 + usize::from(op.site.pc % 16384);
                let row = &mut lookup[slot >> 7];
                if *row == 0 {
                    *row = chunks.len();
                    chunks.push([0; 128]);
                }
                chunks[*row][slot & 127] = (index + 1) as u16;
            }
        }
        // Native leaves test the event budget themselves. Both this table
        // and direct CALL edges must decline a delayed interrupt enable.
        let pending = if self.mode == Mode::Leaf {
            "(*ctx).ime_pending!=0 || "
        } else {
            ""
        };
        let row_type = if chunks.len() > 65536 { "u32" } else { "u16" };
        let attr = if self.mode == Mode::Resident {
            r#"#[cfg_attr(target_arch="xtensa",link_section=".iram1")]"#
        } else {
            ""
        };
        // The physical ROM offset includes the bank. Cache only successful
        // resolutions, never execution state. The generated game has a
        // single execution owner and immutable entry and body tables.
        let (probe, fill) = if self.mode == Mode::Resident {
            (r#"
            static mut TARGETS:[(usize,Option<F>);256]=[(0,None);256];
            let slot=(offset ^ (offset>>8) ^ (offset>>14)) & 255;
            let (tag, target)=TARGETS[slot];
            if tag==offset {
                if let Some(run)=target {run(ctx);return 1;}
            }"#, "TARGETS[slot]=(offset,Some(run));")
        } else {
            ("", "")
        };
        format!(
            r#"{attr}#[no_mangle] pub unsafe extern "C" fn extra_rom(ctx:*mut GBContext,bank:u32,addr:u32)->i32{{
            type F=unsafe extern "C" fn(*mut GBContext);
            static BODIES:&[F]=&[{functions}];
            static ROWS:&[{row_type}]=&{lookup:?};
            static ENTRIES:&[[u16;128]]=&{chunks:?};
            if {pending}(*ctx).halt_bug!=0 || addr>=0x8000 || (addr<0x4000)!=(bank==0) || bank>={}{{return 0}}
            let offset=(bank as usize)*16384+(addr as usize&16383);
            {probe}
            let id=ENTRIES[ROWS[offset>>7] as usize][offset&127];
            if id==0{{return 0}}
            let run=BODIES[id as usize-1];{fill}run(ctx);1
        }}"#,
            rom.len() / 16384
        )
    }
}
