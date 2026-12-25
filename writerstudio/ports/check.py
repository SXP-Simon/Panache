from pathlib import Path
import math
import json
import sys
from itertools import pairwise

def dist(p, a, b):
    u, v = b[0]-a[0], b[1]-a[1]
    length = u*u + v*v
    t = max(0., min(1., ((p[0]-a[0])*u + (p[1]-a[1])*v)/length)) if length else 0
    return math.dist(p,(a[0]+u*t,a[1]+v*t))

def extract(f):
    data=json.loads(f.read_bytes())
    strokes=[s["pts"] for s in data["doc"]["objects"][0]["strokes"]]
    rings=[s for s in strokes if s[0]==s[-1]]
    wires=[s for s in strokes if math.dist(s[0],s[-1])>5]
    contacts=[min(dist(p,a,b) for r in rings for a,b in pairwise(r)) for s in wires for p in (s[0],s[-1])] if rings else []
    turns=[]
    for ring in rings:
        vectors=[math.atan2(b[1]-a[1],b[0]-a[0]) for a,b in pairwise(ring)]
        turns.extend(abs(math.degrees((x-y+math.pi)%(2*math.pi)-math.pi)) for x,y in pairwise([vectors[-1]]+vectors))
    return wires,rings,contacts,turns

def report(stage):
    turns,contacts,length=[],[],0
    miss=[]
    files=sorted(Path('before').glob('*.H.wsproj'))
    for original in files:
        stem=original.name.removesuffix('.H.wsproj')
        current=Path(stage)/original.name
        for ext in ('.C.wsproj','.png'):
            assert (original.parent/(stem+ext)).read_bytes()==(current.parent/(stem+ext)).read_bytes(),stem
        if stem.startswith('closed'):
            assert original.read_bytes()==current.read_bytes()
            continue
        prev=extract(original)
        wires,rings,ct,angles=extract(current)
        assert sorted(wires)==sorted(prev[0]),stem
        assert len(rings)==len(prev[1]),stem
        if stem.startswith('mixed'):
            continue
        if stem.startswith('origin'):
            ct=[min(ct)]
        contacts.extend(ct)
        turns.extend(angles)
        length+=sum(math.dist(a,b) for r in rings for a,b in pairwise(r))
        if any(r > .0001 for r in ct):
            miss.append(stem+' '+str([round(x,4) for x in ct]))
    print(stage,'contacts',len(contacts),'exact',sum(x<=.0001 for x in contacts), 'max gap',round(max(contacts),4),'turns',len(turns),'over45',sum(x>45 for x in turns),'over80',sum(x>80 for x in turns), 'max',round(max(turns),2),'ring_mm',round(length,3))
    print('\n'.join(miss[:6]))
if __name__ == '__main__':
    for name in sys.argv[1:]:
        report(name)
