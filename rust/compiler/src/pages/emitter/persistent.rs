use super::{xtensa::Region, BTreeSet, Layout, Pages, Site};

impl Layout {
    pub(in crate::pages) fn persistent(&self) -> bool {
        cfg!(feature = "persistent-native")
            && self.fusion.is_some()
            && !cfg!(feature = "whole-native")
    }

    // Wait for scalar emission before choosing continuations. Extending
    // an existing entry keeps its calling convention and all WRAM indices.
    pub(super) fn emit_persistent(
        &self,
        regions: &[&Region],
        rom: &[u8],
        pages: &Pages,
        asm: &mut String,
    ) {
        let entries: BTreeSet<_> = pages.values().flatten().map(|i| i.site).collect();
        let mut extended = 0;
        let mut additional = 0;
        for region in regions {
            if let Some(path) = extend(region, rom, &entries) {
                extended += 1;
                additional += path.sites.len() - region.sites.len();
                asm.push_str(&path.assembly());
            } else {
                asm.push_str(&region.assembly());
            }
        }
        eprintln!(
            "{} native regions, {extended} extended by {additional} sites",
            regions.len()
        );
    }
}

// Retain the guest register file across former loop exits. Every
// block checks its own cycle budget and indirect memory guards. Even
// an early stop must have a valid dispatch entry in this physical bank.
fn extend(region: &Region, rom: &[u8], entries: &BTreeSet<Site>) -> Option<Region> {
    let entry = region.entry;
    let path = Region::discover_path(rom, entry, |_| true, |_| false, true)?;
    if path.sites.len() <= region.sites.len()
        || !region.sites.is_subset(&path.sites)
        || path.blocks_len() > 28
        || path.assembly().lines().count() > 700
    {
        return None;
    }
    let prior = region.exits();
    path.exits()
        .difference(&prior)
        .all(|&pc| entries.contains(&Site { pc, ..entry }))
        .then_some(path)
}

#[test]
fn persistent_exit_needs_a_dispatch_target() {
    let rom = [0x78, 0x47, 0x78, 0x47, 0x20, 0xfa, 0x78, 0x47, 0x76];
    let at = |pc| Site { bank: 0, pc };
    let original = Region::discover(&rom, at(0), |_| true, |pc| pc >= 6).unwrap();
    assert!(extend(&original, &rom, &BTreeSet::new()).is_none());
    let longer = extend(&original, &rom, &BTreeSet::from([at(8)])).unwrap();
    assert_eq!(longer.sites.len(), original.sites.len() + 2);
    assert_eq!(longer.assembly().matches("entry a1,32").count(), 1);
    assert!(longer.exits().contains(&8));
}
