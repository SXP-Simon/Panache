"""Read eight original MathWriting records, then render each normalized label via a real Panache MCP.
python render-records.py --repo <repo> --mcp <binary> --out <dir> [--archive mathwriting-2024-excerpt.tgz]
Without --archive, read the eight bundled InkML files in <out>/inks.
"""
import argparse
import asyncio
import hashlib
import json
import os
from pathlib import Path
import sys
import tarfile
from tempfile import TemporaryDirectory
import xml.etree.ElementTree as ET

from PIL import Image, ImageDraw, ImageFont

GROUPS = [
    ("greek-in-use", "希腊字母在真人算式里怎样连写", [
        ("017b290258802288","三个 μ 放在下标里"),
        ("01a0415f932322d3","ρ 和重复的 ν，分子与分母里的大小变化"),
        ("002b6a98000765fb","φ 的变体分别出现在偏导数与函数里"),
        ("02c82a919e114b86","大写 Ψ 与小写 ρ、φ 并列"),
    ]),
    ("complex-in-use", "把复杂结构写回同一道真人算式", [
        ("05fa73b7807336c8","偏导数中的 ζ、上方一点与下标 j"),
        ("0667cabda0ae2b81","大写 Ξ、指数分式与分母根号"),
        ("022be26e0a8ab535","态矢与求和上下限，第二个 ψ 带下标 n"),
        ("00d4fc6636cbf2d9","双行列向量、方括号与行内下标"),
    ]),
]
FONT="李国夫手写体.ttf"
PAPER={"width":1600,"height":720,"left_margin":50,"right_margin":45,"top_margin":44,
       "bottom_margin":40,"line_spacing":110,"paper":"plain"}
STYLE={"font":FONT,"font_size":46,"seed":23,"transparent_background":True}
def sha(b):return hashlib.sha256(b).hexdigest()
def get_inks(out,archive):
    needed={sample for _,_,rows in GROUPS for sample,_ in rows}
    dest=out/"inks"; dest.mkdir(exist_ok=True)
    if archive:
        with tarfile.open(archive) as tf:
            for entry in tf:
                p=Path(entry.name)
                if p.stem in needed and p.suffix==".inkml":
                    (dest/p.name).write_bytes(tf.extractfile(entry).read())
    return dest

def read_human(path):
    tree=ET.parse(path)
    meta={a.get("type"):a.text for a in tree.findall("{*}annotation")}
    assert meta["inkCreationMethod"]=="human" and meta["sampleId"]==path.stem
    paths=[[tuple(map(float,pt.split()))[:2] for pt in tr.text.split(",")] for tr in tree.findall("{*}trace")]
    xs,ys=zip(*(point for stroke in paths for point in stroke))
    scale=min(420/(max(xs)-min(xs) or 1),115/(max(ys)-min(ys) or 1))*4
    im=Image.new("L",(round((max(xs)-min(xs))*scale)+16,round((max(ys)-min(ys))*scale)+16))
    draw=ImageDraw.Draw(im)
    for stroke in paths:
        coords=[(7+(x-min(xs))*scale,7+(y-min(ys))*scale) for x,y in stroke]
        draw.line(coords,fill=255,width=8,joint="curve")
        for x,y in (coords[0],coords[-1]):draw.ellipse((x-4,y-4,x+4,y+4),fill=255)
    return im.crop(im.getbbox()),meta

