"""Render the original cropped problems and five consecutive signs with the real MCP.
    python original_modes.py <repo> <mcp-binary> <worker> <out>
"""
import asyncio
import hashlib
import json
import os
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

from PIL import Image, ImageDraw, ImageFont

import argparse
args = argparse.ArgumentParser()
for key in ('repo','binary','worker','out'):
    args.add_argument(key,type=Path)
args.add_argument('--font',default='李国夫手写体.ttf')
args.add_argument('--size',default=46,type=int)
args.add_argument('--seed',default=23,type=int)
opts=args.parse_args()
repo,binary,worker,out=[getattr(opts,k).resolve() for k in ('repo','binary','worker','out')]
sys.path.insert(0, str(repo / "crates/panache-mcp/tests"))
from math_writing_samples import export_image
from mcp_client import isolated_session, call

FONT, SIZE, SEED = opts.font, opts.size, opts.seed
rolle = [
    r"$f(a)=f(b)\Rightarrow\exists c\in(a,b)$",
    r"$\exists\xi\in(a,c),\quad f'(\xi)$",
    r"$\exists\xi\in(c,b),\quad f'(\xi)$",
]
radical = r"$\frac{dx}{\sqrt{1-\frac{1}{2}\sin^2{x}}}$"
sigma = r"$\Sigma(x)=1-\frac{1}{2}\sin^2{x},\quad \frac{dx}{\sqrt{\Sigma(x)}}$"
sum_check = r"$\Sigma\quad\sum_{k=1}^{n}k$"
rows = {
    "rolle": "\n\n".join(rolle),
    "radical": radical,
    "sigma": sigma,
    "sum-check": sum_check,
    "exists-five": "　".join(["∃"] * 5),
    "sigma-five": "　".join(["Σ"] * 5),
    "xi-five": "　".join(["ξ"] * 5),
    "root-five": "$" + r"\quad ".join([r"\sqrt{x}"] * 5) + "$",
    "pair-five": "$" + r"\quad ".join([r"\exists\xi"] * 5) + "$",
    "fraction-five": "$" + r"\quad ".join([radical[1:-1]] * 5) + "$",
}
PAPER = {"width":1450,"height":600,"left_margin":46,"right_margin":32,
         "top_margin":35,"bottom_margin":30,"line_spacing":95,"paper":"plain"}

def font(size):
    return ImageFont.truetype(str(repo/"assets/font_assets/霞鹜文楷.ttf"),size)

async def run():
    os.environ["PANACHE_FONT_DIR"] = str(repo/"assets/font_assets")
    os.environ["PANACHE_MARKDOWN_WORKER"] = str(worker)
    out.mkdir(parents=True,exist_ok=True)
    manifest = {"font":FONT,"size":SIZE,"seed":SEED,"source":rows,"paper":PAPER,
                "natural_variation":"all product defaults","masks":{}}
    for mode in ["neat","loose"]:
        with TemporaryDirectory() as temp:
            async with isolated_session(binary,Path(temp)) as (client,_):
                for slug,src in rows.items():
                    saved = await call(client,"save_section",markdown=src,style={
                        "font":FONT,"font_size":SIZE,"seed":SEED,
                        "math_writing_style":mode,"transparent_background":True})
                    draft = saved.structuredContent["draft_id"]
                    tuned = await call(client,"tune_handwriting",draft_id=draft,
                                       expected_revision=1,changes=PAPER)
                    page = await export_image(client,draft,tuned.structuredContent["revision"])
                    box = page.getchannel("A").getbbox()
                    ink = page.crop(box)
                    assert ink.width > 8 and ink.height > 10, slug
                    target = out/f"{slug}-{mode}.png"
                    ink.save(target)
                    manifest["masks"][target.name] = {"bbox":box,"sha256":hashlib.sha256(target.read_bytes()).hexdigest()}
                    print(target.name,ink.size,flush=True)
    (out/"original-modes.json").write_text(json.dumps(manifest,ensure_ascii=False,indent=2)+"\n",encoding="utf8")
    for slug,group_names in [("contexts",["rolle","radical","sigma"]),("five",["exists-five","sigma-five","xi-five","root-five"]),("in-place",["pair-five","fraction-five"])]:
        labels = {"rolle":"罗尔定理 · 依截图可见部分重排，行末截断处省略",
                  "radical":"分母内的根号 · 原图中央的完整分式",
                  "sigma":"大写 Σ · 将第二图根号内的量记作 Σ(x)","pair-five":"∃ξ · 五组连续写入同一行","fraction-five":"原题分式 · 五次连续写入同一行"}
        ink = {(g,m):Image.open(out/f"{g}-{m}.png").convert("RGBA") for g in group_names for m in ["neat","loose"]}
        if slug == "in-place":
            width=max(770, max(im.width for im in ink.values())+64)
            height=100+sum(86+sum(ink[g,m].height+38 for m in ["neat","loose"]) for g in group_names)
        else:
            col=max(275,max(im.width for im in ink.values())+36)
            width=col*2+36
            height=104+sum(max(ink[g,"neat"].height,ink[g,"loose"].height)+62 for g in group_names)
        sheet=Image.new("RGB",(width,height),"white");draw=ImageDraw.Draw(sheet)
        title={"contexts":"同一题，两种写法","five":"一行连写五次","in-place":"放进算式，连续写五遍"}[slug]
        draw.text((18,8),title,font=font(26),fill="#253743")
        draw.text((18,43),f"{Path(FONT).stem} · {SIZE} px · 种子 {SEED} · 保留默认笔迹扰动",font=font(16),fill="#48636c")
        y=77
        if slug!="in-place":
            for j,m in enumerate(["工整","潦草"]):draw.text((18+j*col,y),m,font=font(18),fill="#36555e")
            y+=32
        for g in group_names:
            label=labels.get(g,{"exists-five":"∃  存在","sigma-five":"Σ  大写西格玛","xi-five":"ξ  小写克西","root-five":"√x  同长根式"}.get(g,""))
            draw.line((18,y,width-18,y),fill="#c3ced0");draw.text((18,y+5),label,font=font(15),fill="#526c74")
            y+=32
            for i,m in enumerate(["neat","loose"]):
                im=ink[g,m]
                if slug=="in-place":
                    draw.text((18,y),("工整","潦草")[i],font=font(16),fill="#36555e");y+=24
                    sheet.paste(im,(20,y),im);y+=im.height+14
                else:
                    sheet.paste(im,(18+col*i,y),im)
            if slug!="in-place":
                y+=max(ink[g,"neat"].height,ink[g,"loose"].height)
            y+=20
        sheet.crop((0,0,width,min(height,y+8))).save(out/f"{slug}.png")
asyncio.run(run())
