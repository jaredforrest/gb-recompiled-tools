"""Recognize, lower and emit guarded instruction groups."""
import re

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

def next_label(text, sites, i):
    m = sites[i]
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
    return raw, nextlabel

def runs(text):
    sites=list(SITE.finditer(text))
    chain=[]
    for i,m in enumerate(sites):
        raw, nextlabel = next_label(text, sites, i)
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
