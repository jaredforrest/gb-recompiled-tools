//! Recover function ownership from an unordered set of banked code symbols.
//! A symbol is a hard boundary. Never guess which bank a fixed-ROM jump selects.
use super::{functions, profile_lower, select, BTreeMap, BTreeSet, Site, VecDeque};
use crate::text::SourceText;
pub fn discover(rom: &[u8], symbols: &str) -> Result<String, String> {
    trained(rom, symbols, None)
}

pub fn trained(rom: &[u8], symbols: &str, counts: Option<&str>) -> Result<String, String> {
    if !(32768..=8 * 1024 * 1024).contains(&rom.len())
        || !rom.len().is_multiple_of(16384)
        || rom[0x143] == 0xc0
    {
        return Err("expected complete DMG ROM".into());
    }
    let (mut roots, dma) = symbols_from(rom, symbols)?;
    let (mut owners, seen) = follow(rom, &roots)?;
    if let Some(rows) = counts {
        augment(rom, rows, &mut roots, &seen, &mut owners)?;
    }
    let mut map = String::new();
    for (s, pcs) in owners {
        map.emit(format_args!("fn {:02x}:{:04x}", s.bank, s.pc));
        for pc in pcs {
            map.emit(format_args!(" {pc:04x}"))
        }
        map.push('\n');
    }
    if let Some(pc) = dma {
        let mut matches = rom.windows(10).enumerate().filter(|(_, b)| {
            matches!(b, [0x3e, _, 0xe0, 0x46, 0x3e, 0x28, 0x3d, 0x20, 0xfd, 0xc9])
        });
        let (Some((offset, _)), None) = (matches.next(), matches.next()) else {
            return Err("missing or ambiguous DMA source".into());
        };
        map.emit_line(format_args!("dma {pc:04x} {offset}"));
    }
    functions::validate(rom, &map)?;
    Ok(map)
}
type Roots = BTreeSet<Site>;
type Owners = BTreeMap<Site, BTreeSet<u16>>;
fn symbols_from(rom: &[u8], symbols: &str) -> Result<(Roots, Option<u16>), String> {
    let mut roots = BTreeSet::new();
    let mut dma = None;
    for (n, line) in symbols.lines().enumerate() {
        let mut words = line
            .split_once(';')
            .map_or(line, |(code, _)| code)
            .split_whitespace();
        let Some(addr) = words.next() else { continue };
        let bad = || format!("invalid symbol on line {}", n + 1);
        let (b, p) = addr.split_once(':').ok_or_else(bad)?;
        let bank = u16::from_str_radix(b, 16).map_err(|_| bad())?;
        let pc = u16::from_str_radix(p, 16).map_err(|_| bad())?;
        if pc >= 0x8000 {
            if words.next() == Some("hram_dma")
                && (bank != 0 || !(0xff80..=0xfff5).contains(&pc) || dma.replace(pc).is_some())
            {
                return Err(bad());
            }
            continue;
        }
        if (bank == 0) != (pc < 0x4000) || usize::from(bank) >= rom.len() / 16384 {
            return Err(bad());
        }
        roots.insert(Site { bank, pc });
    }
    if roots.is_empty() {
        return Err("missing code symbols".into());
    }
    Ok((roots, dma))
}
fn follow(rom: &[u8], roots: &Roots) -> Result<(Owners, Roots), String> {
    let mut owners = BTreeMap::<Site, BTreeSet<u16>>::new();
    let mut seen = roots.clone();
    let mut todo: VecDeque<_> = roots.iter().map(|&s| (s, s)).collect();
    while let Some((head, site)) = todo.pop_front() {
        let Some(i) = site.decode(rom).filter(|i| profile_lower(*i).is_some()) else {
            if site == head {
                return Err(format!("unsupported or truncated entry {site:?}"));
            }
            continue;
        };
        owners.entry(head).or_default().insert(site.pc);
        let branch = matches!(
            i.op,
            0x18 | 0x20 | 0x28 | 0x30 | 0x38 | 0xc2 | 0xc3 | 0xca | 0xd2 | 0xda
        );
        for pc in i
            .falls_through()
            .then(|| i.next())
            .into_iter()
            .chain(i.target().filter(|_| branch))
        {
            if pc >> 14 != site.pc >> 14 {
                continue;
            }
            let next = Site { pc, ..site };
            if seen.insert(next) {
                todo.push_back((head, next));
            }
        }
    }
    Ok((owners, seen))
}
fn augment(
    rom: &[u8],
    rows: &str,
    roots: &mut Roots,
    seen: &Roots,
    owners: &mut Owners,
) -> Result<(), String> {
    // Execution supplies additional entry points for indirect control flow.
    // Only physical ROM addresses are imported. Decode their bytes afresh.
    const SITE_BUDGET: usize = 22_000;
    let sampled = select(rom, rows, SITE_BUDGET.saturating_sub(roots.len()))?;
    for (&site, &i) in &sampled {
        if !seen.contains(&site) && profile_lower(i).is_some() {
            let head = roots
                .range(..=site)
                .next_back()
                .filter(|h| h.bank == site.bank)
                .copied()
                .unwrap_or_else(|| {
                    roots
                        .range(site..)
                        .next()
                        .copied()
                        .filter(|h| h.bank == site.bank)
                        .unwrap_or(site)
                });
            roots.insert(head);
            owners.entry(head).or_default().insert(site.pc);
        }
    }
    // Prefer sampled sites and explicit entries under flash pressure.
    let mut spare = SITE_BUDGET.saturating_sub(sampled.len() + roots.len());
    for (head, pcs) in owners {
        pcs.retain(|&pc| {
            if pc == head.pc || sampled.contains_key(&Site { pc, ..*head }) {
                true
            } else if spare > 0 {
                spare -= 1;
                true
            } else {
                false
            }
        });
    }
    Ok(())
}

