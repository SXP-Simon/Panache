"""Render one source five times on the same line. Use the committed Markdown worker and an MCP release binary."""
import argparse
import asyncio
import hashlib
import json
import math
import os
import sys
import xml.etree.ElementTree as ET
from itertools import groupby
from pathlib import Path
from statistics import median
from tempfile import TemporaryDirectory
from PIL import Image, ImageDraw, ImageFont

TEX = r"\frac{dx}{\sqrt{1-\frac{1}{2}\sin^2{x}}}"
CASES = [(46,23,"李国夫手写体"),(46,7,"李国夫手写体"),(22,71,"青叶手写体"),(72,29,"李国夫手写体")]

async def export(repo, binary, out):
    sys.path.insert(0,str(repo/"crates/panache-mcp/tests"))
    from mcp_client import call, isolated_session
    from math_writing_samples import export_image
    os.environ["PANACHE_FONT_DIR"]=str(repo/"assets/font_assets")
    os.environ["PANACHE_MARKDOWN_WORKER"]=str(repo/"app/web/prepare-text-worker.js")
    out.mkdir(parents=True,exist_ok=True)
    sample="$"+r"\quad ".join([TEX]*5)+"$"
    with TemporaryDirectory() as home:
        async with isolated_session(binary,Path(home)) as (client,_):
            for size,seed,font in CASES:
                for mode in ("loose","neat"):
                    saved=await call(client,"save_section",markdown=sample,style={
                        "font":font+".ttf","font_size":size,"math_writing_style":mode,
                        "seed":seed,"transparent_background":True})
                    id=saved.structuredContent["draft_id"]
                    tuned=await call(client,"tune_handwriting",draft_id=id,expected_revision=1,
                        changes={"width":1750,"height":600,"left_margin":46,"right_margin":32,
                                 "top_margin":35,"bottom_margin":30,"line_spacing":95,"paper":"plain"})
                    im=(await export_image(client,id,tuned.structuredContent["revision"])).getchannel("A")
                    im.crop(im.getbbox()).save(out/f"{size}-{seed}-{mode}.png")
    return sample

def split_equations(im):
    cols=[im.crop((x,0,x+1,im.height)).getextrema()[1]>8 for x in range(im.width)]
    groups=[list(gr) for on,gr in groupby(range(im.width),lambda x:cols[x]) if on]
    assert len(groups)==5, (im.size, [(g[0],g[-1]) for g in groups])
    parts=[]
    for xs in groups:
        part=im.crop((xs[0],0,xs[-1]+1,im.height))
        parts.append(part.crop(part.getbbox()))
    return parts

def runs(im,x):
    records=[]
    for ink,ys in groupby(range(im.height),lambda y:im.getpixel((x,y))>8):
        if ink:
            ys=list(ys)
            a=[im.getpixel((x,y))/255 for y in ys]
            records.append((sum(y*v for y,v in zip(ys,a))/sum(a),sum(a)))
    return records

def contour(im,feature):
    bar=feature=="bar"
    start,end=round(im.width*(.035 if bar else .205)),round(im.width*(.97 if bar else .935))
    anchor=round(im.width*.83)
    first=runs(im,anchor)[0 if bar else 1]
    found={anchor:first}
    for xs in (range(anchor-1,start-1,-1),range(anchor+1,end+1)):
        y=first[0]; previous=anchor
        for x in xs:
            val=min(runs(im,x),key=lambda v:abs(v[0]-y))
            if abs(val[0]-y)>0.65+0.18*abs(x-previous) or abs(val[1]-first[1]) > max(0.22,first[1]*0.12): continue
            found[x]=val
            y=val[0];previous=x
    xs=sorted(found); ys=[found[x][0] for x in xs]
    assert len(xs)>.85*(end-start), (im.size,feature,len(xs),end-start)
    chord=[ys[0]+(ys[-1]-ys[0])*(xs[i]-xs[0])/(xs[-1]-xs[0]) for i in range(len(ys))]
    residual=[v-c for v,c in zip(ys,chord)]
    return {"x0":start,"x1":end,"sampled_x":xs,"center_y":[round(y,3) for y in ys],
            "bow_px":round(max(abs(n) for n in residual),2),
            "median_width_px":round(median(v[1] for v in found.values()),2)}

