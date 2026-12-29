"""Instrument only a temporary copy of the guest renderer."""
from pathlib import Path
import sys
root=Path(sys.argv[1])
p=root/'src/guest/ppu.rs'
s=p.read_text()
for i,mark in enumerate(['let y: u32 = (*ppu).ly as u32;\n    let bit: u32 = (1) << (y & 31);','if !reuse_fetch_timing(ppu, &*active) {','(*p).mode_cycles = u32::from(above.dots);','dmg_pixels(p, ctx, dots);','(*p).draw_x = end as u16;\n            return dots;','phase = if (*ppu).draw_x == 160 {']):
    assert s.count(mark)==1,mark
    s=s.replace(mark,mark+'\n            FETCH['+str(i)+'] += 1;')
p.write_text(s+'\npub(crate) static mut FETCH:[u32;6]=[0;6];\n')
