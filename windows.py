"""Inline guarded CPU timing operations after stops.py.

The timing field must be supplied by the target scheduler. See README.
"""
import argparse
from pathlib import Path
import re
header="""
/* The scheduler sets safe_ticks only inside a guarded dispatch session.
 * Keep the last tick, EI and every exceptional bus path in the runtime. */
static inline __attribute__((always_inline)) int take_ticks(GBContext *c,unsigned n) {
    if(c->safe_ticks<=n || c->ime_pending) return 0;
    c->safe_ticks-=n;
    return 1;
}
static inline __attribute__((always_inline)) void step_ticks(GBContext *c,unsigned n) {
    if(!take_ticks(c,n)) gb_tick(c,n);
}
static inline __attribute__((always_inline)) void step_jump(GBContext *c,unsigned pc,unsigned n) {
    if(take_ticks(c,n)) c->pc=pc;
    else gbrt_timed_jump(c,pc,n);
}
"""
mem=re.compile(r'gb_tick\(ctx, (7|11|15)\);\n    (ctx->[abcdehl] = gb_read8\(ctx, ([^,;]+)\);|gb_write8\(ctx, ([^,;]+), (ctx->[abcdehl]|0x[0-9a-f]+)\);)\n    gb_tick\(ctx, 1\);')
def bus(m):
    addr=m[3] or m[4]
    region=re.fullmatch(r'GB_(WRAM0|WRAMX|HRAM)_BASE \+ (0x[0-9a-f]+)',addr)
    if region:
        bank=region[1]
        off=int(region[2],16)
        if off>=(127 if bank=='HRAM' else 4096):return m[0]
        loc='ctx->hram[%d]'%off if bank=='HRAM' else 'ctx->wram[%d]'%(off+4096*(bank=='WRAMX'))
        guard='ctx->wram_bank==1 && ' if bank=='WRAMX' else ''
    elif addr in ['ctx->hl','ctx->bc','ctx->de']:
        guard=f'(unsigned){addr}-0xc000u<8192u && ctx->wram_bank==1 && '
        loc=f'ctx->wram[{addr}-0xc000]'
    else:return m[0]
    op=(m[2][:6]+' = '+loc if m[3] else loc+' = '+m[5])+';'
    return f"""if ({guard}take_ticks(ctx,{int(m[1])+1})) {{
        {op}
    }} else {{
        {m[0]}
    }}"""

totals=[0,0,0]
def body(m):
    text=m[0]
    labels=dict(re.findall(r'case (0x[\da-f]+): goto (loc_\w+);',text))
    def branch(b):
        pc,bank,fn=b.groups()
        label=labels.get(pc)
        test=f'gb_resolve_rom_bank(ctx, {pc}) == {bank}'
        if fixed and int(pc,16)<0x4000 and bank=='0':
            test='ctx->safe_ticks || '+test
            totals[0]+=1
        if label and aliases.get(fn)==m[1] and 'step_jump(ctx, '+pc+',' in text[max(0,b.start()-135):b.start()]:
            totals[1]+=1
            return f'if (ctx->pc=={pc} && ctx->safe_ticks && ({test})) goto {label};\n    '+b[0]
        return f'if ({test}) {fn}(ctx);'
    text=re.sub(r'if \(gb_resolve_rom_bank\(ctx, (0x[\da-f]+)\) == (\d+)\) (func_\w+)\(ctx\);',branch,text)
    def cont(c):
        pc,label=c[2],c[3]
        if not fixed or labels.get(pc)!=label or int(pc,16)>=0x4000:return c[0]
        totals[2]+=1
        return c[1]+f'''    if (ctx->pc=={pc} && ctx->safe_ticks && !ctx->halted && !gb_stop_or_step(ctx)) goto {label};
    return;
{label}:'''
    return re.sub(r'(gbrt_timed_call\(ctx, 0x[0-9a-f]+, (0x[0-9a-f]+)\);\n    if \(gb_stop_or_step\(ctx\)\) return;\n    if [^\n]+ func_\w+\(ctx\);\n)    return;\n    if \(ctx->single_step_mode\) return;\n(loc_\w+):',cont,text)

parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument('root',type=Path)
parser.add_argument('--fixed-bank-zero',action='store_true',
                    help='only with invariant ROM bank zero during the safe window')
args=parser.parse_args()
fixed=args.fixed_bank_zero
if 'uint32_t safe_ticks;' not in (args.root/'runtime/include/gbrt.h').read_text():
    parser.error('missing safe_ticks scheduler integration')
for p in sorted(args.root.glob('cart_funcs_*.c')):
    s=p.read_text()
    if 'take_ticks(' in s or '#include "cart_internal.h"' not in s:
        raise ValueError(f'expected fresh generated C in {p}')
    s=s.replace('if (!gb_fuse_reserve(ctx,','if (!take_ticks(ctx,')
    s=s.replace('gbrt_timed_jump(ctx,','step_jump(ctx,')
    s=mem.sub(bus,s)
    s=re.sub(r'gb_tick\(ctx, (4|8|12|16)\);',r'step_ticks(ctx, \1);',s)
    s=s.replace('#include "cart_internal.h"', '#include "cart_internal.h"\n'+header,1)
    aliases=dict(re.findall(r'void (func_\w+)\(GBContext\*\) __attribute__\(\(alias\("(body_\w+)"\)\)\);',s))
    s=s.replace('if (gbrt_generated_safepoint(ctx)) return;\n        if (ctx->single_step_mode) return;', 'if (gb_stop_or_step(ctx)) return;')
    s=re.sub(r'^static void (body_\w+)\(GBContext\* ctx\) \{.*?^\}',body,s,flags=re.S|re.M)
    p.write_text(s)
print('ROM bank shortcuts, local branches, call continuations', totals)
