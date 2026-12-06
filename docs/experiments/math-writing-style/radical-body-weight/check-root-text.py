"""Compare original-problem MCP ZIP renders. Requires pillow, mcp 1.x.
python check-root-text.py --repo . --old baseline.exe --new candidate.exe --out output
"""
import argparse
import asyncio
import hashlib
import json
import math
import os
import sys
from pathlib import Path
from statistics import median
from tempfile import TemporaryDirectory
from itertools import groupby

from PIL import Image, ImageDraw, ImageFont


FONTS = {"li46":("李国夫手写体.ttf",46),"qing22":("青叶手写体.ttf",22)}
CASES = {"fraction": r"$\frac{dx}{\sqrt{1-\frac{1}{2}\sin^2{x}}}$",
         "short": r"$\sqrt{x}$", "squares": r"$\sqrt{x^2+y^2}$", "letter":"x"}
STEPS={"thin":-0.5,"normal":0.0,"bold":0.5}
PAPER={"width":1450,"height":600,"left_margin":46,"right_margin":32,
       "top_margin":35,"bottom_margin":30,"line_spacing":95,"paper":"plain"}


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


async def export(binary, out):
    from mcp_client import call,isolated_session
    from math_writing_samples import export_image
    out.mkdir(parents=True,exist_ok=True)
    manifest = {"sha256":sha(binary),"seed":23,"formulas":CASES,"paper":PAPER,"samples":{}}
    with TemporaryDirectory() as td:
        async with isolated_session(binary, Path(td)) as (client,_):
            for g,(font,size) in FONTS.items():
                for style in ["neat","loose"]:
                    for case,formula in CASES.items():
                        if case=="letter" and style=="loose": continue
                        saved=await call(client,"save_section",markdown=formula,style={"font":font,
                            "font_size":size,"seed":23,"math_writing_style":style,"transparent_background":True})
                        draft=saved.structuredContent["draft_id"]
                        rev=1
                        for step,value in STEPS.items():
                            if step!="normal" and (case not in {"short","letter"} or g!="li46"):continue
                            tuned=await call(client,"tune_handwriting",draft_id=draft,expected_revision=rev,
                                             changes={**PAPER,"ink_thickness":value})
                            rev=tuned.structuredContent["revision"]
                            page=await export_image(client,draft,rev);box=page.getchannel("A").getbbox()
                            stem=f"{g}-{style}-{case}-{step}";target=out/(stem+".png")
                            page.crop(box).save(target)
                            manifest["samples"][stem]={"crop_xyxy":box,"sha256":sha(target)}
    (out/"manifest.json").write_text(json.dumps(manifest,indent=2,ensure_ascii=False),encoding="utf8")


def runs(img, orient, position):
    length=img.width if orient=="row" else img.height
    vals=[img.getpixel((i,position) if orient=="row" else (position,i)) for i in range(length)]
    sections=[]
    for ink,group in groupby(enumerate(vals),lambda s:s[1]>=8):
        run=list(group)
        if ink:
            opacity=sum(a for _,a in run)
            sections.append((sum(i*a for i,a in run)/opacity,opacity/255,run[0][0],run[-1][0]))
    return sections


# Normal-setting coordinates on the tightly cropped PNG. Each interval is a
# run of neighboring rows through ONE stroke, away from its ends and crossings.
# 'x' uses the rising upper-right branch; 'i' uses the stem below its dot.
RANGES={
    ("li46","neat","fraction"):{"arm":(40,53,17),"x":(55,58,136),"i":(59,63,86)},
    ("li46","loose","fraction"):{"arm":(40,54,23),"x":(56,59,142),"i":(60,64,93)},
    ("li46","neat","short"):{"arm":(7,13,15),"x":(7,10,35)},
    ("li46","loose","short"):{"arm":(7,17,13),"x":(8,11,33)},
    ("li46","neat","squares"):{"arm":(7,22,17),"x":(14,19,36)},
    ("li46","loose","squares"):{"arm":(7,22,19),"x":(15,20,41)},
    ("li46","neat","letter"):{"x":(3,6,13)},
    # At 22 px a fraction denominator's x has too few rows between crossing
    # and endpoint for a stable number. Keep its ink visible; measure the root.
    ("qing22","neat","fraction"):{"arm":(19,26,10)},
    ("qing22","loose","fraction"):{"arm":(18,25,11)},
    ("qing22","neat","short"):{"arm":(4,7,7)},
    ("qing22","loose","short"):{"arm":(4,7,7)},
    ("qing22","neat","squares"):{"arm":(4,10,8)},
    ("qing22","loose","squares"):{"arm":(4,10,8)},
    ("qing22","neat","letter"):{},
}


