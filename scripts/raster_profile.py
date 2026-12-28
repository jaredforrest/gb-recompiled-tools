"""Join verified on-device samples to the uninstrumented reference."""
from pc_samples import board,frames,samples,category,resolver,require
from collections import Counter
import csv,sys,statistics as st
from pathlib import Path
ref,probe,nm=[Path(p).read_text() for p in sys.argv[1:4]]
base=list(board(ref))
run=list(board(probe))
require([r[:3] for r in base]==[r[:3] for r in run],'different execution')
metrics=[]
pc=samples(probe,len(run),metrics)
require(len(metrics)==len(run),'raster trailer missing')
lookup=resolver(nm)
rows=[]
cats=['compiled','CPU helpers','memory','bulk memory','timing','PPU','audio','presentation','other']
for f,pr in zip(frames(base),frames(run),strict=True):
    i,j=f['first_slice']-1,f['last_slice']
    remote,local,partial,wait,draw,worker,miss,access=map(sum,zip(*metrics[i:j]))
    counts=Counter(category(lookup(addr)) for group in pc[i:j] for addr in group)
    row=dict(frame=f['frame'],window=f['window'],slices=j-i,baseline_us=f['work_us'],probe_us=pr['work_us'],
             remote=remote,local=local,partial_pixels=partial,wait_us=wait/40,draw_us=draw/40,worker_us=worker/40,
             pack_us=pr['pack_us'],ibus_misses=miss,accesses=access,samples=counts.total())
    row.update({k:counts[k] for k in cats})
    rows.append(row)
out=csv.DictWriter(sys.stdout,fieldnames=list(rows[0]))
out.writeheader()
out.writerows(rows)
single=[r for r in rows if r['slices']==1]
late=[r for r in single if r['baseline_us']>15000]
for label,part in [('pass',[r for r in single if r['baseline_us']<=15000]),('late',late),
                   ('20ms',[r for r in late if r['baseline_us']>=20000]),('lab',[r for r in late if 27<=r['window']<=43]),
                   ('worst',[max(single,key=lambda r:r['baseline_us'])])]:
    if not part:continue
    n=sum(r['samples'] for r in part)
    print(label,len(part),'no worker',sum(not r['remote'] for r in part),'samples',n,file=sys.stderr)
    print('mean', {k:round(st.mean(r[k]for r in part),2)for k in list(rows[0])[3:13]},file=sys.stderr)
    print('share',{k:round(100*sum(r[k]for r in part)/n,1)for k in cats} if n else {},file=sys.stderr)
