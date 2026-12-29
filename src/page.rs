pub fn render(page: u32, table: &[usize], direct: bool) -> String {
    let values = table
        .as_chunks::<16>()
        .0
        .iter()
        .map(|row| {
            format!(
                "        {}",
                row.iter()
                    .map(usize::to_string)
                    .collect::<Vec<_>>()
                    .join(",")
            )
        })
        .collect::<Vec<_>>()
        .join(",\n");
    let lookup = if direct {
        r"if (bank == 0) {
        compact_targets[id-1](ctx);
        return;
    }
    unsigned count = 1;"
    } else {
        r"const CompactEntry *entry = &compact_entries[id-1];
    unsigned count = 0;
    for (;;) {
        unsigned tag = entry->tag;
        if ((tag & 0x7fff) == bank) {
            compact_targets[entry->target-1](ctx);
            return;
        }
        count++;
        if (tag & 0x8000) break;
        entry++;
    }"
    };
    format!(
        r"void cart_dispatch_{page:02x}(GBContext* ctx, uint16_t addr, uint16_t bank) {{
    static const uint16_t index[256] = {{
{values}
    }};
    unsigned id = index[addr & 255];
    if (!id || (addr >> 8) != {page}) {{
        gbrt_execute_dispatch_fallback(ctx, bank, addr, GB_DISPATCH_FALLBACK_ADDRESS_NOT_COMPILED, 0);
        return;
    }}
    {lookup}
    gbrt_execute_dispatch_fallback(ctx, bank, addr, GB_DISPATCH_FALLBACK_BANK_NOT_COMPILED, count);
}}"
    )
}
