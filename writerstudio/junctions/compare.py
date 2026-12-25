"""Use the default document-to-G-code path, then sample the pen footprint."""
import json
import numpy as np
from pathlib import Path
from bench import cover, paths
from writerstudio.project import load_project
from writerstudio.machine.gcode_gen import generate_from_document
from writerstudio.machine.gcode_parser import parse_gcode
from PIL import Image, ImageDraw, ImageFont

def read(folder,name):
    filename=Path(folder)/f"{name}.wsproj"
    data=json.loads(filename.read_bytes())
    doc=load_project(filename).document
    g=generate_from_document(doc)
    rt=parse_gcode(g.lines)
    assert rt.stroke_count==g.stroke_count>0
    return [s.points for s in rt.strokes],data["metadata"]["panache"]["pen_mm"]
def region(folder,name,center=(29.35,31.85),p=None,n=81,r=1.):
    (ox,oy)=center
    lines,w=read(folder,name)
    out=[]
    for path in lines:
        ps=[(x-ox,y-oy) for x,y in path]
        if all(x>r+1. for x,y in ps) or all(x<-r-1. for x,y in ps):continue
        out.append(ps)
    return cover(out, p or w, span=r, n=n)
def drawing(a):
    return Image.fromarray(np.where(a[:,:,None],np.array([32,55,81]),np.array([255,255,255])).astype('uint8'))
def panel(title,sub,columns,rows,filename):
    size=300
    width=len(columns)*(size+3)+165
    h=158+(size+3)*len(rows)
    out=Image.new("RGB",(width,h),"#e1e9e7")
    draw=ImageDraw.Draw(out)
    f=lambda size: ImageFont.truetype('/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc',size,index=2)
    draw.rectangle((0,0,width,95),fill="#143c39")
    draw.text((24,7),title,font=f(32),fill="white")
    draw.text((24,54),sub,font=f(20),fill="#d3eee7")
    for i,label in enumerate(columns):
        draw.text((165+i*(size+3)+size/2,125),label,anchor="mm",font=f(23),fill="#123c37")
    for j,(name,cells) in enumerate(rows):
        y=158+j*(size+3)
        draw.text((80,y+size/2),name,anchor="mm",font=f(22),fill="#203b3a")
        for i,cell in enumerate(cells):
            out.paste(drawing(cell).resize((size,size),Image.Resampling.LANCZOS),(165+i*(size+3),y))
    out.save(filename)
for name in ("cross","circ","ocirc"):
    assert Path("before",name+".png").read_bytes()==Path("after",name+".png").read_bytes()
for name in ("cross","ocirc","open","open-fine","circ-center"):
    assert read("before",name)==read("after",name)
assert read("after","circ-full")==read("after","circ")
for folder in ("before","after"):
    for n in ("cross","circ","ocirc"):
        a=region(folder,n)
        print(folder,n,"81 x 81 filled samples",a.sum(),"different from cross",(a^region(folder,"cross")).sum())
assert np.array_equal(region("before","cross"),region("before","circ"))
assert not region("after","ocirc")[40,40]
columns=["普通交叉","实心接点","空心端口","实心线端"]
rows=[]
for key,label in (("before","修正前"),("after","修正后")):
    row=[region(key,k,n=321,r=1.28) for k in ("cross","circ","ocirc")]
    row.append(region(key,"solid",center=(8.15,20.55),n=321,r=1.28))
    rows.append((label,row))
panel("导线交叉，还是连在一起？","WriterStudio 0.4.5 默认优化后回读 · 0.35 mm 圆笔 · 每格放大同样的 2.56 mm 正方形",columns,rows,"crossings.png")
columns=["0.25 mm","0.35 mm","0.50 mm","0.70 mm"]
rows=[]
for label in ("普通交叉","实心接点"):
    cells=[]
    for w in (.25,.35,.5,.7):
        name="circ" if w==.35 else "nib-"+str(w)
        a=region("after",name,n=321,r=1.28)
        cross=region("after","cross",p=w,n=321,r=1.28)
        assert (a^cross).sum()>0
        if label=="实心接点":
            print(w,"mm pen, extra area over cross",round((a&~cross).sum()*.008**2,3),"mm^2")
        cells.append(a if label=="实心接点" else cross)
    rows.append((label,cells))
panel("同一个实心点，换四种粗细的笔","接点源直径约 1.30 mm · 粗笔让普通交叉和实心接点更难分辨 · 按纸上实测线宽选笔",columns,rows,"widths.png")
row=[cover([paths(1.3,.35,mode)],.35,span=1.28,n=321) for mode in ("ring","coil","rim","inside")]
panel("为什么选相连的同心圈","离线几何试算 · 0.35 mm 圆笔 · 单独观察 1.30 mm 实心点，不画导线",["只走外圈","只走螺旋","螺旋加外圈","相连同心圈"],[("笔尖覆盖",row)],"variants.png")
