use super::{accelerator, native, window, xtensa, BTreeMap, BTreeSet, Emitter, Pages, Site};

impl Emitter<'_> {
    // Discover continuations before installing any new hooks. Staying within
    // this set preserves the original WRAM profile and all scalar side exits.
    fn boundaries(&self, pages: &Pages) -> BTreeSet<Site> {
        let mut entries = BTreeSet::new();
        for ops in pages.values() {
            let mut i = 0;
            while i < ops.len() {
                let site = ops[i].site;
                entries.insert(site);
                let cold = self
                    .weights
                    .and_then(|w| w.get(&site))
                    .copied()
                    .unwrap_or(0)
                    < 100;
                i = self.end(ops, i, cold);
            }
        }
        entries
    }

    pub(super) fn native_paths(&self, pages: &Pages, asm: &mut String) -> BTreeMap<Site, String> {
        let entries = self.boundaries(pages);
        let mut hooks = self.hooks.clone();
        let mut occupied: BTreeSet<_> = hooks.keys().copied().collect();
        let mut order = Vec::new();
        for &entry in &entries {
            let hits = self
                .weights
                .and_then(|w| w.get(&entry))
                .copied()
                .unwrap_or(0);
            if hits >= 500 {
                order.push((std::cmp::Reverse(hits), entry));
            }
            if !accelerator(window(self.rom, entry), entry.pc).is_empty() {
                occupied.insert(entry);
            }
        }
        order.sort_unstable();
        let mut count = 0;
        let mut covered = 0;
        for (_, entry) in order {
            let site = |pc| Site { pc, ..entry };
            let Some(path) = xtensa::Region::discover_path(
                self.rom,
                entry,
                |_| true,
                |pc| occupied.contains(&site(pc)),
                false,
            ) else {
                continue;
            };
            if path.blocks_len() > 24
                || cfg!(feature = "register-paths") && path.needs_guard()
                || path.assembly().lines().count() > 620
                || !path.exits().iter().all(|&pc| entries.contains(&site(pc)))
            {
                continue;
            }
            hooks.insert(entry, native::region_hook(&path));
            asm.push_str(&path.assembly());
            occupied.extend(path.sites.iter().copied().map(site));
            covered += path.sites.len();
            count += 1;
            if count == 128 {
                break;
            }
        }
        eprintln!("{count} additional native paths covering {covered} sites");
        hooks
    }
}
