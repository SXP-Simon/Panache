"""Compare geometry at diagram::turned output. This is an internal fixture."""
from functools import lru_cache
import json
from math import dist, cos, sin, pi
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

S = 2
ink = "#213a50"
red = "#aa402d"
green = "#066c5c"
blue = "#29649e"
image = Image.new("RGB", (1510*S, 1280*S), "#edf2f1")
draw = ImageDraw.Draw(image)


@lru_cache(None)
def font(size,bold):
    style = "Bold" if bold else "Regular"
    return ImageFont.truetype(f"NotoSansCJK-{style}.ttc",size*S,index=2)


def point(x,y):
    return round(x*S), round(y*S)


def text(x,y,msg,size=24,color=ink,bold=False,anchor="lm"):
    draw.text(point(x,y),msg,fill=color,font=font(size,bold),anchor=anchor)


def load(stage):
    return [json.loads(s) for s in Path(stage+".jsonl").read_text().splitlines()]


def panel(stage, row, record):
    old = stage == "before"
    color = red if old else green
    x, y = (35 if old else 766), 183 + 480*row
    w, h = record["width"],record["height"]
    draw.rounded_rectangle([point(x,y),point(x+708,y+456)],radius=18*S,fill="white")
    text(x+27,y+35,("仅变换线条" if old else "同时变换线条和接点"),25,color,True)
    text(x+682,y+35,f"{record['angle']:+.2f} rad   ·   {w} × {h} px",23,ink,False,"rm")
    extent=7
    left=x+354-w*extent/2
    top=y+224-h*extent/2

    def xy(p):
        return point(left+(p[0]+.5)*extent,top+(p[1]+.5)*extent)

    draw.rectangle([point(left,top),point(left+w*extent,top+h*extent)],outline="#b6cbcc",fill="#f4f8f8",width=S)
    for i,value in enumerate(record["mask"]):
        if value == 0:
            continue
        a,b=divmod(i,w)
        shade=244-round(80*value/255)
        draw.rectangle([point(left+b*extent,top+a*extent),point(left+(b+1)*extent,top+(a+1)*extent)],fill=(shade,shade+5,shade+8))
    line=record['lines'][0]
    draw.line([xy(p) for p in line],fill=blue,width=3*S)
    for pt in (line[0],line[-1]):
        u,v=xy(pt)
        draw.ellipse([u-5*S,v-5*S,u+5*S,v+5*S],fill=blue)
    errors=[]
    for j, (dot,p) in enumerate(zip(record["dots"],(line[0],line[-1]))):
        c, a, b=dot
        errors.append(dist(c,p))
        if c[0] > w:
            text(x+681,top+58,f"圆心 →",21,color,True,"rm")
            text(x+683,top+90,f"x = {c[0]:.0f} px",20,color,False,"rm")
            continue
        def ring(t):
            return tuple(c[k]+(a[k]-c[k])*cos(t)+(b[k]-c[k])*sin(t) for k in (0,1))
        draw.line([xy(ring(i*pi/60)) for i in range(121)],width=3*S,fill=color)
        for u,v in (a,b):
            draw.line([xy(c),xy((u,v))],width=2*S,fill=color)
        u,v=xy(c)
        draw.ellipse([u-3*S,v-3*S,u+3*S,v+3*S],fill=color)
    print(f"{stage:6} {record['angle']:+.2f} rad  centre gaps {errors[0]:.6f} {errors[1]:.6f} px")
    text(x+354,y+417,f"圆心偏差     左 {errors[0]:.2f} px     右 {errors[1]:.2f} px",23,color,True,"mm")
    if not old:
        assert max(errors)<.0001
    else:
        assert min(errors)>1


text(36,57,"斜向标签旋转后，实心点跟上导线了吗？",44,ink,True)
text(40,120,"内部几何测试   /   同一段电路以 3 倍尺寸生成   /   灰色为原图墨迹，蓝色为导线，彩色圆为接点范围",24)
before, after=load('before'),load('after')
assert len(before)==len(after)==2
for row,(a,b) in enumerate(zip(before,after)):
    assert a['samples']==b['samples']==3
    assert a['mask']==b['mask'] and a["lines"]==b["lines"]
    assert len(a['dots'])==len(b['dots'])==2
    panel("before",row,a)
    panel("after",row,b)
text(38,1183,"每个框表示旋转后的小图。左栏右端的接点仍留在三倍坐标中，落在小图之外。",24)
text(38,1232,"这里直接将电路节点交给旋转函数。当前文字输入无法在斜标签中嵌入电路，本图只验证内部几何。",22)
image.resize((1510,1280),Image.Resampling.LANCZOS).save("comparison.png")
