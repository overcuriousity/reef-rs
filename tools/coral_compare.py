import json,sys,glob,collections
d=sys.argv[1]; SPD=8640
cor=[];chem=[]
for f in sorted(glob.glob(d+'/*.jsonl')):
    for l in open(f):
        try:r=json.loads(l)
        except:continue
        if r.get('kind')=='corals':cor.append(r)
        elif r.get('kind')=='chem':chem.append(r)
s0=min(r['step'] for r in chem)
first,last=cor[0],cor[-1]
par={r['step']:r['par_surface'] for r in chem}
ks=sorted(par)
import bisect
def lit(step):
    j=bisect.bisect_left(ks,step); j=min(j,len(ks)-1); return par[ks[j]]
lastday=[r for r in cor if (r['step']-s0)//SPD==9]
print('colony reserve0->end(mmol) gain cells sym/host0->end skeleton0->end | last day: ext dark/lamp, pulse dark/lamp, feed-out? (n rows %d)'%len(lastday))
for c0 in first['colonies']:
    i=c0['id']; c1=[c for c in last['colonies'] if c['id']==i][0]
    dk=[c for r in lastday for c in r['colonies'] if c['id']==i and lit(r['step'])<1]
    lp=[c for r in lastday for c in r['colonies'] if c['id']==i and lit(r['step'])>200]
    av=lambda v,k: sum(x[k] for x in v)/len(v) if v else float('nan')
    print('%d  %.4f->%.4f  %+.4f  cells %d->%d  %.3f->%.3f  %.3f->%.3f | ext %.2f/%.2f pulse %.2f/%.2f alive %s'%(i,c0['reserve_c']*1e3,c1['reserve_c']*1e3,(c1['reserve_c']-c0['reserve_c'])*1e3,c0['cells'],c1['cells'],c0['sym_c']/c0['host_c'],c1['sym_c']/c1['host_c'],c0['skeleton_mol']*1e3,c1['skeleton_mol']*1e3,av(dk,'ext_mean'),av(lp,'ext_mean'),av(dk,'pulse_mean'),av(lp,'pulse_mean'),c1['alive']))
print('keys',sorted(first['colonies'][0].keys()))
t=[r['day'] for r in cor if r.get('day')]
print('day totals last:',{k:round(v*1e3,4) for k,v in t[-1].items()})
c=[r for r in chem if (r['step']-s0)//SPD==9]
mm=lambda k:(min(x[k] for x in c)*1e3,max(x[k] for x in c)*1e3)
print('last day PO4 %.3f..%.3f NO3 %.2f..%.2f NO2 %.2f..%.2f POC %.2f..%.2f'%(mm('Po4')+mm('No3')+mm('No2')+mm('PomC')))
