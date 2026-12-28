"""Compact generated cart dispatch, preserving all PC and bank miss reasons."""
import argparse
from pathlib import Path
import re

WRAPPER = re.compile(r'^void (\w+)\(GBContext\* ctx\) \{\n    (body_\w+)\(ctx\);\n\}', re.M)
PAGE = re.compile(
    r'void cart_dispatch_([0-9a-f]{2})\(GBContext\* ctx, uint16_t addr, uint16_t bank\) \{\n'
    r'    switch \(addr\) \{\n(.*?)'
    r'        default: gbrt_execute_dispatch_fallback\(ctx, bank, addr, GB_DISPATCH_FALLBACK_ADDRESS_NOT_COMPILED, 0\); break;\n'
    r'    \}\n\}', re.S)
CASE = re.compile(
    r'        case 0x([0-9a-f]{4}):\n            switch \(bank\) \{\n'
    r'((?:                case \d+: \w+\(ctx\); break;\n)+)'
    r'                default: gbrt_execute_dispatch_fallback\(ctx, bank, addr, GB_DISPATCH_FALLBACK_BANK_NOT_COMPILED, (\d+)\); break;\n'
    r'            \}\n            break;\n')


def decode(page, body):
    entries = {}
    pos = 0
    while pos < len(body):
        match = CASE.match(body, pos)
        if not match:
            raise ValueError(f'unsupported dispatch in page {page:02x} at {pos}')
        addr = int(match[1], 16)
        pairs = [(int(b), fn) for b, fn in re.findall(r'case (\d+): (\w+)\(', match[2])]
        if (addr >> 8 != page or addr in entries or len(pairs) != int(match[3])
                or len(dict(pairs)) != len(pairs) or max(dict(pairs)) >= 32768):
            raise ValueError('inconsistent bank metadata')
        entries[addr] = pairs
        pos = match.end()
    return entries


def render_page(page, table, direct):
    values = ',\n'.join('        '+','.join(map(str,table[i:i+16])) for i in range(0,256,16))
    lookup = """if (bank == 0) {
        compact_targets[id-1](ctx);
        return;
    }
    unsigned count = 1;""" if direct else """const CompactEntry *entry = &compact_entries[id-1];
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
    }"""
    return f"""void cart_dispatch_{page:02x}(GBContext* ctx, uint16_t addr, uint16_t bank) {{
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
}}"""


def compact(source, names):
    # Deduplicate identical lists of bank/handler pairs within a translation unit.
    ids, offsets, records = {}, {}, []

    def replace(m):
        page = int(m[1], 16)
        if page >= 128:
            return m[0]  # RAM overlays use independent dispatch rules.
        entries = decode(page, m[2])
        direct = all(len(v) == 1 and v[0][0] == 0 for v in entries.values())
        table = [0]*256
        for pc, pairs in entries.items():
            key = []
            for bank, fn in pairs:
                name = names.get(fn, fn)
                key.append((bank, ids.setdefault(name, len(ids)+1)))
            if direct:
                table[pc & 255] = key[0][1]
            else:
                key = tuple(key)
                if key not in offsets:
                    offsets[key] = len(records)+1
                    records.extend(key)
                    bank, target = records[-1]
                    records[-1] = (bank | 0x8000, target)
                table[pc & 255] = offsets[key]
        if max(table) > 65535 or len(ids) > 65535:
            raise ValueError('dispatch chunk exceeds 16-bit indices')
        return render_page(page, table, direct)

    result, n = PAGE.subn(replace, source)
    if n != source.count('void cart_dispatch_') or not n:
        raise ValueError('unexpected dispatch format')
    if not ids:
        return result, 0, 0
    tables = 'static void (*const compact_targets[])(GBContext*) = {\n    '+',\n    '.join(ids)+'\n};\n'
    if records:
        tables += 'typedef struct { uint16_t tag, target; } CompactEntry;\n'
        tables += 'static const CompactEntry compact_entries[] = {\n'
        tables += ''.join(f'    {{{b},{t}}},\n' for b,t in records)+'};\n'
    marker = '#include "cart_internal.h"\n'
    if result.count(marker) != 1:
        raise ValueError('missing cart header')
    return result.replace(marker, marker+tables), len(ids), len(records)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path)
    parser.add_argument('--keep-wrappers', action='store_true')
    args = parser.parse_args()
    names, updates = {}, {}
    if not args.keep_wrappers:
        for path in sorted(args.directory.glob('cart_funcs_*.c')):
            canonical = {}

            def alias(m):
                fn, body = m.groups()
                names[fn] = canonical.setdefault(body, fn)
                return f'void {fn}(GBContext*) __attribute__((alias("{body}")));'

            updates[path] = WRAPPER.sub(alias, path.read_text())
    chunks = sorted(args.directory.glob('cart_dispatch_chunk_*.c'))
    if not chunks:
        parser.error('expected fresh generated cart dispatch chunks')
    targets = records = 0
    for path in chunks:
        updates[path], t, r = compact(path.read_text(), names)
        targets += t
        records += r
    for path, result in updates.items():
        path.write_text(result)
    print(f'{len(names)} aliases, {targets} handler pointers, {records} bank records')


if __name__ == '__main__':
    main()
