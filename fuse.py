"""Fuse eligible runs in pinned GB Recompiled C. Operates on a fresh output tree."""
from pathlib import Path
import argparse
import csv
import re
import struct

# Profile IDs are stable across machines for identical generated inputs.
SITE = re.compile(r'/\* ([^*\n]+) \*/\n(?:\w+:\n)?    /\* ([a-f0-9:]+) \*/')
END = '    if (gbrt_generated_safepoint(ctx)) return;\n    if (ctx->single_step_mode) return;\n'
REG = r'(?:a|b|c|d|e|h|l|bc|de|hl)'
VAL = rf'(?:ctx->{REG}|0x[\da-f]+|GB_\w+(?: \+ 0x[\da-f]+)?)'
ALU = 'add8 adc8 sub8 sbc8 and8 or8 xor8 cp8 inc8 dec8 add16'.split()
OP = '(?:'+'|'.join(ALU)+')'
HEADER = """
typedef struct {
    uint8_t a, f_z, f_n, f_h, f_c;
    union { struct { uint8_t c,b; }; uint16_t bc; };
    union { struct { uint8_t e,d; }; uint16_t de; };
    union { struct { uint8_t l,h; }; uint16_t hl; };
} FuseRegs;
extern int gb_fuse_reserve(GBContext *, unsigned);
"""
FIELDS = 'a bc de hl f_z f_n f_h f_c'.split()

def header(source):
    # Reuse exactly the pinned runtime's arithmetic including half-carry rules.
    result = HEADER
    for op in ALU:
        fn = re.search(r'^(?:void|uint8_t) gb_'+op+r'\([^{}]+\) \{[^{}]*\}',source,re.M)
        if not fn:
            raise ValueError('unsupported ALU definition '+op)
        result += 'static inline '+fn[0].replace('GBContext','FuseRegs').replace('gb_', 'fr_')+'\n'
    return result

def address(text):
    if text in ('ctx->bc','ctx->de','ctx->hl'):
        a = text.replace('ctx->','r.')
        return f'if ((unsigned){a}-0xc000u>=8192u) break;', f'ctx->wram[{a}-0xc000]'
    m = re.fullmatch(r'GB_(WRAM0|WRAMX|HRAM)_BASE \+ (0x[\da-f]+)',text)
    if m and int(m[2],16)<(127 if m[1]=='HRAM' else 4096):
        offset = int(m[2],16)+(4096 if m[1]=='WRAMX' else 0)
        return '', ('ctx->hram' if m[1]=='HRAM' else 'ctx->wram')+f'[{offset}]'
    return None

def lower(raw):
    if not raw.endswith(END):
        return
    body = raw[:-len(END)].strip()
    pc = re.findall(r'ctx->pc = (0x[\da-f]+);',body)
    if len(pc)!=1:
        return
    body = re.sub(r'ctx->pc = 0x[\da-f]+;', '',body)
    ticks = list(map(int,re.findall(r'gb_tick\(ctx, (\d+)\);',body)))
    body = re.sub(r'gb_tick\(ctx, \d+\);','',body).strip()
    inc = re.fullmatch(r'gbrt_timed_(inc|dec)16\(ctx, &ctx->(bc|de|hl)\);',body)
    if inc and not ticks:
        reg='r.'+inc[2]
        return pc[0],8,f'if (({reg}>>8)==0xfe) break; {reg}'+('++;' if inc[1]=='inc' else '--;'),False
    store = re.fullmatch(rf'gb_write8\(ctx, ({VAL}), ({VAL})\);',body)
    read = re.search(rf'gb_read8\(ctx, ({VAL})\)',body)
    guard = ''
    if store or read:
        addr = address((store or read)[1])
        if not addr or ticks not in ([7,1],[11,1],[15,1]):
            return
        guard,mem = addr
        if store:
            return pc[0],sum(ticks),guard+' '+mem+' = '+store[2].replace('ctx->','r.')+';',True
        body=body.replace(read[0],'LOAD')
    elif ticks not in ([4],[8],[12]):
        return
    value=rf'(?:{VAL}|LOAD)'
    if not re.fullmatch(rf'(?:ctx->{REG} = (?:{value}|gb_(?:inc8|dec8)\(ctx, {value}\))|gb_{OP}\(ctx, {value}\));',body):
        return
    body = body.replace('ctx->','r.').replace('gb_', 'fr_').replace('(ctx,','(&r,')
    if read:
        body=body.replace('LOAD',mem)
    return pc[0],sum(ticks),guard+' '+body,False

