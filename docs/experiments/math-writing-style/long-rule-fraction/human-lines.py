"""Rebuild the reference from the original MathWriting InkML (Pillow).
Usage: python human-lines.py <Panache checkout> <1e5e33fe83cccf09.inkml> <out.png>
The selected samples belong to a single recorded expression. CC BY-NC-SA 4.0.
"""
from pathlib import Path
import sys, hashlib, xml.etree.ElementTree as ET
from PIL import Image, ImageDraw, ImageFont

root, recording, destination=map(Path,sys.argv[1:])
assert hashlib.sha256(recording.read_bytes()).hexdigest()=='5c00da529e5a4f06a51db6218782a772fd6e710daeafd9dd6793018bfb38ef3e'
doc=ET.parse(recording)
traces=[[tuple(map(float,p.split()))[:2] for p in node.text.split(',')] for node in doc.findall('{*}trace')]
W,H=980,723
s=2
paper=Image.new('RGB',(W*s,H*s),'#ffffff')
draw=ImageDraw.Draw(paper)
def note(x,y,txt,sz=16,color='#24424a'):
    draw.text((x*s,y*s),txt,font=ImageFont.truetype(str(root/'assets/font_assets/霞鹜文楷.ttf'),sz*s),fill=color)
def line(pts,ink,width=1):
    draw.line([(round(x*s),round(y*s)) for x,y in pts],fill=ink,width=max(1,round(width*s)),joint='curve')
def dot(x,y,rad,ink):
    draw.ellipse(((x-rad)*s,(y-rad)*s,(x+rad)*s,(y+rad)*s),fill=ink)
note(23,12,'同一道算式，真人怎样写两条长横',29)
note(25,55,'Google MathWriting 真人轨迹 · 分数线单独落笔，根顶由根钩一笔接出。',18)
colors={5:'#276394',7:'#a85023'}
for j,(i,title) in enumerate([(5,'分数线　轨迹 5'),(7,'根号　轨迹 7')]):
    x=28+j*215
    line([(x,104),(x+30,104)],colors[i],3)
    note(x+39,91,title,17)
xs=[x for trail in traces for x,y in trail]
ys=[y for trail in traces for x,y in trail]
fit=min(905/(max(xs)-min(xs)),220/(max(ys)-min(ys)))
for i,trail in enumerate(traces):
    projected=[(27+(x-min(xs))*fit,128+(y-min(ys))*fit) for x,y in trail]
    line(projected,colors.get(i,'#34383b'),2 if i in colors else 1.7)
line([(22,360),(958,360)],'#c4cfd2')
note(24,370,'把首末两点连成弦，单看横笔偏离这条弦的程度',21)
note(25,403,'按各自笔长归一化。纵向偏移放大 7 倍。根顶从斜臂转横的采样点 42 起算。',16)
for i,skip,cy in [(5,0,530),(7,42,650)]:
    trail=traces[i][skip:]
    x0,y0=trail[0];xn,yn=trail[-1];span=xn-x0
    norm=[((x-x0)/span,(y-(y0+(yn-y0)*(x-x0)/span))/span) for x,y in trail]
    mx=max(abs(y) for x,y in norm)
    print('trace',i,'start point',skip,'samples',len(norm),'max residual/span',round(mx,5),'end-to-end slope',round((yn-y0)/span,5))
    # Both profiles move to the right; preserve point order for tiny backtracks.
    left,right=182,946
    line([(left,cy),(right,cy)],'#c4cfd2')
    note(27,cy-23,('分数线' if i==5 else '根顶')+f'　{mx*100:.1f}%',16,colors[i])
    coords=[(left+(right-left)*u,cy+(right-left)*v*7) for u,v in norm]
    line(coords,colors[i],1.8)
note(24,682,'百分比为最大偏离量 / 横笔长度。无笔压数据，原迹用固定笔宽重绘。© Google LLC · CC BY-NC-SA 4.0',15,'#4c656d')
paper.resize((W,H),Image.Resampling.LANCZOS).save(destination,optimize=True)
