"""Compare a clock- and CRC-checked prefix against a longer board run."""
import argparse
import csv
import re
import sys
from pathlib import Path

from frames import board, frames, require


def windows(text, stop=None):
    stream = list(board(text))
    require(stop is None or stop <= len(stream), 'candidate too short')
    data = stream[:stop]
    result = {}
    for line in re.findall(r'^row=.*$', text, re.M):
        counters = dict(re.findall(r'(\w+)=(\d+)', line))
        if int(counters['slices']) > len(data):
            break
        misses = int(counters['imiss'])
        accesses = int(counters['ibus'])
        require(0 <= misses <= accesses and accesses > 0, 'invalid cache counters')
        result[int(counters['row'])] = dict(misses=misses, accesses=accesses,
                                            frames=0, over15=0, work_us=0)
    require(data[-1][0] in result, 'prefix ends mid-window')
    for frame in frames(data):
        group = result[frame['window']]
        group['frames'] += 1
        group['over15'] += int(frame['work_us'] > 15000)
        group['work_us'] += frame['work_us']
    return [s[:3] for s in data], result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('control', type=Path)
    parser.add_argument('candidate', type=Path)
    args = parser.parse_args()
    before, left = windows(args.control.read_text())
    after, right = windows(args.candidate.read_text(), len(before))
    require(before == after, 'guest boundaries differ')
    writer = csv.writer(sys.stdout)
    writer.writerow(['window'] + [side + '_' + key for side in ('before', 'after')
                                  for key in left[1]])
    for key in left:
        writer.writerow([key, *left[key].values(), *right[key].values()])
    for table in (left, right):
        total = {k: sum(item[k] for item in table.values()) for k in table[1]}
        print(total, 'miss rate %.4f%%' % (100 * total['misses'] / total['accesses']),
              file=sys.stderr)


if __name__ == '__main__':
    main()
