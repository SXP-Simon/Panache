"""Report centre-line and native lengths separately from the uncoloured chart."""
import collections
import json
import math
from itertools import pairwise
from pathlib import Path
import sys

def read(f):
    d=json.loads(f.read_bytes())
    kinds=d['metadata']['panache']['pages'][0]['stroke_kinds']
    k=collections.Counter()
    labels=[]
    for s,c in zip(d['doc']['objects'][0]['strokes'],kinds,strict=True):
        p=s['pts']
        label='chart' if p[0][1]<36 else c
        k[label]+=sum(math.dist(a,b) for a,b in pairwise(p))
        if label=='chart':
            labels.append(tuple(map(tuple,p)))
    return k, sorted(labels)

if __name__=='__main__':
    print("mode opacity body_mm pen_mm chart_mm chart_same")
    for mode in ('C','H'):
        folder=Path(sys.argv[1])
        (_,chart)=read(folder/f'o100.{mode}.wsproj')
        for f in sorted(folder.glob(f'o*.{mode}.wsproj'),key=lambda f:int(f.name[1:].split('.')[0])):
            k,labels=read(f)
            print(mode,f.name[1:].split('.')[0],*[round(k[c],3) for c in ('C','N','chart')],int(labels==chart))
