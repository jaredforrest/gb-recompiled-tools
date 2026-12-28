"""Recognize bounded SM83 loop idioms in pinned, fused C output."""
import re
import sys
from collections import Counter
from pathlib import Path
from fusion import SITE

# The runtime owns memory, timing, mapper and interrupt eligibility checks.
# Execute whole taken trips only. Retain all original entry and exit paths.
SHAPES = [
    (('LD A,(HL+)', 'LD (DE),A', 'INC DE', 'DEC C', 'JR NZ,-6'), (0,1,2,3,4), 'copy8'),
    (('LD A,(HL+)', 'LD (DE),A', 'INC DE', 'DEC BC', 'LD A,C', 'OR B', 'JR NZ,-8'),
     (0,1,2,3,4,5,6), 'copy16'),
    (('CP L', 'RET Z', 'LD (HL),B', 'ADD HL,DE', 'JR -6'), (0,1,2,3,4), 'stride'),
    (('LDH A,($FF00+$44)', 'CP L', 'JR NZ,-5'), (0,2,3), 'poll'),
]


def matches(sites, i, pc, ops, offsets, at):
    return all(sites[i+j][1] == op and at(i+j) == pc+offsets[j]
               for j, op in enumerate(ops))


def shape_hooks(source, sites, i, pc, at):
    site = sites[i]
    for ops,offsets,name in SHAPES:
        if site[1]!=ops[0] or i+len(ops)>len(sites):
            continue
        if pc//0x4000 != (pc+offsets[-1]+1)//0x4000:
            continue
        if not matches(sites, i, pc, ops, offsets, at):
            continue
        end=sites[i+len(ops)-1].end()
        span=source[site.end():end]
        if 'static void ' in span or 'extern ' in span:
            continue
        prefix = r'\s*' if name=='stride' else r'\s*if \(!ctx->f_z\) \{\s*'
        if not re.match(prefix+r'gbrt_timed_jump\(ctx, 0x0*'+format(pc,'x')+r', 12\);',source[end:end+150]):
            continue
        if name=='poll' and 's3_poll_ly(' in source[max(0,site.start()-100):site.start()]:
            continue
        hook='gb_loop_'+name
        yield name, (site.end(),f' {{ extern void {hook}(GBContext*); {hook}(ctx); }}\n    ')


def branch_site(source, sites, i, at, length, target, block):
    site = sites[i]
    last=i+1
    while last<len(sites) and at(last)!=int(length[1],16) and last<=i+10:
        last+=1
    if last>=len(sites) or last>i+10:
        return None
    # Require a direct jump to the branch label, without any hook.
    before=source[site.end():sites[last].start()]
    if not before.rstrip().endswith(target[1]+':') or 'extern ' in before:
        return None
    if re.search(r'ctx->(?:wram|hram)\[[^\]]+\]\s*=',block):
        return None
    return last


# A store-free fused group followed by a conditional backedge may
# reach a fixed point. Compare every active register including flags.
def fixed_point(source, sites, i, pc, at):
    site = sites[i]
    if i+1==len(sites):
        return None
    block=source[site.end():sites[i+1].start()]
    if 'FuseRegs r=' not in block or 'goto ' not in block:
        return None
    target=re.search(r'goto (\w+);',block)
    reserve=re.search(r'if \(!gb_fuse_reserve\(ctx,(\d+)\)\) break;',block)
    if not target or not reserve or reserve.start()<block.index("FuseRegs r="):
        return None
    length=re.search(r'ctx->pc=(0x[0-9a-f]+);',block)
    if not length:
        return None
    last = branch_site(source, sites, i, at, length, target, block)
    if last is None:
        return None
    tail=source[sites[last].end():sites[last].end()+140]
    cond=re.match(r'\s*if \((!?)ctx->(f_[zc])\) \{\s*gbrt_timed_jump\(ctx, (0x[0-9a-f]+), (12|16)\);',tail)
    if not cond or int(cond[3],16)!=pc:
        return None
    if pc//0x4000 != (at(last)+(1 if cond[4]=='12' else 2))//0x4000:
        return None
    fields=re.findall(r'\.(\w+)=ctx->\w+',block)
    if not fields or cond[2] not in fields:
        return None
    same=' && '.join('r.'+x+'==ctx->'+x for x in fields)
    cost=int(cond[4])+int(reserve[1])
    text=f'\n        if ({cond[1]}r.{cond[2]} && {same}) {{ extern void gb_loop_repeat(GBContext*,unsigned); gb_loop_repeat(ctx,{cost}); }}'
    return site.end()+reserve.end(), text


def transform(source, counts):
    sites=list(SITE.finditer(source))
    edits=[]
    for i,site in enumerate(sites):
        pc=int(site[2].split(':')[-1],16)
        if pc>=0x8000:
            continue
        bank=site[2].split(':')[:-1]
        def at(j):
            m=sites[j]
            return int(m[2].split(':')[-1],16) if m[2].split(':')[:-1]==bank else -1

        for name, edit in shape_hooks(source, sites, i, pc, at):
            edits.append(edit)
            counts[name] += 1
        repeat = fixed_point(source, sites, i, pc, at)
        if repeat:
            edits.append(repeat)
            counts['fixed'] += 1
    for pos,patch in sorted(edits,reverse=True):
        source=source[:pos]+patch+source[pos:]
    return source


if __name__=='__main__':
    totals=Counter()
    for path in sorted(Path(sys.argv[1]).glob('cart_funcs_*.c')):
        src=path.read_text()
        if 'gb_loop_' in src:
            raise ValueError('expected fresh fused sources')
        result=transform(src,totals)
        if result!=src:
            path.write_text(result)
    print('Bounded loops',dict(totals))
