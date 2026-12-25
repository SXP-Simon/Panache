"""Read generated fixtures and replay default WriterStudio instructions without a device."""
from collections import Counter
from itertools import pairwise
from math import dist
from pathlib import Path
from functools import lru_cache
import csv
import sys
import json

from writerstudio.project import load_project
from writerstudio.machine.gcode_gen import generate_from_document
from writerstudio.machine.gcode_parser import parse_gcode

def length(lines):
    return sum(dist(a,b) for pts in lines for a,b in pairwise(pts))

def geometry(d, name):
    project = json.loads((d/name).read_bytes())
    items = project["doc"]["objects"][0]["strokes"]
    kinds = project["metadata"]["panache"]["pages"][0]["stroke_kinds"]
    split = 65 if name.startswith("pair") else 74
    result = {kind:[] for kind in ["main","detail"]}
    for item,k in zip(items,kinds,strict=True):
        line=tuple((x,210-y) for x,y in item["pts"])
        target = "detail" if line[0][1] >= split else "main"
        result[target].append((k,line))
    return result

@lru_cache(maxsize=24)
def replay(d,name):
    doc=load_project(d/name).document
    assert (doc.page.width,doc.page.height)==(148,210)
    job=generate_from_document(doc)
    data=parse_gcode(job.lines)
    assert data.stroke_count==job.stroke_count
    return [s.points for s in data.strokes]

def summarize(d,name):
    sections=geometry(d,name)
    stats=[]
    for area, lines in sections.items():
        for tag in "NCE":
            selected=[line for k,line in lines if k==tag]
            stats.extend([len(selected),round(length(selected),4)])
    paths=replay(d,name)
    stats.extend([len(paths),round(length(paths),4)])
    return stats, sections

def compare(left,right):
    fields=[s+'_'+k+'_'+unit for s in ['main','detail'] for k in 'NCE' for unit in ['strokes','mm']]
    fields+=['replay_strokes','replay_mm']
    out=csv.writer(sys.stdout,lineterminator='\n')
    out.writerow(['case','same_png','same_file','same_detail_geometry']+
                 [stage+'_'+field for stage in ['old','new'] for field in fields])
    paths=sorted(p.name for p in left.glob('*.wsproj'))
    assert paths==sorted(p.name for p in right.glob('*.wsproj'))
    for name in paths:
        row=name.split('.')[0]+'.png'
        assert (left/row).read_bytes()==(right/row).read_bytes()
        before,old=summarize(left,name)
        after,new=summarize(right,name)
        same=(left/name).read_bytes()==(right/name).read_bytes()
        detail=Counter(old['detail'])==Counter(new['detail'])
        if not name.startswith('pair'):
            assert detail, name
            if '-hidden.' in name or '-none.' in name or '-only.' in name or '-minus.' in name:
                assert same,name
            if '-low.' in name or '-tint.' in name:
                assert after[2]>20 and before[2]==0
        if name.startswith('pair-40-255-30.H.full'):
            assert old['detail'] and any(k=='E' for k,line in old['detail'])
            assert new['detail'] and all(k=='C' for k,line in new['detail'])
            assert Counter(old['main'])==Counter(new['main'])
        out.writerow([name,1,int(same),int(detail)]+before+after)

if __name__=="__main__":
    compare(Path(sys.argv[1]),Path(sys.argv[2]))
