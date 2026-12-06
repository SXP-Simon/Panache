"""Actual MCP export with normal writing perturbations (seed 23).

python inspect-loose-tips.py --repo . --old baseline.exe --new candidate.exe --out evidence
Dependencies: pillow, mcp>=1.12,<2. The worker and fonts are taken from --repo.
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


SIZES = [46, 72]
FONT = "李国夫手写体.ttf"
PAPER = {"width": 1450, "height": 600, "left_margin": 46, "right_margin": 32,
         "top_margin": 35, "bottom_margin": 30, "line_spacing": 95, "paper": "plain"}
FORMULAS = {"exists": "　".join(["∃"] * 5), "roots": "$" + r"\quad ".join([r"\sqrt{x}"] * 5) + "$",
            "fraction": r"$\frac{dx}{\sqrt{1-\frac{1}{2}\sin^2{x}}}$"}


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


async def render(path, out):
    from mcp_client import call, isolated_session
    from math_writing_samples import export_image

    out.mkdir(parents=True, exist_ok=True)
    manifest = {"binary_sha256": digest(path), "font": FONT, "seed": 23,
                "math_writing_style": "loose", "sizes": SIZES, "formulas": FORMULAS, "paper": PAPER}
    with TemporaryDirectory() as td:
        async with isolated_session(path, Path(td)) as (client, _):
            for size in SIZES:
                for case, formula in FORMULAS.items():
                    saved = await call(client, "save_section", markdown=formula, style={
                        "font": FONT, "font_size": size, "seed": 23,
                        "math_writing_style": "loose", "transparent_background": True})
                    draft = saved.structuredContent["draft_id"]
                    tuned = await call(client, "tune_handwriting", draft_id=draft,
                                       expected_revision=1, changes=PAPER)
                    page = await export_image(client, draft, tuned.structuredContent["revision"])
                    box = page.getchannel("A").getbbox()
                    assert box
                    file = out / f"{case}-{size}.png"
                    page.crop(box).save(file)
                    manifest[file.name] = {"sha256": digest(file), "crop": box}
    (out/"manifest.json").write_text(json.dumps(manifest, indent=2, ensure_ascii=False), encoding="utf8")


def parts(im, case):
    if case == "fraction":
        return [(im,(0,0))]
    alpha=im.getchannel("A")
    mask = [bool(alpha.crop((x,0,x+1,alpha.height)).getbbox()) for x in range(alpha.width)]
    parts = []
    for has_ink, group in groupby(enumerate(mask),lambda pair: pair[1]):
        xx=[x for x,_ in group]
        if has_ink:
            box = im.crop((xx[0], 0, xx[-1]+1,im.height)).getchannel("A").getbbox()
            parts.append((im.crop((xx[0],box[1],xx[-1]+1,box[3])),(xx[0],box[1])))
    assert len(parts) == 5
    return parts


def runs(alpha,x):
    samples = [alpha.getpixel((x,y)) for y in range(alpha.height)]
    out = []
    for active, group in groupby(enumerate(samples),lambda pair: pair[1]>=8):
        ys=list(group)
        if active:
            total=sum(w for _,w in ys)
            out.append((sum(y*w for y,w in ys)/total, total/255))
    return out


def trace(im, case, stroke):
    # Follow an isolated free end from the middle of the stroke to its tip.
    side = -1 if case=="exists" else 1
    alpha = im.getchannel("A")
    start = round(im.width * {"exists":0.62, "roots":0.66, "fraction":0.75}[case])
    rank = {"upper":0,"middle":1,"lower":-1,"roof":1 if case=="fraction" else 0,"bar":0}[stroke]
    at,width = runs(alpha,start)[rank]
    pts = [(start,at,width)]
    for xx in range(start+side, im.width if side>0 else -1, side):
        nearby = [(mid,w) for mid,w in runs(alpha,xx) if abs(at-mid)<=2.3]
        if not nearby:
            break
        at,width=min(nearby,key=lambda r: abs(at-r[0]))
        pts.append((xx,at,width))
    assert len(pts) >= 5, (case,stroke,pts)
    vx = sum(p[0] for p in pts)/len(pts); vy=sum(p[1] for p in pts)/len(pts)
    slope = sum((x-vx)*(y-vy) for x,y,_ in pts)/sum((x-vx)**2 for x,_,_ in pts)
    scale = math.hypot(1,slope)
    mid = median(w/scale for _,_,w in pts[:max(2,len(pts)//4)])
    # Length of the contiguous outer run below 70% of central ink width.
    tip = 0
    for x,y,w in reversed(pts):
        if w/scale >= .70*mid:
            break
        tip+=1
    central = [w/scale for _,_,w in pts[:-max(2,math.ceil(2*mid))]]
    return {"mid_width_px":round(mid,3),"tip_below_70pct_px":round(tip*scale,3),
            "shaft_width_range_px":[round(min(central),3),round(max(central),3)] if central else [],
            "tip_start":list(pts[-1][:2]),"mid_start":list(pts[0][:2]),
            "samples":[[x,round(y,2),round(w/scale,3)] for x,y,w in pts]}


STROKES={"exists":["upper","middle","lower"],"roots":["roof"],"fraction":["bar","roof"]}


def audit(directory):
    values = {}
    for case, strokes in STROKES.items():
        for size in SIZES:
            src = Image.open(directory / f"{case}-{size}.png")
            for index,(im,xy) in enumerate(parts(src,case),1):
                for stroke in strokes:
                    record = trace(im,case,stroke)
                    record["glyph_origin"] = xy
                    values[f"{case}/{size}/{index}/{stroke}"] = record
    return values


def compare(repo, out):
    data = {v:audit(out/v) for v in ("old","new")}
    (out/"measurements.json").write_text(json.dumps(data,indent=2),encoding="utf8")
    ff=repo/"assets/font_assets/霞鹜文楷.ttf"
    def put(draw,xy,s,sz=17,color="#314957"):
        draw.text(xy,s,font=ImageFont.truetype(str(ff),sz),fill=color)
    def white(src):
        c=Image.new("RGB",src.size,"white")
        c.paste(src,(0,0),src.getchannel("A"))
        return c

    page=Image.new("RGB",(978,850),"white"); draw=ImageDraw.Draw(page)
    put(draw,(22,12),"潦草模式的横笔与收笔",28)
    put(draw,(22,55),"李国夫手写体 · 46 px · 种子 23 · 原尺寸导出",18)
    columns=[(22,"old","修改前"),(512,"new","修改后")]
    for x,v,title in columns: put(draw,(x,91),title,21)
    y=137
    for case,title in [("exists","∃ 连写五次"),("roots","√x 连写五次"),("fraction","原题分式")]:
        draw.line((22,y-4,955,y-4),fill="#b3c6cb")
        put(draw,(22,y+5),title)
        y+=39
        h=0
        for x,v,_ in columns:
            im=white(Image.open(out/v/f"{case}-46.png"))
            page.paste(im,(x,y));h=max(h,im.height)
        y+=h+21
        if case=="fraction":
            put(draw,(22,y),"同一分式放大 2×。上方横笔是外分数线，下方横笔是根顶线。",16)
            y+=34
            for x,v,_ in columns:
                im=white(Image.open(out/v/f"{case}-46.png"))
                page.paste(im.resize((im.width*2,im.height*2),Image.Resampling.NEAREST),(x,y))
            y+=2*h+18
    page.crop((0,0,page.width,y)).save(out/"loose-five-and-fraction.png",optimize=True)

    board=Image.new("RGB",(1060,1000),"white");draw=ImageDraw.Draw(board)
    put(draw,(22,12),"端点局部与墨宽",28)
    put(draw,(22,55),"李国夫手写体 · 72 px · 种子 23 · 原图等倍率放大 5×",18)
    columns=[(22,"old","修改前"),(541,"new","修改后")]
    for x,v,title in columns: put(draw,(x,95),title,21)
    y=141
    for case,stroke,title in [("exists","upper","第一个 ∃ 的上横左端"),("exists","middle","第一个 ∃ 的中横左端"),
                              ("exists","lower","第一个 ∃ 的下横左端"),
                              ("roots","roof","第一个 √x 的根顶右端"),("fraction","bar","原题外分数线的右端"),
                              ("fraction","roof","原题根顶线的右端")]:
        draw.line((22,y-5,1038,y-5),fill="#b3c6cb")
        put(draw,(22,y),title);y+=33
        for x,v,_ in columns:
            rec=data[v][f"{case}/72/1/{stroke}"]
            tx,ty=rec["tip_start"];ox,oy=rec["glyph_origin"]
            tx+=ox;ty+=oy
            img=Image.open(out/v/f"{case}-72.png")
            left=round(tx)-(4 if case=="exists" else 24)
            # On a short radical the x under the roof nearly enters a tall
            # crop; use the same narrower window on both source exports.
            crop_h=9 if case=="roots" else 13
            top=round(ty)-crop_h//2
            crop=white(img.crop((left,top,left+29,top+crop_h))).resize((145,5*crop_h),Image.Resampling.NEAREST)
            board.paste(crop,(x,y+5*((13-crop_h)//2)))
            put(draw,(x+165,y+1),f"中段等效墨宽   {rec['mid_width_px']:.2f} px",16)
            put(draw,(x+165,y+31),f"端部细段长度   {rec['tip_below_70pct_px']:.1f} px",16)
        y+=83
    put(draw,(22,y),"端部细段从笔尖向内量到墨宽首次达到中段 70% 的位置，依据原始透明度并校正倾斜。",16)
    y+=31
    put(draw,(22,y),"数字描述变细的距离；端帽形状可直接比较上方相同尺度的像素。",16)
    board.crop((0,0,board.width,y+36)).save(out/"loose-endpoints-72.png",optimize=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("repo", "old", "new", "out"):
        parser.add_argument("--"+name, type=Path, required=name!="new")
    args = parser.parse_args()
    repo = args.repo.resolve()
    sys.path.insert(0, str(repo/"crates/panache-mcp/tests"))
    os.environ["PANACHE_FONT_DIR"] = str(repo/"assets/font_assets")
    os.environ["PANACHE_MARKDOWN_WORKER"] = str(repo/"app/web/prepare-text-worker.js")
    asyncio.run(render(args.old.resolve(strict=True), args.out/"old"))
    if args.new:
        asyncio.run(render(args.new.resolve(strict=True), args.out/"new"))
        compare(repo,args.out)


if __name__ == "__main__":
    main()
