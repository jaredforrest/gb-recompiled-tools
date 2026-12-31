use super::{profile_lower, Aliases, BTreeMap, BTreeSet, Graph, Layout, Pages, Site, Targets};
use crate::text::SourceText;
pub(super) fn partition(graph: &Graph, layout: Option<&Layout>) -> (Pages, usize, Targets) {
    let mut pages: BTreeMap<u32, Vec<_>> = BTreeMap::new();
    let mut count = 0;
    let mut targets = BTreeSet::new();
    for &i in graph.values() {
        if let Some(pc) = i.target() {
            // Targets from fixed ROM into switched ROM can reach any bank.
            // A direct branch within a switched window keeps its bank.
            let bank = if layout.is_some() && pc >= 0x4000 {
                i.site.bank
            } else {
                0
            };
            targets.insert((bank, pc));
            if matches!(i.op, 0xc4 | 0xcc | 0xcd | 0xd4 | 0xdc) {
                targets.insert((0, i.next()));
            }
        }
        if profile_lower(i).is_some() {
            pages
                .entry(layout.map_or_else(|| i.site.key() >> 9, |l| l.owners[&i.site].key()))
                .or_default()
                .push(i);
            count += 1;
        }
    }
    (pages, count, targets)
} // Pair adjacent pages only for short back edges within one ROM
  // window. Keep both entry slots and cap the combined function size.
pub(super) fn pair(graph: &Graph, pages: &mut Pages, aliases: &mut Aliases) {
    for &i in graph.values() {
        let Some(pc) = i.target() else { continue };
        if !matches!(
            i.op,
            0x18 | 0x20 | 0x28 | 0x30 | 0x38 | 0xc2 | 0xc3 | 0xca | 0xd2 | 0xda
        ) || pc >= i.site.pc
            || i.site.pc - pc > 128
            || pc >> 14 != i.site.pc >> 14
        {
            continue;
        }
        let left = Site { pc, ..i.site }.key() >> 9;
        let right = i.site.key() >> 9;
        if left == right || aliases.contains_key(&left) || aliases.contains_key(&right) {
            continue;
        }
        if let (Some(a), Some(b)) = (pages.get(&left), pages.get(&right)) {
            if a.len() + b.len() <= 256 && a.iter().any(|op| op.site.pc == pc) {
                if let Some(rhs) = pages.remove(&right) {
                    pages.entry(left).or_default().extend(rhs);
                    aliases.insert(right, left);
                }
            }
        }
    }
}
pub(super) fn table(rom: &[u8], pages: &Pages, aliases: &Aliases) -> String {
    // Physical bank and a 512-byte CPU page form a dense table index.
    // Depth three caps the number of simultaneously live page frames at four.
    let mut dispatch = String::from("#[no_mangle] pub unsafe extern \"C\" fn extra_rom(ctx:*mut GBContext,\
        bank:u32,addr:u32)->i32{type Page=unsafe fn(*mut GBContext,u16,u8)->i32;static TABLE:&[Option<Page>]=&[");
    for bank in 0..rom.len() / 16384 {
        for slot in 0..32 {
            let key = bank * 128 + slot + if bank == 0 { 0 } else { 32 };
            let key = key as u32;
            let key = aliases.get(&key).copied().unwrap_or(key);
            if pages.contains_key(&key) {
                dispatch.emit(format_args!("Some(page_{key}),"))
            } else {
                dispatch.push_str("None,")
            }
        }
    }
    dispatch.push_str("];if (*ctx).halt_bug!=0||bank==0&&addr>=16384{return 0} let \
        idx=(bank<<5)|((addr>>9)&31);if let Some(Some(f))=TABLE.get(idx as usize){f(ctx,addr as u16,3)}else{0}}");
    dispatch
}
