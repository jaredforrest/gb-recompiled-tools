use super::{address, profile_lower, xtensa, BTreeSet, Graph, Layout, Site};
impl Layout {
    pub(super) fn parse(rom: &[u8], map: &str) -> Result<(Self, Graph), String> {
        validate_rom(rom)?;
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
                    result.add_function(rom, entry, pcs, &mut graph)?;
                }
                ["native", head, ends @ ..] if !ends.is_empty() => {
                    result.add_region(rom, head, ends)?;
                }
                ["dma", pc, offset] => {
                    result.add_dma(rom, pc, offset)?;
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
    fn add_function(
        &mut self,
        rom: &[u8],
        entry: Site,
        pcs: &[&str],
        graph: &mut Graph,
    ) -> Result<(), String> {
        for pc in pcs {
            let pc = u16::from_str_radix(pc, 16).map_err(|_| "invalid instruction address")?;
            let site = Site { pc, ..entry };
            if pc >= 0x8000
                || (pc < 0x4000) != (site.bank == 0)
                || self.owners.insert(site, entry).is_some()
            {
                return Err(format!("invalid or overlapping site {site:?}"));
            }
            let i = site.decode(rom).ok_or("invalid or truncated instruction")?;
            if profile_lower(i).is_none() {
                return Err(format!("unsupported instruction {i:?}"));
            }
            graph.insert(site, i);
        }
        if self.owners.get(&entry) != Some(&entry) {
            return Err("function head missing".into());
        }
        Ok(())
    }
    fn add_region(&mut self, rom: &[u8], head: &str, ends: &[&str]) -> Result<(), String> {
        let entry = address(head)?;
        let exits = ends
            .iter()
            .map(|s| u16::from_str_radix(s, 16))
            .collect::<Result<BTreeSet<_>, _>>()
            .map_err(|_| "invalid exit")?;
        let region = xtensa::Region::discover(rom, entry, |_| true, |pc| exits.contains(&pc))
            .ok_or("invalid native region")?;
        if self.regions.iter().any(|r| r.entry == entry) {
            return Err("duplicate native head".into());
        }
        self.regions.push(region);
        Ok(())
    }
    fn add_dma(&mut self, rom: &[u8], pc: &str, offset: &str) -> Result<(), String> {
        let pc = u16::from_str_radix(pc, 16).map_err(|_| "invalid RAM address")?;
        let offset = offset.parse::<usize>().map_err(|_| "bad source offset")?;
        if !(0xff80..=0xfff5).contains(&pc)
            || !matches!(
                rom.get(offset..),
                Some([0x3e, _, 0xe0, 0x46, 0x3e, 0x28, 0x3d, 0x20, 0xfd, 0xc9, ..])
            )
            || self.ram.insert(pc, offset).is_some()
        {
            return Err("invalid DMA stub".into());
        }
        Ok(())
    }
}
fn validate_rom(rom: &[u8]) -> Result<(), String> {
    if !(32768..=8 * 1024 * 1024).contains(&rom.len())
        || !rom.len().is_multiple_of(16384)
        || rom[0x143] == 0xc0
    {
        return Err("expected a complete DMG cartridge".into());
    }
    Ok(())
}
