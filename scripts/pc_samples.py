"""Attribute sampled replay-core PCs to linked functions, grouped by baseline cost."""
import argparse
from bisect import bisect_right
from collections import Counter
import csv
from pathlib import Path
import re
import struct
import sys
import zlib
from frames import board, frames, require


def samples(log, count, metrics=None):
    extra = 7 if re.search(r"^raster_words=7$",log,re.M) else 0
    rows = []
    crc = 0
    for index, line in re.findall(r'^PCS (\d+) ([a-f0-9]*)$', log, re.M):
        require(int(index) == len(rows)+1 and len(line) % 8 == 0, 'invalid PC packet')
        pcs = [int(line[i:i+8], 16) for i in range(0, len(line), 8)]
        require(extra <= len(pcs) < 64+extra, 'saturated sampler')
        crc = zlib.crc32(struct.pack('<I'+'I'*len(pcs), len(pcs), *pcs), crc)
        if extra:
            n, partial, wait, local, worker, misses, accesses = pcs[-7:]
            if metrics is not None:
                metrics.append((n&65535,n>>16,partial,wait,local,worker,misses,accesses))
            del pcs[-7:]
        rows.append(pcs)
    [checksum] = re.findall(r'^pcs_crc=([0-9a-f]{8})$', log, re.M)
    require(len(rows) == count and int(checksum, 16) == crc, 'invalid PC recording')
    return rows


def resolver(nm):
    symbols = sorted((int(a, 16), int(size, 16), name) for a, size, name in
                     re.findall(r'^([0-9a-f]+) ([0-9a-f]+) [TtWw] (.+)$', nm, re.M))
    require(symbols, 'expected nm -nSC')
    addresses = [s[0] for s in symbols]

    def lookup(pc):
        start, size, name = symbols[bisect_right(addresses, pc)-1]
        return name if start <= pc < start+size else 'unknown'
    return lookup


def category(name):
    if name in ('memcmp', 'memcpy', 'memmove', 'memset'):
        return 'bulk memory'
    if '::ppu::' in name or name.startswith(('ppu_', 's3_invalidate')):
        return 'PPU'
    if any(key in name for key in ('read8', 'write8', 'bus_', 'cold_load', 'cold_store', 'stack_', 'mbc_', 'dma_', 'hl_read_auto', 'hl_write_auto')):
        return 'memory'
    if 'audio' in name or 'ink_sample' in name:
        return 'audio'
    if any(key in name for key in ('tick', 'timer_', 's3_window', 'gb_sync', 'gb_add_cycles')):
        return 'timing'
    if name.startswith(('body_', 'native_')):
        return 'compiled'
    if name == 'extra_rom' or name.startswith(('gb_', 'gbrt_')) or '::gbrt::cartridge::' in name or 'interpreter' in name:
        return 'CPU helpers'
    if 'pack' in name or 'ink_rows' in name or name == 'board_present':
        return 'presentation'
    return 'other'


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for arg in ('baseline', 'capture', 'nm'):
        p.add_argument(arg, type=Path)
    p.add_argument('--per-frame', type=Path, help='also write category counts per complete frame')
    args = p.parse_args()
    capture = args.capture.read_text()
    run = list(board(capture))
    prior = list(board(args.baseline.read_text()))[:len(run)]
    require([s[:3] for s in run] == [s[:3] for s in prior], 'guest mismatch')
    pcs = samples(capture, len(run))
    lookup = resolver(args.nm.read_text())
    counts = Counter()
    records = []
    columns = ['compiled', 'CPU helpers', 'memory', 'bulk memory', 'PPU', 'audio',
               'timing', 'presentation', 'other']
    for f in frames(prior):
        locations = Counter()
        group = 'late' if f['work_us'] > 15000 else 'pass'
        for row in pcs[f['first_slice']-1:f['last_slice']]:
            for pc in row:
                name = lookup(pc)
                kind = category(name)
                counts[group, kind, name] += 1
                locations[kind] += 1
        records.append([f['frame'], f['work_us'], locations.total(),
                        *(locations[key] for key in columns)])
    if args.per_frame:
        with args.per_frame.open('w', newline='') as dest:
            writer = csv.writer(dest)
            writer.writerow(['frame', 'baseline_us', 'samples', *columns])
            writer.writerows(records)
    out = csv.writer(sys.stdout)
    out.writerow(('baseline', 'category', 'symbol', 'samples'))
    for key, n in counts.most_common():
        out.writerow((*key, n))


if __name__ == '__main__':
    main()
