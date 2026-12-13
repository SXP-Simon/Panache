"""Offline benchmark only. Run with the four pinned source fonts in a directory.
Build approximate graph centerlines, not original stroke order, timing or pressure.
Dependencies: fonttools, Pillow, numpy, scikit-image. No model weights or network access.
"""
from pathlib import Path
from PIL import ImageFont
from skimage.morphology import skeletonize
import numpy as np
import math,json,sys

def simplify(points, epsilon):
    if len(points)<3: return points
    (ax,ay),(bx,by)=points[0],points[-1]
    dx,dy=bx-ax,by-ay
    def distance(p):
        x,y=p[0]-ax,p[1]-ay
        t=max(0,min(1,(x*dx+y*dy)/max(1,dx*dx+dy*dy)))
        return math.hypot(x-dx*t,y-dy*t)
    d,i=max((distance(p),i) for i,p in enumerate(points))
    if d<=epsilon:return [points[0],points[-1]]
    return simplify(points[:i+1],epsilon)[:-1]+simplify(points[i:],epsilon)

def paths(font,c):
    mask=font.getmask(c,mode="L")
    cover=np.asarray(mask).reshape(mask.size[::-1])
    skeleton=skeletonize(cover>128)
    verts=set((int(x),int(y)) for y,x in zip(*np.nonzero(skeleton)))
    def adj(p):
        x,y=p
        for i in (-1,0,1):
            for j in (-1,0,1):
                if not (i or j) or (x+i,y+j) not in verts: continue
                if i*j and ((x+i,y) in verts or (x,y+j) in verts):continue
                yield x+i,y+j
    g={p:set(adj(p)) for p in verts}
    segments=[]
    def order(p):return p[1],p[0]
    for p in sorted(g,key=lambda q:(len(g[q])==2,*order(q))):
        while g[p]:
            chain=[p]
            a=p
            while g[a]:
                b=min(g[a],key=order)
                chain.append(b)
                g[b].remove(a)
                g[a].remove(b)
                a=b
                if len(g[a])!=1:break
            if len(chain)>5:segments.append(chain)
    # Smooth quantization with a short symmetric window, retaining both ends.
    curves=[]
    for points in segments:
        sm=[points[0]]
        for i in range(1,len(points)-1):
            r=min(i,len(points)-1-i,5)
            sm.append(tuple(np.mean(points[i-r:i+r+1],axis=0)))
        sm.append(points[-1])
        curves.append(simplify(sm,0.95))
    size=max(mask.size)
    return [[[round(1000*x/size),round(1000*y/size)] for x,y in line] for line in curves]

def write(root,output):
    a,b=[ImageFont.truetype(str(root/('JasonHandwriting%d.ttf'%i)),320) for i in [1,2]]
    # Skip incompatible legacy hint bytecode for the in-memory measurement.
    from fontTools.ttLib import TTFont
    from io import BytesIO
    font=TTFont(root/'ChenYuluoyan-2.0-Thin.ttf')
    for table in ('fpgm','prep','cvt '):
        if table in font: del font[table]
    buf=BytesIO()
    font.save(buf)
    buf.seek(0)
    other=ImageFont.truetype(buf,320)
    old=TTFont(root/'ChenYuluoyan-Thin-Monospaced.ttf')
    for table in ('fpgm','prep','cvt '):
        if table in old: del old[table]
    buf2=BytesIO()
    old.save(buf2)
    buf2.seek(0)
    mono=ImageFont.truetype(buf2,320)
    for name,fonts in [('morning',[a,b]),('evening',[other,mono])]:
        glyphs={}
        for c in "的明日月人山水木一二三大小天地在字和風中下雨光年來":
            choices=[paths(f,c) for f in fonts if f!=mono or ord(c) in old.getBestCmap()]
            if len(choices)==2 and choices[0]==choices[1]: choices.pop()
            if all(0<len(p)<=40 and sum(map(len,p))<=512 for p in choices):
                glyphs[c]=choices
        pack=dict(version=1,name="Pen study "+name,license='OFL-1.1',glyphs=glyphs)
        (output/(name+'.panache-hand.json')).write_text(json.dumps(pack,ensure_ascii=False,separators=(',',':')),encoding='utf8')
        print(name,len(glyphs),''.join(glyphs))
if __name__=='__main__':
    write(Path(sys.argv[1]), Path(sys.argv[2]))
