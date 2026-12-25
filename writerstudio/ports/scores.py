import json, math, sys
from pathlib import Path
from itertools import pairwise
from check import dist, extract
def full(d):
    problems, contacts, turns, fallback = [],[],[],[]
    for p in sorted(Path(d).glob('*.H.wsproj')):
        name=p.name.split('.H.')[0]
        obj=json.loads(p.read_bytes())
        if 'C' in obj['metadata']['panache']['pages'][0]['stroke_kinds']:
            fallback.append(name)
            continue
        strokes=[s["pts"] for s in obj["doc"]["objects"][0]["strokes"]]
        rings=[s for s in strokes if s[0]==s[-1]]
        wires=[s for s in strokes if math.dist(s[0],s[-1])>1]
        assert rings, name
        ct=[min(dist(p,a,b) for r in rings for a,b in pairwise(r)) for s in wires for p in (s[0],s[-1])]
        assert len(wires) == (3 if name.startswith("three") else 1),name
        angles=extract(p)[3]
        if max(ct, default=0)>.0001 or max(angles)>45:
            problems.append((name,round(max(ct,default=0),4),round(max(angles),1)))
        contacts.extend(ct)
        turns.extend(angles)
    print(d,'fallback',len(fallback),len(contacts),'gap',sum(x>.0001 for x in contacts),round(max(contacts),4),'sharp>45',sum(x>45 for x in turns),round(max(turns),1),'cases',len(problems))
    print(' '.join(f'{k}[{c},{a}]' for k,c,a in problems[:16]))
if __name__=='__main__':
    for name in sys.argv[1:]:
        full('extra-'+name)
