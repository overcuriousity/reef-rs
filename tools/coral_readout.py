import json,sys,glob,collections
d=sys.argv[1]; SPD=8640
rows=[]
for f in sorted(glob.glob(d+'/*.jsonl')):
    for l in open(f):
        l=l.strip()
        if l:
            try: rows.append(json.loads(l))
            except Exception as e: pass
start=min(r['step'] for r in rows if 'step' in r)
day=lambda s:(s-start)//SPD
chem=collections.defaultdict(list); cor=collections.defaultdict(list); ev=collections.Counter(); evs=[]
inv=[]
for r in rows:
    k=r.get('kind')
    if k=='chem': chem[day(r['step'])].append(r)
    elif k=='corals': cor[day(r['step'])].append(r)
    elif k=='event':
        e=r['event']; name=e if isinstance(e,str) else list(e.keys())[0]; ev[name]+=1
        if name not in('CoralAttacked','FlowRefreshed','CoralGrew'): evs.append((r['step']-start,e))
    elif k=='inventory': inv.append(r)
print('== water (per tank day: min..max), umol/L unless said')
print('day  pH          O2         alk(eq/m3)   Ca(mol/m3)   NH4        NO2        NO3        PO4        POC        omega     temp')
for dd in sorted(chem):
    c=chem[dd]
    def mm(k,s=1.0,f='%.2f'):
        v=[x[k]*s for x in c]; return (f+'..'+f)%(min(v),max(v))
    print('%3d  %s  %s  %s  %s  %s  %s  %s  %s  %s  %s  %s'%(dd,mm('ph'),mm('O2',1e3,'%.0f'),mm('Alk',1,'%.3f'),mm('Ca',1,'%.3f'),mm('Tan',1e3),mm('No2',1e3),mm('No3',1e3),mm('Po4',1e3,'%.3f'),mm('PomC',1e3),mm('omega_arag'),mm('temp_c',1,'%.1f')))
print('== colonies at the end of each tank day; day totals are the whole tank (mmol C)')
ids=sorted({c['id'] for dd in cor for r in cor[dd] for c in r['colonies']})
for i in ids:
    print('-- colony',i)
    print('day alive cells patches tissue(mmolC) sym/host reserve(mmolC) skeleton(mmol) ext_day ext_night stress_max pulse_day')
    for dd in sorted(cor):
        rs=[(r,[c for c in r['colonies'] if c['id']==i]) for r in cor[dd]]
        rs=[(r,c[0]) for r,c in rs if c]
        if not rs: continue
        last=rs[-1][1]
        # day vs night by par in chem rows nearest
        par={x['step']:x['par_surface'] for x in chem[dd]}
        def lit(step):
            ks=sorted(par); 
            import bisect
            j=min(range(len(ks)),key=lambda q:abs(ks[q]-step)); return par[ks[j]]>50
        dv=[c['ext_mean'] for r,c in rs if lit(r['step'])]; nv=[c['ext_mean'] for r,c in rs if not lit(r['step'])]
        pv=[c['pulse_mean'] for r,c in rs if lit(r['step'])]
        av=lambda v: sum(v)/len(v) if v else float('nan')
        print('%3d %5s %5d %5d   %8.4f     %5.3f    %8.4f     %8.3f    %.2f    %.2f     %.2f     %.2f'%(dd,last['alive'],last['cells'],last['patches'],(last['host_c']+last['sym_c'])*1e3,last['sym_c']/max(last['host_c'],1e-30),last['reserve_c']*1e3,last['skeleton_mol']*1e3,av(dv),av(nv),max(c['stress_mean'] for r,c in rs),av(pv)))
print('== whole-tank coral day totals (as logged on the following day), mmol C')
for dd in sorted(cor):
    t=cor[dd][-1].get('day')
    if t: print('totals of day %d: fixed %.4f burnt %.4f eaten %.4f  (fixed/burnt %.2f)'%(dd-1,t['fixed_c']*1e3,t['burnt_c']*1e3,t['eaten_c']*1e3,t['fixed_c']/max(t['burnt_c'],1e-30)))
print('== events',dict(ev))
for s,e in evs[:40]: print('  step +%d %s'%(s,json.dumps(e)[:200]))
if inv:
    a,b=inv[0],inv[-1]
    print('== books: first/last',{k:(a[k],b[k]) for k in ('c','n','p','ca')})
