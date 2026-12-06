"""Run from the Panache source tree with the two MCP binaries and the previous gallery's make_complex.py."""
import argparse
import asyncio
from hashlib import sha256
import importlib.util
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from PIL import Image, ImageChops, ImageDraw, ImageFont

TOP = Path(__file__).resolve().parent
SIZES = {"li44": ("李国夫手写体.ttf", 44, 23), "qing22": ("青叶手写体.ttf", 22, 71)}
FIVE = lambda tex: r"\quad ".join([tex] * 5)
EXTRA = [
    ("original", "原题分式 · 上方是分数线，下方是根号封顶", r"\frac{dx}{\sqrt{1-\frac{1}{2}\sin^2{x}}}"),
    ("integral", "定积分里的回钩与主干", r"\int_0^1 f(x)\,dx"),
    ("greek", "希腊字母的开放笔画与封闭小圈", r"\xi,\ \sigma,\ \gamma,\ \theta,\ \omega"),
    ("root5", "√x · 同一行五次", FIVE(r"\sqrt{x}")),
    ("frac5", "含长横的分式 · 同一行五次", FIVE(r"\frac{x+y}{2}")),
    ("int5", "∫ · 同一行五次", FIVE(r"\int")),
    ("xi5", "ξ · 同一行五次", FIVE(r"\xi")),
    ("sigma5", "Σ · 同一行五次", FIVE(r"\Sigma")),
    ("omega5", "ω · 同一行五次", FIVE(r"\omega")),
]
THEME = {"text": "#203d4a", "muted": "#43626b", "line": "#b8c8cc"}

def write_json(path,obj):
    path.write_text(json.dumps(obj, ensure_ascii=False, indent=2)+"\n",encoding="utf-8")

def load_source(path):
    spec = importlib.util.spec_from_file_location("make_complex", path)
    helper = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(helper)
    return helper

async def export(args, helper):
    root = args.repo.resolve()
    worker = root/"app/web/prepare-text-worker.js"
    os.environ.update(PANACHE_FONT_DIR=str(root/"assets/font_assets"), PANACHE_MARKDOWN_WORKER=str(worker))
    sys.path.insert(0,str(root/"crates/panache-mcp/tests"))
    from mcp_client import isolated_session
    binary = args.binary.resolve()
    out = args.out.resolve()/args.version
    out.mkdir(parents=True,exist_ok=True)
    manifests = {"version":args.version, "mcp_sha256":helper.digest(binary),"worker_sha256":helper.digest(worker),
                 "style_defaults":"untouched except font, font_size, seed, math_writing_style, transparent_background",
                 "controls":helper.BASE_CONTROL,"exports":{}}
    with TemporaryDirectory() as tmp:
        home=Path(tmp)
        async with isolated_session(binary,home) as (client,_):
            for setting,(font,size,seed) in SIZES.items():
                helper.FONT,helper.SIZE,helper.SEED = font,size,seed
                rows=(helper.GROUPS[0][2] if setting=="li44" else []) + EXTRA
                folder=out/setting
                folder.mkdir(exist_ok=True)
                conf={"font":font,"font_sha256":helper.digest(root/"assets/font_assets"/font),"size":size,"seed":seed,"rows":{}}
                for key,title,tex in rows:
                    record={"title":title,"markdown":"$"+tex+"$"}
                    for mode in ("neat","loose"):
                        record[mode]=await helper.export_one(client,home,folder,key,record["markdown"],mode)
                    assert record["neat"]["prepared"]==record["loose"]["prepared"]
                    conf["rows"][key]=record
                manifests["exports"][setting]=conf
    write_json(out/"manifest.json",manifests)

def alpha(out,v,setting,key,mode="loose"):
    return Image.open(out/v/setting/(key+"-"+mode+".png")).getchannel("A")