def make_plate(repo, title, records, output):
    paper=Image.new("RGB",(1260,876),"white"); draw=ImageDraw.Draw(paper)
    font=repo/"assets/font_assets/霞鹜文楷.ttf"
    def label(x,y,s,size,color="#243d47"):draw.text((x,y),s,font=ImageFont.truetype(str(font),size),fill=color)
    label(22,9,title,30)
    label(23,57,"三栏照录同一条 InkML 的算式。右侧两栏同字体、同字号、同种子，整式按相同比例显示。",18)
    for x,name in zip([22,442,855],["真人原迹","Panache · 工整","Panache · 潦草"]):label(x,102,name,22)
    for i,(name,meta,images) in enumerate(records):
        y=143+170*i
        draw.line((20,y,1237,y),fill="#c3d1d4")
        label(22,y+5,name,18)
        limit=lambda im:min(390/im.width,92/im.height)
        pair_scale=min(limit(images[1]),limit(images[2]),1.9)
        for x,mask,scale in zip((22,442,855),images,(limit(images[0]),pair_scale,pair_scale)):
            im=mask.resize((max(1,round(mask.width*scale)),max(1,round(mask.height*scale))),Image.Resampling.LANCZOS)
            paper.paste("#182022",(x,y+38+(96-im.height)//2),im)
        label(22,y+137,f"MathWriting · {meta['splitTagOriginal']}/{meta['sampleId']}",14,"#506971")
    draw.line((20,817,1237,817),fill="#c3d1d4")
    label(22,831,"轨迹 © Google LLC · CC BY-NC-SA 4.0 · 等比重绘、固定笔宽。产品列为李国夫手写体 46 px · 种子 23。",16)
    paper.save(output,optimize=True)

async def main(a):
    repo=a.repo.resolve(); dest=a.out.resolve(); dest.mkdir(parents=True,exist_ok=True)
    inks=get_inks(dest,a.archive)
    sys.path.insert(0,str(repo/"crates/panache-mcp/tests"))
    from mcp_client import call,isolated_session
    from math_writing_samples import export_image
    os.environ["PANACHE_FONT_DIR"]=str(repo/"assets/font_assets")
    os.environ["PANACHE_MARKDOWN_WORKER"]=str(repo/"app/web/prepare-text-worker.js")
    raw=dest/"exports";raw.mkdir(exist_ok=True)
    proof={"source_archive":"https://storage.googleapis.com/mathwriting_data/mathwriting-2024-excerpt.tgz",
           "source_license":"CC BY-NC-SA 4.0","binary_sha256":sha(a.mcp.read_bytes()),
           "style":STYLE,"paper":PAPER,"records":[]}
    with TemporaryDirectory() as home:
        async with isolated_session(a.mcp.resolve(),Path(home)) as (client,_):
            for slug,title,rows in GROUPS:
                records=[]
                for id,caption in rows:
                    file=inks/(id+".inkml"); im,meta=read_human(file)
                    ims=[im]; record={"id":id,"caption":caption,"metadata":meta,
                                     "inkml_sha256":sha(file.read_bytes()),"exports":{}}
                    for mode in ("neat","loose"):
                        src="$"+meta["normalizedLabel"]+"$"
                        save=await call(client,"save_section",markdown=src,style={**STYLE,"math_writing_style":mode})
                        doc=save.structuredContent["draft_id"]
                        rev=(await call(client,"tune_handwriting",draft_id=doc,expected_revision=1,changes=PAPER)).structuredContent["revision"]
                        page=(await export_image(client,doc,rev)).getchannel("A")
                        x,y,r,b=box=page.getbbox()
                        assert 0<x<r<page.width and 0<y<b<page.height,(id,mode,box)
                        tile=page.crop(box)
                        out=raw/(id+"-"+mode+".png");tile.save(out)
                        record["exports"][mode]={"bounds":box,"image":out.relative_to(dest).as_posix(),"sha256":sha(out.read_bytes())}
                        ims.append(tile)
                    proof["records"].append(record); records.append((caption,meta,ims))
                make_plate(repo,title,records,dest/(slug+".png"))
    (dest/"records.json").write_text(json.dumps(proof,indent=2,ensure_ascii=False)+"\n",encoding="utf8")
if __name__=="__main__":
    p=argparse.ArgumentParser()
    for key in ["repo","mcp","out","archive"]:p.add_argument("--"+key,type=Path,required=key!="archive")
    asyncio.run(main(p.parse_args()))
