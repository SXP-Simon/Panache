
"""Probe four sheet corners and interior samples under valid asymmetric page constraints."""
from math import floor,ceil,sqrt
from random import Random
rnd=Random(280)
def round_mm(x): return floor(x*10000.+.5)/10000.
minimum=(10.*9.99995/20_000_000.)**.5
assert minimum*.5 > .0011
trials=0
min_margin=10.
for w in range(1,12001):
    h_max=min(12000,20_000_000//w)
    for h in {h_max, min(h_max,w),max(1,w//100),rnd.randrange(1,h_max+1)}:
        width=max(10.,9.99995*w/h)
        s=width/w; height=round_mm(h*s)
        if not (10<=width<=1000 and 10<=height<=1000):continue
        assert s>=minimum
        for x,y in ((0,0),(w-1,h-1),(rnd.randrange(w),rnd.randrange(h))):
            left=floor(round_mm((x+.5)*s)*1e3)
            ordinate=round_mm(height-(y+.5)*s)
            for i in [left,left+1]:
                project=i/1e3
                machine=float(f"{project:.3f}")
                down=float(f"{height-ordinate:.3f}")
                assert project==machine
                for u,v in ((project,height-ordinate),(machine,down)):
                    assert 0<=u<=width and 0<=v<=height
                    assert x==floor(u/s) and y==floor(v/s)
                    min_margin=min(min_margin,u-x*s,(x+1)*s-u,v-y*s,(y+1)*s-v)
            trials+=1
print("taps",trials,"min pixel (mm)",minimum,"min measured margin (mm)",min_margin)
