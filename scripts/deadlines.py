"""Pair two measured UART traces. Never substitute QEMU work for microseconds."""
import argparse
import csv
import math
import operator
import statistics
import sys
from pathlib import Path

from frames import board, frames, require


def add_profile(pairs, probe, slices):
    samples = [l.split() for l in probe.splitlines() if l.startswith('F ')]
    boundaries = [(int(w), int(d), int(done)) for _, w, d, done, _, _ in samples]
    require(boundaries == [s[:3] for s in slices], 'host boundaries differ')
    sites = [l.split() for l in probe.splitlines() if l.startswith('P ')]
    for row, (_, fetches, distinct) in zip(pairs, sites, strict=True):
        group = samples[row['first']-1:row['last']]
        row.update(rom_fetches=int(fetches), distinct_sites=int(distinct),
                   halt_dots=sum(int(s[4]) for s in group), dirty_rows=int(group[-1][5]))


def compare(control, candidate, limit=15000, probe=None, *, strict=False):
    meets = operator.lt if strict else operator.le
    require(limit > 0, 'budget must be positive')
    left, right = list(board(control)), list(board(candidate))
    require([s[:3] for s in left] == [s[:3] for s in right], 'guest boundaries differ')
    pairs = []
    for a, b in zip(frames(left), frames(right), strict=True):
        before, after = a['work_us'], b['work_us']
        status = ('held' if meets(after, limit) else 'lost') if meets(before, limit) else (
            'recovered' if meets(after, limit) else 'over')
        pairs.append(dict(frame=b['frame'], window=b['window'], first=b['first_slice'],
                          last=b['last_slice'], dots=b['dots'], budget_us=b['budget_us'],
                          before_us=before, after_us=after, saved_us=before-after,
                          pack_before_us=a['pack_us'], pack_after_us=b['pack_us'],
                          margin_us=limit-after, status=status))
    if probe is not None:
        add_profile(pairs, probe, right)
    return pairs


def violations(pairs, limit, *, strict=False):
    misses = operator.ge if strict else operator.gt
    return sorted((r for r in pairs if misses(r['after_us'], limit)),
                  key=lambda r: -r['after_us'])


def report(pairs, key, limit, *, strict=False):
    meets = operator.lt if strict else operator.le
    label = "below" if strict else "at or below"
    work = sorted(r[key+'_us'] for r in pairs)
    n = len(work)
    under = sum(meets(w, limit) for w in work)
    late = sum(r[key+'_us'] > r['budget_us'] for r in pairs)
    pack = statistics.mean(r['pack_'+key+'_us'] for r in pairs)
    normal = [r for r in pairs if r['first'] == r['last']]
    print(f'{key} {under}/{n} {label} {limit} us ({under/n:.3%}), {late} guest misses, '
          f'mean {statistics.mean(work):.2f}, p99 {work[math.ceil(n*.99)-1]}, '
          f'peak {work[-1]}, mean pack {pack:.2f} us, '
          f'single-slice {sum(meets(r[key+"_us"], limit) for r in normal)}/{len(normal)}',
          file=sys.stderr)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('control', type=Path)
    parser.add_argument('candidate', type=Path)
    parser.add_argument('--limit', type=int, default=15000)
    parser.add_argument('--probe', type=Path, help='matching FRAME_TRACE=1 scalar output')
    parser.add_argument('--strict', action='store_true', help='reproduce earlier exclusive threshold')
    parser.add_argument('--require-all', action='store_true',
                        help='return 1 if any candidate frame misses the selected limit')
    args = parser.parse_args()
    results = compare(args.control.read_text(), args.candidate.read_text(), args.limit,
                      args.probe.read_text() if args.probe else None, strict=args.strict)
    for key in ['before', 'after']:
        report(results, key, args.limit, strict=args.strict)
    for status in ['held','lost','recovered','over']:
        print(status, sum(r['status'] == status for r in results), file=sys.stderr)
    writer = csv.DictWriter(sys.stdout, fieldnames=results[0])
    writer.writeheader()
    writer.writerows(results)
    failed = violations(results, args.limit, strict=args.strict)
    if failed:
        worst = failed[0]
        print(f"{len(failed)} misses, worst frame {worst['frame']} took "
              f"{worst['after_us']} us across {worst['last']-worst['first']+1} slices",
              file=sys.stderr)
        if args.require_all:
            sys.exit(1)
