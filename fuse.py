"""Fuse eligible runs in pinned GB Recompiled C. Operates on a fresh output tree."""
from pathlib import Path
import argparse
import csv
import struct

from fusion import SITE, emit, header, runs


def write_profile(args, data, count):
    n=iter(range(count))
    offset=0
    for p,s in data.items():
        if args.profile_eligible:
            helpers=header((args.directory/'runtime/src/gbrt.c').read_text())
            for chain in reversed(list(runs(s))):
                pos=chain[0][1]
                s=s[:pos]+emit(chain,offset+chain[0][0])+s[pos:]
            offset+=len(list(SITE.finditer(s)))
            s=s.replace('#include "cart_internal.h"','#include "cart_internal.h"\n'+helpers,1)
        else:
            s=SITE.sub(lambda m:m[0]+f' gb_fuse_hits[{next(n)}]++; ',s)
        p.write_text(f'extern unsigned gb_fuse_hits[{count}];\n'+s)
    with next(iter(data)).open('a') as out:
        out.write(f"""
#include <stdio.h>
#include <stdlib.h>
unsigned gb_fuse_hits[{count}];
__attribute__((destructor)) static void gb_fuse_report(void) {{
    FILE *out=fopen("counts.bin","wb");
    if (!out || fwrite(gb_fuse_hits,4,{count},out)!={count} || fclose(out)) abort();
}}
""")


def ranked_groups(data, hits):
    choices=[]
    offset=0
    for path,s in data.items():
        for chain in runs(s):
            score=hits[offset+chain[0][0]]*(len(chain)-1)
            if score:
                choices.append((score,path,chain))
        offset+=len(list(SITE.finditer(s)))
    choices.sort(key=lambda item:-item[0])
    return choices


def write_report(args, data, choices, selected, helpers):
    if args.report:
        sites={p:list(SITE.finditer(s)) for p,s in data.items()}
        with args.report.open('w',newline='') as out:
            table=csv.writer(out)
            table.writerow(['rank','file','bank_pc','exit_pc','length','cycles','weight','selected'])
            for rank,(score,p,chain) in enumerate(choices,1):
                table.writerow([rank,p.name,sites[p][chain[0][0]][2],chain[-1][2],
                                len(chain),sum(x[3] for x in chain),score,int(rank<=len(selected))])
    if args.test_header:
        # Run the same blocks outside normal dispatch for differential testing.
        with args.test_header.open('w') as out:
            print(helpers,file=out)
            sites={p:list(SITE.finditer(s)) for p,s in data.items()}
            rows=[]
            for n,(_,p,chain) in enumerate(selected):
                pc=sites[p][chain[0][0]][2].split(':')
                bank=int(pc[0],16) if len(pc)>1 else 0
                block=emit(chain).replace('goto '+chain[-1][6]+';', 'return 1;')
                print(f'static int group{n}(GBContext *ctx) {{ {block} return 0; }}',file=out)
                rows.append(f'{{{bank},0x{pc[-1]},{len(chain)},group{n}}}')
            print('static const Group groups[] = {', ',\n'.join(rows), '};',file=out)

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory',type=Path)
    parser.add_argument('--counts',type=Path)
    parser.add_argument('--report',type=Path)
    budget=parser.add_mutually_exclusive_group()
    budget.add_argument('--limit',type=int,default=64)
    budget.add_argument('--all',action='store_true',help='select every group with a positive score')
    parser.add_argument('--test-header',type=Path)
    profiling=parser.add_mutually_exclusive_group()
    profiling.add_argument('--profile',action='store_true')
    profiling.add_argument('--profile-eligible',action='store_true',
                           help='count group visits passing memory and register guards')
    args=parser.parse_args()
    paths=sorted(args.directory.glob('cart_funcs_*.c'))
    data={p:p.read_text() for p in paths}
    if not paths or any('gb_fuse_' in s for s in data.values()):
        parser.error('expected fresh cart_funcs sources')
    count=sum(len(list(SITE.finditer(s))) for s in data.values())
    if args.profile or args.profile_eligible:
        if args.counts or args.test_header or args.report:
            parser.error("profile and fusion require separate fresh trees")
        write_profile(args, data, count)
        return
    hits=struct.unpack(f'<{count}I',args.counts.read_bytes()) if args.counts else [1]*count
    choices = ranked_groups(data, hits)
    selected=choices if args.all else choices[:max(0,args.limit)]
    helpers=header((args.directory/'runtime/src/gbrt.c').read_text())
    write_report(args, data, choices, selected, helpers)
    for path,s in data.items():
        changes=[(chain[0][1],emit(chain)) for _,p,chain in selected if p==path]
        if changes:
            for pos,block in sorted(changes,reverse=True):
                s=s[:pos]+block+s[pos:]
            path.write_text(s.replace('#include "cart_internal.h"','#include "cart_internal.h"\n'+helpers,1))
    print('candidates',len(choices),'groups',len(selected),'instructions',sum(len(x[2]) for x in selected))

if __name__=='__main__':
    main()