def board(args):
    repo,old,new,out=args.repo,args.old,args.new,args.out
    feature=args.feature
    data={}
    for size,seed,_ in CASES:
        for mode in ("neat","loose"):
            name=f"{size}-{seed}-{mode}.png"
            a,b=[Image.open(p/name).convert("L") for p in (old,new)]
            if mode=="neat": assert a.size==b.size and a.tobytes()==b.tobytes(),name
            for source,im in (("before",a),("after",b)):
                # At 22 px nested lines can be too close for independent tracking.
                parts=split_equations(im)
                if size>=46 and mode=="loose":
                    data[f"{size}-{seed}-{mode}-{source}"]=[{k:contour(part,k) for k in ("bar","roof")} for part in parts]
    (out/"centerlines.json").write_text(json.dumps(data,ensure_ascii=False,indent=1),encoding="utf8")
    fontfile=str(repo/"assets/font_assets/霞鹜文楷.ttf")
    def paint(d,x,y,s,n=18): d.text((x,y),s,font=ImageFont.truetype(fontfile,n),fill="#233d48")
    def ink(dst,mask,x,y,s=1):
        if s!=1:mask=mask.resize((round(mask.width*s),round(mask.height*s)),Image.Resampling.LANCZOS)
        dst.paste("#191a1b",(x,y),mask)
    sheet=Image.new("RGB",(1080,680),"white"); d=ImageDraw.Draw(sheet)
    item="外分数线" if feature=="bar" else "根号顶线"
    paint(d,18,10,item+"怎么写过一整行",30)
    paint(d,20,53,"同一道分式连续写五次。李国夫手写体 · 46 px · 种子 23 · 默认笔迹扰动与笔重。",18)
    label1="上一版" if feature=="bar" else "上一轮 · 已改外分数线"
    for y,folder,label in [(88,old,label1),(239,new,"本轮 · 潦草")]:
        d.line((18,y,1060,y),fill="#b9cbd0");paint(d,20,y+6,label,19)
        im=Image.open(folder/"46-23-loose.png").convert("L")
        ink(sheet,im,22,y+44,min(1.16,1020/im.width))
    y=393;d.line((18,y,1060,y),fill="#b9cbd0")
    paint(d,20,y+8,"真人相近算式",18);paint(d,488,y+8,"本轮原题 · 两个落笔样本",18)
    # Raw XY traces from the cited human InkML; no pen-pressure channel.
    root=ET.parse(args.inkml)
    traces=[[(float(pt.split()[0]),float(pt.split()[1])) for pt in t.text.split(",")] for t in root.findall("{*}trace")]
    xs,ys=zip(*(v for t in traces for v in t));ratio=min(425/(max(xs)-min(xs)),135/(max(ys)-min(ys)))
    for i,t in enumerate(traces):
        pts=[(22+(x-min(xs))*ratio,445+(yy-min(ys))*ratio) for x,yy in t]
        d.line(pts,fill="#116c75" if i==(5 if feature=="bar" else 7) else "#242424",width=2,joint="curve")
    pictures=split_equations(Image.open(new/"46-23-loose.png").convert("L"))
    for idx,x in [(0,490),(3,780)]:ink(sheet,pictures[idx],x,445,1.62)
    paint(d,20,599,"左侧为同一份真人轨迹的整式重绘，蓝绿标出所看的那一笔。右侧两式取自上方同一行。",16)
    paint(d,20,629,"真人记录 © Google LLC · MathWriting · train/1e5e33fe83cccf09 · CC BY-NC-SA 4.0",15)
    sheet.crop((0,0,1080,663)).save(out/"original-five.png")
    chart=Image.new("RGB",(1040,460),"white"); d=ImageDraw.Draw(chart)
    paint(d,18,12,item+"离开直线多少",28)
    paint(d,18,53,"每格对应同一行中的一次落笔。扣去首尾两点的连线，纵向放大 10 倍；下方是最大偏离。",16)
    for ri,(label,data_key) in enumerate([("上轮","before"),("本轮","after")]):
        yy=144+143*ri;paint(d,18,yy-11,label,18)
        for i,r in enumerate(data[f"46-23-loose-{data_key}"]):
            pos=r[feature]["center_y"];x=80+i*190;w=156
            xs=r[feature]["sampled_x"]; ts=[(xx-xs[0])/(xs[-1]-xs[0]) for xx in xs]
            points=[(x+t*w,yy+(v-pos[0]-(pos[-1]-pos[0])*t)*10) for t,v in zip(ts,pos)]
            d.line((x,yy,x+w,yy),fill="#bcc9cc");d.line(points,width=2,fill="#16656a")
            paint(d,x,yy+42,f"{i+1}   {r[feature]['bow_px']:.2f} px",15)
    paint(d,20,373,"取透明 PNG 里逐列墨迹重心，避开圆头和根钩。图中剩下的弧度已扣除整式倾斜。",16)
    paint(d,20,405,"小量起伏亦含像素栅格和抗锯齿误差。笔形请结合原题图验收。",15)
    chart.save(out/"centerlines.png")
    return data

if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    for arg in ("repo","out","binary","old","new","inkml"):p.add_argument("--"+arg,type=Path,required=arg in ("repo","out"))
    p.add_argument("--feature",choices=["bar","roof"])
    a=p.parse_args();a.repo=a.repo.resolve();a.out.mkdir(parents=True,exist_ok=True)
    if a.binary:
        src=asyncio.run(export(a.repo,a.binary.resolve(),a.out))
        (a.out/"export.json").write_text(json.dumps({"source":src,"binary_sha256":hashlib.sha256(a.binary.read_bytes()).hexdigest(),"cases":CASES},ensure_ascii=False,indent=2),encoding="utf8")
    else:board(a)
