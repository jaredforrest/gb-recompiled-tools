//! Physical function ownership, independent of the source language used to
//! discover it. All operands come from the ROM, including native hot loops.
use super::{profile_lower, xtensa, BTreeMap, BTreeSet, Graph, Instruction, Policy, Site};
use crate::text::SourceText;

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
        let hits = line
            .parse::<u64>()
            .map_err(|_| format!("bad WRAM count on line {}", i + 1))?;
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
}
mod parse;
mod template;
impl Layout {
    pub(super) fn dispatch(&self, pages: &BTreeMap<u32, Vec<Instruction>>, rom: &[u8]) -> String {
        let (functions, lookup, chunks) = dispatch_tables(pages, rom);
        // Native leaves test the event budget themselves. Both this table and
        // direct CALL edges must decline a delayed interrupt enable.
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
            (
                r#"
            static mut TARGETS:[(usize,Option<F>);256]=[(0,None);256];
            let slot=(offset ^ (offset>>8) ^ (offset>>14)) & 255;
            let (tag, target)=TARGETS[slot];
            if tag==offset {
                if let Some(run)=target {run(ctx);return 1;}
            }"#,
                "TARGETS[slot]=(offset,Some(run));",
            )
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
fn dispatch_tables(
    pages: &BTreeMap<u32, Vec<Instruction>>,
    rom: &[u8],
) -> (String, Vec<usize>, Vec<[u16; 128]>) {
    let mut functions = String::new();
    let mut lookup = vec![0usize; rom.len() / 128];
    let mut chunks = vec![[0u16; 128]];
    for (index, (&key, ops)) in pages.iter().enumerate() {
        functions.emit(format_args!("{},", symbol(Site::from_key(key))));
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
    (functions, lookup, chunks)
}
