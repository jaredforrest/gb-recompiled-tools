"""Reconstruct the fixed target set before loading the test capture."""
import csv, json, math, statistics, sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/'rust/scripts'))
from frames import board,frames,require
from deadlines import compare

def read(name):
    return Path(name+'.trace').read_text()

def save(name,rows):
    with open(name+'.csv','w',newline='') as out:
        writer=csv.DictWriter(out,fieldnames=list(rows[0]))
        writer.writeheader()
        writer.writerows(rows)

base=read('solo')
boundaries=[s[:3] for s in board(base)]
require(len(boundaries)==26426,'unexpected route')
common=None
for name in ('spans','mc','mix','cm','solo'):
    capture=list(board(read(name)))
    require([s[:3] for s in capture]==boundaries,'unpaired historical capture')
    late={r['frame'] for r in frames(capture) if r['work_us']>15000}
    common=late if common is None else common & late
require(len(common)==1302,'target set changed')
pairs=compare(base,read('geom'),probe=Path('host.probe').read_text())
scenes=list(csv.DictReader(open('scenes.csv')))
for r in pairs:
    r['persistent']=int(r['frame'] in common)
    r['single']=int(r['first']==r['last'])
    r['scene']=next(s['segment'] for s in scenes if int(s['start'])<=r['window']<=int(s['end']))
target=[r for r in pairs if r['persistent']]
save('paired',pairs)
save('target',target)
groups=[]
for name,rows in [('All',pairs),('Persistent',target),('Single',[r for r in pairs if r['single']]),('Persistent dense',[r for r in target if r['dirty_rows']>=96])]+[(s['segment'],[r for r in pairs if r['scene']==s['segment']]) for s in scenes]:
    g=dict(group=name,count=len(rows),targets=sum(r['persistent'] for r in rows),
           targets_recovered=sum(r['persistent'] and r['status']=='recovered' for r in rows),
           recovered=sum(r['status']=='recovered' for r in rows),new_misses=sum(r['status']=='lost' for r in rows),
           faster=sum(r['saved_us']>0 for r in rows),median_saved_us=statistics.median(r['saved_us'] for r in rows))
    for k in ['before','after']:
        work=sorted(r[k+'_us'] for r in rows)
        n=len(work)
        for label,val in dict(over=sum(t>15000 for t in work),mean=round(statistics.mean(work),2),
                p99=work[math.ceil(.99*n)-1],peak=work[-1],guest_late=sum(r[k+'_us']>r['budget_us'] for r in rows),
                excess_ms=round(sum(max(0,t-15000) for t in work)/1000,3)).items():
            g[k+'_'+label]=val
    groups.append(g)
save('groups',groups)
fields='frame scene persistent single dirty_rows distinct_sites before_us after_us saved_us status pack_after_us'.split()
records=[[r[k] for k in fields] for r in pairs]
Path('index.html').write_text(Path('template.html').read_text().replace('DATA_HERE',json.dumps(records,separators=(',',':'))))

# Timing-independent counts from the compiled simulator with local completion.
counters=[list(map(int,row)) for row in csv.reader(open('compiled.csv'))]
require(len(counters)==len(boundaries) and all(len(r)==6 for r in counters),'invalid probe')
metrics=['complete_calls','timing_calculated','timing_reused','partial_calls','partial_hits','bulk_last']
for r in pairs:
    rows=counters[r['first']-1:r['last']]
    r.update(dict(zip(metrics,map(sum,zip(*rows)))))
save('details',pairs)
coverage=[]
for name,subset in [('All',pairs),('Persistent',target),('Lab persistent',[r for r in target if 'lab' in r['scene']]),('Frame 5748',[pairs[5747]])]:
    result=dict(group=name,n=len(subset),either=sum(bool(r['timing_reused'] or r['bulk_last']) for r in subset))
    for m in metrics:
        result[m]=sum(r[m] for r in subset)
        result[m+'_frames']=sum(r[m]>0 for r in subset)
    coverage.append(result)
save('coverage',coverage)
sim=list(csv.DictReader(open('simulation.csv')))
require([int(t['slice']) for t in sim]==list(range(1,26427)),'invalid simulator slices')
for name,sample in [('All',pairs),('Persistent',target)]:
    indices=[i for r in sample for i in range(r['first']-1,r['last'])]
    before,after=[sum(int(sim[i][k]) for i in indices) for k in ('reference','candidate')]
    print(name,'simulated work change %.3f%%'%((after/before-1)*100))
