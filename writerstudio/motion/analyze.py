import csv,sys
data=list(csv.DictReader(open(sys.argv[1],encoding='utf-8')))
assert len(data)==180
score=lambda d,phase,key:sum(float(d[phase+"_"+s+"_"+key]) for s in ["digit","latin"])
for raw in '012':
 cases=[d for d in data if d['thin']==raw]
 print('thinning',raw,'n',len(cases),'unchanged PNG / Chinese / file',*[sum(int(d['same_'+k]) for d in cases) for k in ['alpha','han','file']])
 for k in ['parts','strokes','mm']:
    a=[score(d,'before',k) for d in cases]
    b=[score(d,'after',k) for d in cases]
    print(k,round(sum(a),2),round(sum(b),2),'fewer',sum(x>y for x,y in zip(a,b)),'more',sum(x<y for x,y in zip(a,b)))
for k in ['parts','strokes','mm']:
 def ratio(d):
    return score(d,'after',k)/max(score(d,'before',k),.01)
 cases=sorted([d for d in data if d['thin']=='1'],key=ratio)
 print(k,'worst and best',*['-'.join([d[x] for x in ['font','size','fine','seed','thin']])+f" {ratio(d):.3f}" for d in [*cases[:2],*cases[-2:]]])