def plates(args,helper):
    root,out=args.repo.resolve(),args.out.resolve()
    def font(n):
        return ImageFont.truetype(str(root/"assets/font_assets/霞鹜文楷.ttf"),n)
    def pair(setting,key,variants):
        masks=[alpha(out,v,setting,key,mode) for v,mode in variants]
        box=masks[0].getbbox()
        b=masks[1].getbbox()
        union=(min(box[0],b[0])-2,min(box[1],b[1])-2,max(box[2],b[2])+2,max(box[3],b[3])+2)
        return [a.crop(union) for a in masks]
    def board(filename,title,subtitle,rows,*,variants=(("before","loose"),("after","loose")),headers=("上版潦草","本版潦草")):
        # Raster crops share one coordinate frame. Integer zoom repeats actual pixels.
        col=555
        width=2*col
        lines=[]
        for setting,key,label,factor in rows:
            aa=pair(setting,key,variants)
            assert aa[0].width*factor<col-30,(key,factor,aa[0].size)
            aa=[a.resize((a.width*factor,a.height*factor),Image.Resampling.NEAREST) for a in aa]
            lines.append((label,aa))
        height=137+sum(65+max(a.height for a in aa) for _,aa in lines)
        page=Image.new("RGB",(width,height),"white")
        dr=ImageDraw.Draw(page)
        dr.text((20,10),title,font=font(30),fill=THEME["text"])
        dr.text((20,54),subtitle,font=font(17),fill=THEME["muted"])
        for i,s in enumerate(headers):
            dr.text((20+i*col,91),s,font=font(22),fill=THEME["text"])
        y=129
        for label,aa in lines:
            dr.line((20,y,width-20,y),fill=THEME["line"])
            dr.text((20,y+5),label,font=font(16),fill=THEME["muted"])
            for i,a in enumerate(aa):
                page.paste("#1e2021",(20+col*i,y+40),a)
            y+=65+max(a.height for a in aa)
        page.save(out/filename,optimize=True)
    board("analysis.png","微积分、级数与根式","李国夫手写体 · 44 px · 种子 23 · 同一题、两次独立导出 · 原字号",
          [("li44",key,title,1) for key,title,_ in helper.GROUPS[0][2]])
    board("analysis-modes.png","微积分、级数与根式 · 本版两种笔形","李国夫手写体 · 44 px · 种子 23 · 同稿参数 · 原字号",
          [("li44",key,title,1) for key,title,_ in helper.GROUPS[0][2]],
          variants=(("after","neat"),("after","loose")),headers=("本版工整","本版潦草"))
    for setting,short in (("li44","李国夫手写体 · 44 px · 种子 23"),("qing22","青叶手写体 · 22 px · 种子 71")):
        rows=[]
        for key,title,_ in EXTRA[:3]:
            rows.append((setting,key,title+" · 原字号",1))
            rows.append((setting,key,title+" · 逐像素放大 2×",2))
        board("detail-"+setting+".png","从整式看笔触，再放大看起收",short+" · 两栏共用裁切框和倍率",rows)
        board("five-"+setting+".png","同一符号连续写五次",short+" · 原字号 · 每行五次均来自同一稿",[(setting,key,title,1) for key,title,_ in EXTRA[3:]])
    names=("before","after")
    mans=[json.loads((out/n/"manifest.json").read_text("utf-8")) for n in names]
    summary={}
    for st in SIZES:
        records=mans[0]["exports"][st]["rows"]
        change={}
        for key,a in records.items():
            b=mans[1]["exports"][st]["rows"][key]
            assert a["neat"]["prepared"]==b["neat"]["prepared"]==a["loose"]["prepared"]==b["loose"]["prepared"]
            assert a["neat"]["sha256"]==b["neat"]["sha256"],(st,key,"neat changed")
            masks=[alpha(out,n,st,key) for n in names]
            diff=ImageChops.difference(*masks)
            change[key]={"neat_png_identical":True,"loose_changed_pixels":sum(diff.histogram()[1:])}
        summary[st]=change
    write_json(out/"comparison.json",summary)
if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("stage",choices=["before","after","plates"])
    p.add_argument("--repo",type=Path,required=True)
    p.add_argument("--source",type=Path,required=True,help="Previous gallery's complex/make_complex.py")
    p.add_argument("--binary",type=Path,help="MCP binary for the selected edition")
    p.add_argument("--out",type=Path,default=TOP)
    args=p.parse_args()
    source=load_source(args.source)
    if args.stage=="plates":
        plates(args,source)
    else:
        args.version=args.stage
        asyncio.run(export(args,source))