/// Infer entry boundaries only from observed instructions. Unobserved targets
/// and unresolved bank switches stay on the normal fallback path.
pub fn sampled_symbols(rom: &[u8], counts: &str) -> Result<String, String> {
    let sites = select(rom, counts, usize::MAX)?;
    let mut roots = Roots::new();
    for (&site, i) in &sites {
        if site.bank == 0 && (site.pc == 0x100 || site.pc < 0x68 && site.pc % 8 == 0) {
            roots.insert(site);
        }
        if !matches!(i.op, 0xc4 | 0xcc | 0xcd | 0xd4 | 0xdc) {
            continue;
        }
        let pc = i.value;
        let bank = match pc {
            0..=0x3fff => 0,
            0x4000..=0x7fff if site.bank != 0 => site.bank,
            _ => continue,
        };
        let target = Site { bank, pc };
        if sites.contains_key(&target) {
            roots.insert(target);
        }
    }
    let mut symbols = String::new();
    for site in roots {
        symbols.emit_line(format_args!("{:02x}:{:04x}", site.bank, site.pc));
    }
    Ok(symbols)
}

#[cfg(test)]
mod sampled_tests {
    use super::*;
    #[test]
    fn observed_calls_respect_banks_and_vectors() {
        let mut rom = vec![0u8; 49152];
        rom[0x100..0x103].copy_from_slice(&[0xcd, 0x20, 0x40]);
        rom[0x8000..0x8009]
            .copy_from_slice(&[0xcc, 0x30, 0x40, 0xcd, 0x00, 0x02, 0xcd, 0x40, 0x40]);
        let rows = "1 00:0100\n2 00:0040\n1 01:4020\n1 02:4000\n1 02:4003\n1 02:4006\n1 00:0200\n1 01:4030\n1 02:4030";
        assert_eq!(
            sampled_symbols(&rom, rows).unwrap(),
            "00:0040\n00:0100\n00:0200\n02:4030\n"
        );
    }
}
