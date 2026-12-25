"""Compare original and compressed C dispatch across every PC on emitted pages."""
from pathlib import Path
import re
import subprocess
import sys
import tempfile

# Both dispatchers call a stub recording the original implementation body.
# Miss records include the reason, address, bank and number of candidate banks.
PRELUDE = """
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
typedef struct { unsigned target, reason, count, bank, addr; } GBContext;
enum { GB_DISPATCH_FALLBACK_BANK_NOT_COMPILED=1,
       GB_DISPATCH_FALLBACK_ADDRESS_NOT_COMPILED=2 };
static void gbrt_execute_dispatch_fallback(GBContext *c, uint16_t bank, uint16_t addr,
                                           unsigned reason, unsigned count) {
    *c=(GBContext){0,reason,count,bank,addr};
}
"""
RUNNER = """
typedef void (*Dispatch)(GBContext *,uint16_t,uint16_t);
static unsigned long total;
static void check(Dispatch a, Dispatch b, unsigned page) {
    for (unsigned i=0;i<257;i++) {
        unsigned pc=(page<<8)+i;
        for (unsigned j=0;j<514;j++) {
            unsigned bank=j==512?32768:j==513?65535:j;
            GBContext x={0}, y={0};
            a(&x,pc,bank);
            b(&y,pc,bank);
            if (!(x.target || x.reason) || x.target!=y.target || x.reason!=y.reason ||
                x.count!=y.count || x.bank!=y.bank || x.addr!=y.addr) {
                fprintf(stderr,"dispatch mismatch page %x bank %u PC %x\\n",page,bank,pc);
                exit(1);
            }
            total++;
        }
    }
}
"""


def main():
    original, packed = map(Path, sys.argv[1:3])
    cc = sys.argv[3] if len(sys.argv)>3 else 'cc'
    names = {}
    for path in original.glob('cart_funcs_*.c'):
        for fn, body in re.findall(r'void (\w+)\(GBContext\* ctx\) \{\s*(body_\w+)\(ctx\);\s*\}', path.read_text()):
            names[fn] = (path.name, body)
    chunks = sorted(original.glob('cart_dispatch_chunk_*.c'))
    if not chunks or [p.name for p in chunks] != sorted(p.name for p in packed.glob('cart_dispatch_chunk_*.c')):
        raise ValueError('dispatch chunks differ or missing')
    with tempfile.TemporaryDirectory() as tmp:
        total = 0
        for chunk in chunks:
            old = chunk.read_text()
            new = (packed/chunk.name).read_text()
            pages = re.findall(r'void cart_dispatch_([0-9a-f]{2})\(',old)
            if not pages or 'compact_targets' not in new and any(int(p,16)<128 for p in pages):
                raise ValueError('missing compact dispatcher')
            funcs = sorted(set(re.findall(r'\b(\w+)\(ctx\); break;',old)))
            stubs = []
            ids = {}
            for fn in funcs:
                index = ids.setdefault(names.get(fn,fn),len(ids)+1)
                stubs.append(f'static void {fn}(GBContext *c) {{c->target={index};}}')
            # Targets may be canonical wrappers referenced from another page.
            for fn in re.findall(r'^    (\w+),?$',new,re.M):
                if fn in names and fn not in funcs:
                    index = ids.setdefault(names[fn],len(ids)+1)
                    stubs.append(f'static void {fn}(GBContext *c) {{c->target={index};}}')
            calls = [f'check(old_{p},cart_dispatch_{p},0x{p});' for p in pages]
            program = '\n'.join([PRELUDE,*stubs,old.replace('cart_dispatch_', 'old_'),
                                 new,RUNNER,'int main(void) {',*calls,'printf("%lu",total); }'])
            src = Path(tmp)/'check.c'
            src.write_text(program.replace('#include "cart_internal.h"',''))
            exe = Path(tmp)/'check'
            subprocess.run([cc,'-std=c11','-O1',src,'-o',exe],check=True)
            total += int(subprocess.check_output([exe]))
        print(f'PASS {total} dispatch comparisons')


if __name__ == '__main__':
    main()
