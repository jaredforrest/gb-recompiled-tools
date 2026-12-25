"""Synthetic checks for optional generated code passes."""
import subprocess
import sys
import tempfile
from collections import Counter
from pathlib import Path

from fuse import END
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