def collect(im, orient, positions, start_at, rank=None):
    values=[];at=start_at
    for v in positions:
        options = runs(im,orient,v)
        if rank is not None:
            mid,w,lo,hi=options[rank]
        else:
            mid,w,lo,hi=min(options,key=lambda o: abs(o[0]-at))
            assert abs(mid-at)<(1.5 if values else 4.5),(orient,v,at,options)
        values.append((v,mid,w,lo,hi));at=mid
    pos,mid,wid,lo,hi=zip(*values); px=sum(pos)/len(pos); py=sum(mid)/len(mid)
    slope=sum((x-px)*(y-py) for x,y in zip(pos,mid))/sum((x-px)**2 for x in pos)
    normal=median(wid)/math.hypot(1,slope)
    box=(min(lo),min(pos),max(hi)+1,max(pos)+1) if orient=="row" else (min(pos),min(lo),max(pos)+1,max(hi)+1)
    return {"normal_width":round(normal,3),"box_xyxy":box,"slope":round(slope,3),
            "profile":[[v,round(m,2),round(w,3)] for v,m,w,_,_ in values]}


def letter_offsets(baseline,directory):
    # A new root contour can move the whole radicand inside the tightly
    # cropped formula. Match the unchanged letter's image neighbourhood
    # before probing it so both versions measure the same part of its arm.
    anchors={("neat","short"):(21,7,39,26),("loose","short"):(21,7,39,26),
             ("neat","fraction"):(124,55,139,69),("loose","fraction"):(131,55,146,69),
             ("neat","squares"):(23,15,38,35),("loose","squares"):(27,17,44,35)}
    offsets={}
    for (style,case),(x0,y0,x1,y1) in anchors.items():
        filename=f"li46-{style}-{case}-normal.png"
        pre=Image.open(baseline/filename).getchannel("A"); post=Image.open(directory/filename).getchannel("A")
        scores=[]
        for dx in range(-3,4):
            for dy in range(-3,4):
                pixels=[abs(pre.getpixel((x,y))-post.getpixel((x+dx,y+dy)))
                        for x in range(x0,x1) for y in range(y0,y1)
                        if 0<=x+dx<post.width and 0<=y+dy<post.height]
                scores.append((sum(pixels)/len(pixels),dx,dy))
        err,dx,dy=min(scores)
        assert err<18,(style,case,err)
        offsets["li46",style,case]=(dx,dy)
    return offsets


def audit(directory,offsets=None):
    offsets=offsets or {}
    samples=json.loads((directory/"manifest.json").read_text(encoding="utf8"))["samples"]
    results={}
    for stem,record in samples.items():
        g,style,case,step=stem.split("-")
        ax,ay,*_=samples[f"{g}-{style}-{case}-normal"]["crop_xyxy"]
        bx,by,*_=record["crop_xyxy"];dx,dy=ax-bx,ay-by
        im=Image.open(directory/(stem+".png")).getchannel("A")
        marks={}
        for what,(first,last,x_at_first) in RANGES[g,style,case].items():
            ox,oy = offsets.get((g,style,case),(0,0)) if what in ("x","i") else (0,0)
            marks[what]=collect(im,"row",range(first+dy+oy,last+dy+oy+1),x_at_first+dx+ox)
        if case!="letter":
            begin,end=(.55,.66) if case=="short" else (.68,.82)
            a,z=round(begin*im.width),round(end*im.width)
            marks["roof"]=collect(im,"column",range(a,z+1),0,rank=1 if case=="fraction" else 0)
            assert abs(marks["roof"]["slope"]) < .2, (stem,marks["roof"])
        results[stem]=marks
    return results


