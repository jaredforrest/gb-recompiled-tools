"""Analyze a board UART capture or rank QEMU work using a matched host probe."""
import argparse
import csv
import re
import struct
import sys
import zlib
from pathlib import Path

DOTS = 4194304


def require(test, message):
    if not test:
        raise ValueError(message)


def board(log):
    clocks = list(map(int, re.findall(r'^core_khz=(\d+)', log, re.M)))
    require(len(clocks) >= 2 and all(39600 <= v <= 40400 for v in clocks), 'missing or invalid clock')
    buf = bytearray()
    for offset, chunk in re.findall(r'^TRACE (\d+) ([0-9a-f]+)$', log, re.M):
        require(int(offset) * 16 == len(buf), 'out of order trace')
        buf.extend(bytes.fromhex(chunk))
    [(crc, count)] = re.findall(r'^trace_crc=([a-f0-9]+) count=(\d+)$', log, re.M)
    require(len(buf) == int(count) * 16 and zlib.crc32(buf) == int(crc, 16), 'incomplete or corrupt trace')
    start = 0
    for window, line in enumerate(re.findall(r'^row=.*$', log, re.M), 1):
        data = dict(re.findall(r'(\w+)=(\d+)', line))
        end = int(data.get('slices', data.get('end')))
        require(window == int(data['row']) and start < end <= int(count), 'bad row')
        cycles = frames = peak = late = 0
        for i in range(start, end):
            code, cost, pack, gap = struct.unpack_from('<4I', buf, i * 16)
            ticks, done = code & 0x7fffffff, code >> 31
            cycles += ticks
            frames += done
            peak = max(peak, cost)
            late += cost * DOTS > ticks * 1000000
            yield window, ticks, done, cost, pack, gap
        require([cycles, frames, peak, late] == [int(data[k]) for k in ('cycles','frames','peak_us','late')],
                f'inconsistent measurements in row {window}')
        start = end
    require(start == int(count), 'missing rows')


def simulated(log, probe):
    def checkpoints(text):
        return [line for line in text.splitlines() if line.startswith('R ')]
    refs = checkpoints(log)
    require('COMPLETE' in log.splitlines() and refs and refs == checkpoints(probe), 'replay mismatch')
    rows = iter(line for line in probe.splitlines() if line.startswith('F '))
    index = cycles = window = 0
    for line in log.splitlines():
        if line.startswith('T '):
            _, number, cost = line.split()
            index += 1
            _, w, ticks, done, halt, dirty = next(rows, '').split()
            require(int(number) == index and int(w) == window + 1, 'slice mismatch')
            cycles += int(ticks)
            yield int(w), int(ticks), int(done), int(cost), int(halt), int(dirty)
        elif line.startswith('R '):
            window += 1
            require(list(map(int, line.split()[1:3])) == [window, cycles], 'cycle mismatch')
            cycles = 0
    require(not cycles and next(rows, None) is None, 'extra slices')


def frames(stream, sim=False):
    records = []
    dots = work = a = b = 0
    first = 1
    for i, (window, ticks, done, count, x, y) in enumerate(stream, 1):
        require(ticks > 0 and done in (0, 1) and count > 0, 'invalid sample')
        dots += ticks
        work += count
        a += x
        b += y
        if not done:
            continue
        row = dict(frame=len(records)+1, window=window, first_slice=first, last_slice=i, dots=dots)
        if sim:
            row.update(sim_work=work, work_per_70224=round(work * 70224 / dots, 3),
                       host_halt_dots=a, host_dirty_rows=b)
        else:
            budget = dots * 1000000 / DOTS
            ratio = work / budget
            band = 'severe' if ratio >= 1.3 else 'late' if ratio > 1 else 'near' if ratio >= .9 else 'ok'
            row.update(budget_us=budget, work_us=work, pack_us=a/40, gap_us=b,
                       margin_us=budget-work, percent=round(100*ratio, 4), band=band)
        records.append(row)
        first = i + 1
        dots = work = a = b = 0
    require(records and not dots, 'no frames or unfinished frame')
    return records


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('log', type=Path)
    parser.add_argument('--probe', type=Path, help='FRAME_TRACE=1 scalar replay, only for QEMU logs')
    args = parser.parse_args()
    text = args.log.read_text()
    if args.probe:
        result = frames(simulated(text, args.probe.read_text()), True)
    else:
        result = frames(board(text))
    writer = csv.DictWriter(sys.stdout, fieldnames=result[0])
    writer.writeheader()
    writer.writerows(result)
