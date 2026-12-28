"""Synthetic checks for optional generated code passes."""
import subprocess
import sys
import tempfile
from collections import Counter
from pathlib import Path

from fusion import END
from loops import transform, SHAPES
from stops import run


def shape(ops, offsets, pc):
    body = ''.join(f'/* {op} */\n    /* 01:{pc+d:04x} */ ' for op,d in zip(ops, offsets))
    if 'NZ' in ops[-1]:
        body += 'if (!ctx->f_z) {\n'
    return body + f'gbrt_timed_jump(ctx, 0x{pc:x}, 12);'


for ops, offsets, name in SHAPES:
    code = shape(ops, offsets, 0x4560)
    assert 'gb_loop_'+name+'(ctx)' in transform(code, Counter())
    for bad in (code.replace('0x4560','0x4561'), code.replace('01:4560','02:4560'),
                code.replace('*/ ', '*/ extern void hook(void); ', 1),
                code.replace('01:4560','01:4562'), shape(ops, offsets, 0x7ffd)):
        assert transform(bad, Counter()) == bad

# A store, foreign bank or incompatible branch must disable fixed-point fusion.
repeat = """/* INC C */
    /* 01:4560 */ FuseRegs r={.f_z=ctx->f_z};
    if (!gb_fuse_reserve(ctx,4)) break;
    ctx->pc=0x4561; goto again;
again:
/* JR NZ,-3 */
    /* 01:4561 */ if (!ctx->f_z) { gbrt_timed_jump(ctx, 0x4560, 12);"""
counts = Counter()
assert 'gb_loop_repeat(ctx,16)' in transform(repeat, counts)
assert counts == {'fixed': 1}
for bad in (repeat.replace('goto', 'ctx->wram[0]=1; goto'),
            repeat.replace('01:4561', '02:4561'),
            repeat.replace('0x4560', '0x4562')):
    assert transform(bad, Counter()) == bad


with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    inc = root / 'runtime/include'
    inc.mkdir(parents=True)
    (inc/'gbrt.h').write_text("""#include <stdint.h>
#include <stdbool.h>
typedef struct {
    uint8_t stopped;
    uint8_t stop_mode_active;
    uint8_t halt_bug;
    uint8_t single_step_mode;
} GBContext;
static inline bool gbrt_generated_safepoint(GBContext *c){return c->stopped;}
static inline void gbrt_note_generated_direct_transition(GBContext *c){}
""")
    unit = root/'cart_funcs_0.c'
    unit.write_text('#include "gbrt.h"\nint passed;\nvoid f(GBContext *ctx){\n'+END+"""
    passed=1;
}
int main(void) {
    GBContext c={0};
    for(int i=0;i<65536;i++){
        c.stopped=i; c.single_step_mode=i>>8;
        passed=0; f(&c);
        if(passed!=(i==0)) return 1;
    }
    return 0;
}
""")
    run(root)
    assert 'gb_stop_or_step(ctx)' in unit.read_text()
    for opts in ([], ['-DGBRT_ENABLE_PERFORMANCE_COUNTERS']):
        subprocess.run([sys.argv[1],'-O2','-I',inc,unit,'-o',root/'test',*opts],check=True)
        subprocess.run([root/'test'],check=True)

# Compile a mock scheduler and check fast hits against the same original
# statements at both sides of the exact budget, with EI and bank guards.
with tempfile.TemporaryDirectory() as tmp:
    root=Path(tmp)
    inc=root/'runtime/include'
    inc.mkdir(parents=True)
    (inc/'gbrt.h').write_text('''#include <stdint.h>
#include <assert.h>
#define GB_HRAM_BASE 0xff80
#define GB_WRAMX_BASE 0xd000
typedef struct {
    uint32_t safe_ticks;
    unsigned ime_pending, wram_bank, scalar, access, pc, hl, a;
    unsigned char wram[8192],hram[127];
} GBContext;
static void gb_tick(GBContext *c,unsigned n){ c->scalar+=n; }
static void gbrt_timed_jump(GBContext *c,unsigned pc,unsigned n){
    c->scalar+=n;c->pc=pc;
}
static unsigned gb_read8(GBContext *c,unsigned addr){
    c->access=c->scalar;
    return addr==0xfffe?c->hram[126]:0xab;
}
static void gb_write8(GBContext *c,unsigned addr,unsigned value){
    c->access=c->scalar;
    if(addr>=0xc000 && addr<0xe000 && c->wram_bank==1)c->wram[addr-0xc000]=value;
}
''')
    (root/'cart_internal.h').write_text('#include "runtime/include/gbrt.h"\n')
    unit=root/'cart_funcs_0.c'
    unit.write_text('''#include "cart_internal.h"
void load(GBContext *ctx) {
    gb_tick(ctx, 11);
    ctx->a = gb_read8(ctx, GB_HRAM_BASE + 0x7e);
    gb_tick(ctx, 1);
}
void store(GBContext *ctx) {
    gb_tick(ctx, 7);
    gb_write8(ctx, ctx->hl, ctx->a);
    gb_tick(ctx, 1);
}
void io(GBContext *ctx) {
    gb_tick(ctx, 11);
    ctx->a = gb_read8(ctx, GB_HRAM_BASE + 0x7f);
    gb_tick(ctx, 1);
}
void jump(GBContext *ctx) {
    gbrt_timed_jump(ctx, 0x2345, 12);
}
int main(void) {
    for(unsigned n=0;n<20;n++) for(unsigned ei=0;ei<2;ei++) {
        GBContext c={.safe_ticks=n,.ime_pending=ei};
        c.hram[126]=99;
        load(&c);
        assert(c.a==99 && c.access==((n>12&&!ei)?0:11));
        assert(n-c.safe_ticks+c.scalar==12);
        c.safe_ticks=n; c.scalar=0;
        jump(&c);
        assert(c.pc==0x2345 && n-c.safe_ticks+c.scalar==12);
        c.safe_ticks=n; c.scalar=0;
        io(&c);
        assert(c.a==0xab && c.access==11 && c.safe_ticks==n);
        for(unsigned a=0;a<65536;a++) for(unsigned b=1;b<=2;b++) {
            c.safe_ticks=n;c.scalar=c.access=0;c.hl=a;c.wram_bank=b;
            store(&c);
            unsigned direct=a>=0xc000 && a<0xe000 && b==1;
            assert(c.access==((direct && n>8 && !ei)?0:7));
            assert(n-c.safe_ticks+c.scalar==8);
            if(direct) {assert(c.wram[a-0xc000]==0xab); c.wram[a-0xc000]=0;}
        }
    }
}
''')
    script=Path(__file__).with_name('windows.py')
    subprocess.run([sys.executable,script,root],check=True)
    subprocess.run([sys.argv[1],'-O2',unit,'-o',root/'test'],check=True)
    subprocess.run([root/'test'],check=True)