def compare(repo,out):
    data={v:audit(out/v,letter_offsets(out/"old",out/v)) for v in ("old","new")}
    (out/"measurements.json").write_text(json.dumps(data,indent=2),encoding="utf8")
    label_font=repo/"assets/font_assets/霞鹜文楷.ttf"
    def text(draw,x,y,string,size=18,color="#243b46"):
        draw.text((x,y),string,font=ImageFont.truetype(str(label_font),size),fill=color)
    def image(case,g,v,style,step="normal"):
        img=Image.open(out/v/f"{g}-{style}-{case}-{step}.png"); canvas=Image.new("RGB",img.size,"white")
        canvas.paste(img,(0,0),img.getchannel("A"));return canvas
    def enlarge(im,n):
        return im.resize((im.width*n,im.height*n),Image.Resampling.NEAREST)
    columns=[("old","neat","修改前 · 工整"),("new","neat","修改后 · 工整"),("new","loose","修改后 · 潦草")]
    def head(img,title,sub):
        draw=ImageDraw.Draw(img)
        text(draw,20,12,title,28);text(draw,20,56,sub,17)
        return draw
    for g,(font,size) in FONTS.items():
        c=425 if g=="li46" else 310
        sheet=Image.new("RGB",(3*c,1400),"white")
        dr=head(sheet,"根号与根号内的字母",f"{font[:-4]} · {size} px · 种子 23 · 默认墨宽")
        for j,(_,_,title) in enumerate(columns):text(dr,18+j*c,95,title,22)
        y=140
        for case,title in [("fraction","截图原题分式"),("short","短根式  √x"),("squares","长根式  √(x²+y²)")]:
            dr.line((18,y,sheet.width-18,y),fill="#b8cbd0");text(dr,18,y+6,title,18);y+=40
            maxheight = max(image(case,g,v,s).height for v,s,_ in columns)
            for j,(v,s,_) in enumerate(columns):
                im=image(case,g,v,s);x=18+j*c
                sheet.paste(im,(x,y));text(dr,x+im.width+12,y,"1×",15)
                sheet.paste(enlarge(im,2),(x,y+maxheight+15))
                m=data[v][f"{g}-{s}-{case}-normal"]
                at=y+3*maxheight+27
                text(dr,x,at,f"上升臂 {m['arm']['normal_width']:.2f}　 根顶 {m['roof']['normal_width']:.2f} px",16)
                if "x" in m:
                    letters=f"x 的右上笔 {m['x']['normal_width']:.2f}"
                    if "i" in m: letters+=f"　 sin 的 i 笔杆 {m['i']['normal_width']:.2f}"
                    text(dr,x,at+24,letters+" px",16)
            y+=3*maxheight+(88 if g=="li46" else 62)
        text(dr,18,y,"每题上排原尺寸，下排放大 2×。墨宽取实际 PNG 的抗锯齿透明度积分，已校正笔画倾角。",15)
        if g=="qing22":
            text(dr,18,y+25,"22 px 分母的 x 在交点与端点之间可采的行数很少，此图只列根号笔宽。",15)
        sheet.crop((0,0,sheet.width,y+(55 if g=="qing22" else 32))).save(out/f"root-and-letters-{g}.png",optimize=True)
    c=350;sh=Image.new("RGB",(3*c,950),"white");dr=head(sh,"同一支笔调细或调粗","李国夫手写体 · 46 px · 种子 23 · 修改后 · 3× 放大")
    for j,title in enumerate(["正文 x","工整 √x","潦草 √x"]):text(dr,18+j*c,97,title,22)
    y=147
    for step,delta in STEPS.items():
        dr.line((18,y,sh.width-18,y),fill="#b8cbd0");text(dr,18,y+6,f"笔画粗细  {delta:+.1f} px" if delta else "笔画粗细  0 px",19);y+=43
        for j,(case,s) in enumerate([("letter","neat"),("short","neat"),("short","loose")]):
            im=image(case,"li46","new",s,step);x=18+j*c
            sh.paste(enlarge(im,3),(x,y))
            m=data["new"][f"li46-{s}-{case}-{step}"]
            label=f"x  {m['x']['normal_width']:.2f} px"
            text(dr,x,y+99,label,16)
            if case=="short":
                text(dr,x,y+124,f"上升臂 {m['arm']['normal_width']:.2f}　 根顶 {m['roof']['normal_width']:.2f} px",16)
        y+=164
    text(dr,18,y,"三行只改变同一项墨迹设置。数值是在原尺寸导出上测得的法向墨宽。",15)
    sh.crop((0,0,sh.width,y+36)).save(out/"pressure-sweep.png",optimize=True)
    sh=Image.new("RGB",(1490,1200),"white");dr=head(sh,"笔画取样位置","李国夫手写体 · 46 px · 种子 23 · 图像放大 3×")
    colors={"arm":"#168555","roof":"#116e9f","x":"#b04f17","i":"#8a4299"}
    for j,(w,color) in enumerate(colors.items()): text(dr,18+j*170,90,{"arm":"上升臂","roof":"根顶","x":"x 的右上笔","i":"sin 的 i 笔杆"}[w],17,color)
    for j,(_,_,title) in enumerate(columns):text(dr,18+j*487,130,title,20)
    y=175
    for case,title in [("fraction","截图原题分式"),("short","短根式"),("squares","长根式")]:
        text(dr,18,y,title,17);y+=30
        high=0
        for j,(v,s,_) in enumerate(columns):
            im=enlarge(image(case,"li46",v,s),3);x=18+j*487
            sh.paste(im,(x,y));high=max(high,im.height)
            for name,record in data[v][f"li46-{s}-{case}-normal"].items():
                x0,y0,x1,y1=record["box_xyxy"]
                dr.rectangle((x+3*x0-2,y+3*y0-1,x+3*x1+1,y+3*y1+1),outline=colors[name],width=1)
        y+=high+19
    sh.crop((0,0,sh.width,y)).save(out/"sampling-46.png",optimize=True)


def main():
    pp=argparse.ArgumentParser(description=__doc__)
    for name in ["repo","old","new","out"]:
        pp.add_argument("--"+name,type=Path,required=name!="new")
    args=pp.parse_args();repo=args.repo.resolve()
    sys.path.insert(0,str(repo/"crates/panache-mcp/tests"))
    os.environ["PANACHE_FONT_DIR"]=str(repo/"assets/font_assets")
    os.environ["PANACHE_MARKDOWN_WORKER"]=str(repo/"app/web/prepare-text-worker.js")
    asyncio.run(export(args.old.resolve(strict=True),args.out/"old"))
    if args.new:
        asyncio.run(export(args.new.resolve(strict=True),args.out/"new"))
        compare(repo,args.out)


if __name__=="__main__":
    main()
