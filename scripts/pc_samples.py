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


def samples(log, count):
    rows = []
    crc = 0
    for index, line in re.findall(r'^PCS (\d+) ([a-f0-9]*)$', log, re.M):
        require(int(index) == len(rows)+1 and len(line) % 8 == 0, 'invalid PC packet')
        pcs = [int(line[i:i+8], 16) for i in range(0, len(line), 8)]
        require(len(pcs) < 64, 'saturated sampler')
        crc = zlib.crc32(struct.pack('<I'+'I'*len(pcs), len(pcs), *pcs), crc)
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
    if '::ppu::' in name or name.startswith(('ppu_', 's3_invalidate')):
        return 'PPU'
    if any(key in name for key in ('read8', 'write8', 'bus_', 'cold_load', 'cold_store', 'stack_', 'mbc_', 'dma_')):
        return 'memory'
    if 'audio' in name or 'ink_sample' in name:
        return 'audio'
    if any(key in name for key in ('tick', 'timer_', 'gb_sync', 'gb_add_cycles')):
        return 'timing'
    if name.startswith(('body_', 'native_')):
        return 'compiled'
    if name.startswith(('gb_', 'gbrt_')) or '::gbrt::cartridge::' in name or 'interpreter' in name:
        return 'CPU helpers'
    if 'pack' in name or name == 'board_present':
        return 'presentation'
    return 'other'


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for arg in ('baseline', 'capture', 'nm'):
        p.add_argument(arg, type=Path)
    args = p.parse_args()
    capture = args.capture.read_text()
    run = list(board(capture))
    prior = list(board(args.baseline.read_text()))[:len(run)]
    require([s[:3] for s in run] == [s[:3] for s in prior], 'guest mismatch')
    pcs = samples(capture, len(run))
    lookup = resolver(args.nm.read_text())
    counts = Counter()
    for f in frames(prior):
        group = 'late' if f['work_us'] > 15000 else 'pass'
        for row in pcs[f['first_slice']-1:f['last_slice']]:
            for pc in row:
                name = lookup(pc)
                counts[group, category(name), name] += 1
    out = csv.writer(sys.stdout)
    out.writerow(('baseline', 'category', 'symbol', 'samples'))
    for key, n in counts.most_common():
        out.writerow((*key, n))


if __name__ == '__main__':
    main()