def runs(text):
    sites=list(SITE.finditer(text))
    chain=[]
    for i,m in enumerate(sites):
        end=sites[i+1].start() if i+1<len(sites) else len(text)
        raw=text[m.end():end].rstrip(" ")
        label=re.search(r'^(\w+):\n\Z',raw,re.M)
        nextlabel=label[1] if label else None
        if label:
            raw=raw[:label.start()]
        elif i+1<len(sites):
            label=re.search(r'\n(\w+):\n',sites[i+1][0])
            if label:
                nextlabel=label[1]
        info=lower(raw) if nextlabel and i+1<len(sites) else None
        if info and (int(info[0],16)!=int(sites[i+1][2].split(':')[-1],16)
                     or m[2].split(':')[:-1]!=sites[i+1][2].split(':')[:-1]):
            info=None
        if info:
            chain.append((i,m.end(),*info,nextlabel))
        if not info or info[3] or len(chain)==10:
            if len(chain)>=2:
                yield chain
            chain=[]

def emit(chain, probe=None):
    cost=sum(x[3] for x in chain)
    last=chain[-1]
    body='\n        '.join(x[4] for x in chain)
    # Speculate only on locals. Even the final store must wait for reservation.
    store=''
    if last[5]:
        pos=body.rindex('ctx->')
        store=body[pos:]
        body=body[:pos]
    # Omit untouched pairs so the reservation call cannot cause spills for them.
    regs=set(re.findall(r'r\.(\w+)',body+store))
    if 'fr_' in body:
        regs.update(['f_z','f_n','f_h','f_c'])
    if re.search(r'fr_(add8|adc8|sub8|sbc8|or8|xor8|and8|cp8)',body):
        regs.add('a')
    if 'fr_add16' in body:
        regs.add('hl')
    active=[x for x in FIELDS if x in regs or (len(x)==2 and regs.intersection(x))]
    body=body.replace('break; ', 'break;\n        ')
    load=', '.join('.'+x+'=ctx->'+x for x in active)
    # Preserve byte aliases while writing back only changed register pairs.
    writes=set(re.findall(r'r\.(\w+)\s*(?:=(?!=)|\+\+|--)',body))
    if 'fr_' in body:
        writes.update(('f_z','f_n','f_h','f_c'))
    if re.search(r'fr_(add8|adc8|sub8|sbc8|or8|xor8|and8)',body):
        writes.add('a')
    if 'fr_add16' in body:
        writes.add('hl')
    dirty=[x for x in active if x in writes or (len(x)==2 and writes.intersection(x))]
    save=' '.join('ctx->'+x+'=r.'+x+';' for x in dirty)
    if probe is not None:
        # No reservation or store. Execute the original instructions afterwards.
        return f"""
    do {{
        if (ctx->wram_bank!=1 || ctx->single_step_mode) break;
        FuseRegs r={{ {load} }};
        {body}
        gb_fuse_hits[{probe}]++;
    }} while (0);
    """
    # Where no dynamic check can fail, reserve first to keep computed
    # temporaries out of the call's live set. The adapter only books time.
    reserve=f'if (!gb_fuse_reserve(ctx,{cost})) break;'
    early='break;' not in body
    return f"""
    do {{
        if (ctx->wram_bank!=1 || ctx->single_step_mode) break;
        {reserve if early else ''}
        FuseRegs r={{ {load} }};
        {body}
        {'' if early else reserve}
        {store}
        {save}
        ctx->pc={last[2]};
        goto {last[6]};
    }} while (0);
    """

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
        with paths[0].open('a') as out:
            out.write(f"""
#include <stdio.h>
#include <stdlib.h>
unsigned gb_fuse_hits[{count}];
__attribute__((destructor)) static void gb_fuse_report(void) {{
    FILE *out=fopen("counts.bin","wb");
    if (!out || fwrite(gb_fuse_hits,4,{count},out)!={count} || fclose(out)) abort();
}}
""")
        return
    hits=struct.unpack(f'<{count}I',args.counts.read_bytes()) if args.counts else [1]*count
    choices=[]
    offset=0
    for path,s in data.items():
        for chain in runs(s):
            score=hits[offset+chain[0][0]]*(len(chain)-1)
            if score:
                choices.append((score,path,chain))
        offset+=len(list(SITE.finditer(s)))
    choices.sort(key=lambda item:-item[0])
    selected=choices if args.all else choices[:max(0,args.limit)]
    helpers=header((args.directory/'runtime/src/gbrt.c').read_text())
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
    for path,s in data.items():
        changes=[(chain[0][1],emit(chain)) for _,p,chain in selected if p==path]
        if changes:
            for pos,block in sorted(changes,reverse=True):
                s=s[:pos]+block+s[pos:]
            path.write_text(s.replace('#include "cart_internal.h"','#include "cart_internal.h"\n'+helpers,1))
    print('candidates',len(choices),'groups',len(selected),'instructions',sum(len(x[2]) for x in selected))

if __name__=='__main__':
    main()
