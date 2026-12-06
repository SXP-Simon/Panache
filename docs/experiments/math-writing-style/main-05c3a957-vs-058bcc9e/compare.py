"""Render main, neat and loose through separate MCP drafts and retain original ZIP pages."""
import argparse
import asyncio
import hashlib
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from zipfile import ZipFile

from PIL import Image, ImageDraw, ImageFont

ORIGINAL = "\n\n".join([
    r"$f(a)=f(b)\Rightarrow\exists c\in(a,b)$",
    r"$\exists\xi\in(a,c),\quad f'(\xi)$",
    r"$\exists\xi\in(c,b),\quad f'(\xi)$",
])
FRACTION = r"$\frac{dx}{\sqrt{1-\frac{1}{2}\sin^2{x}}}$"
NOTE = "\n\n".join([
    "统计课　样本的波动",
    r"四次读数　$2,\ 4,\ 4,\ 6$",
    r"样本均值　$\bar{x}=\frac{2+4+4+6}{4}=4$",
    r"离均差平方和　$\sum_{i=1}^{4}(x_i-\bar{x})^2=8$",
    r"样本方差　$s^2=\frac{8}{4-1}=\frac{8}{3}$",
    r"均值标准误的估计　$\frac{s}{\sqrt{4}}=\sqrt{\frac{2}{3}}$",
])
LABELS = ("main · 05c3a957", "本 PR · 工整", "本 PR · 潦草")
COLS = ("main", "neat", "loose")
FONT = "李国夫手写体.ttf"
SEED = 23
BASE = {"width":1450, "height":600, "left_margin":46, "right_margin":32,
        "top_margin":35, "bottom_margin":30, "line_spacing":95, "paper":"plain"}
PAPER = {"width":730, "height":920, "left_margin":35, "right_margin":35,
         "top_margin":42, "bottom_margin":40, "line_spacing":96, "paper":"plain"}
CASES = {
    "rolle": ("第一题 · 罗尔定理片段", ORIGINAL, 46, BASE),
    "radical": ("第二题 · 外分数线、根顶与内分数", FRACTION, 46, BASE),
    "notebook": ("一页统计演算", NOTE, 36, PAPER),
}

def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def compose_problems(out, fonts, images):
    rows = []
    for key in ("rolle", "radical"):
        masks = [images[key,c].getchannel('A') for c in COLS]
        boxes = [m.getbbox() for m in masks]
        # Use the same source coordinates for all columns of a row.
        common = (min(b[0] for b in boxes), min(b[1] for b in boxes),
                  max(b[2] for b in boxes), max(b[3] for b in boxes))
        rows.append((CASES[key][0], [m.crop(common) for m in masks]))
    col = max(352, max(row[1][0].width for row in rows) + 28)
    board = Image.new("RGB", (col*3+12, 200+sum(row[1][0].height for row in rows)), "white")
    draw = ImageDraw.Draw(board)
    draw.text((14,9),"最初两题 · main 与本 PR 两种笔形",font=fonts(29),fill="#203d4a")
    draw.text((15,47),"李国夫手写体 · 46 px · 种子 23 · 公式墨迹以原始像素显示",font=fonts(17),fill="#43626b")
    for i,label in enumerate(LABELS):
        draw.text((15+i*col,78),label,font=fonts(22),fill="#254e62")
    y = 111
    for title,masks in rows:
        draw.line((14,y,board.width-14,y),fill="#bccbd1")
        draw.text((15,y+5),title,font=fonts(17),fill="#43626b")
        for i,mask in enumerate(masks):
            board.paste("#202426",(15+i*col,y+34),mask)
        y += 38 + masks[0].height
    board.crop((0,0,board.width,min(board.height,y+8))).save(out/'original-main-neat-loose.png',optimize=True)

def compose_notebook(out, fonts, images):
    width,height = 398, 502
    col = width + 12
    board = Image.new("RGB",(col*3+16,height+140),"#f0f3f2")
    draw = ImageDraw.Draw(board)
    draw.text((16,10),"一页统计演算 · 从均值写到标准误",font=fonts(29),fill="#203d4a")
    draw.text((17,49),"李国夫手写体 · 36 px · 种子 23 · 三栏保留整页位置和留白",font=fonts(17),fill="#43626b")
    for i,(code,label) in enumerate(zip(COLS,LABELS)):
        x=14+i*col
        draw.text((x,80),label,font=fonts(21),fill="#254e62")
        draw.rectangle((x-1,115,x+width,116+height),fill="white",outline="#b8c6ca")
        mask=images["notebook",code].getchannel('A').resize((width,height),Image.Resampling.LANCZOS)
        board.paste("#262626",(x,116),mask)
    board.save(out/'notebook-main-neat-loose.png',optimize=True)

async def main(args):
    repo, out = args.repo.resolve(), args.out.resolve()
    worker = repo/'app/web/prepare-text-worker.js'
    os.environ.update(PANACHE_MARKDOWN_WORKER=str(worker), PANACHE_FONT_DIR=str(repo/'assets/font_assets'))
    sys.path.insert(0,str(repo/'crates/panache-mcp/tests'))
    from mcp_client import call, isolated_session, open_db
    pages=out/'pages'
    pages.mkdir(parents=True,exist_ok=True)
    binaries={"main":args.main.resolve(),"neat":args.head.resolve(),"loose":args.head.resolve()}
    manifest = {"commits":{"main":"05c3a957e93864c72fe1674b468b1f3508c1622e",
                           "pr":"058bcc9eb1d7a7fa3bcc34967244b7d27032deff"},
                "binaries_sha256":{c:digest(b) for c,b in binaries.items()},
                "font":FONT,"font_sha256":digest(repo/'assets/font_assets'/FONT),
                "worker_sha256":digest(worker),"seed":SEED,"cases":{}}
    images={}
    for col,binary in binaries.items():
        with TemporaryDirectory() as tmp:
            home=Path(tmp)
            async with isolated_session(binary,home) as (client,_):
                for key,(label,markdown,size,paper) in CASES.items():
                    case=manifest['cases'].setdefault(key,{"markdown":markdown,"size":size,"paper":paper,"outputs":{}})
                    style={"font":FONT,"font_size":size,"seed":SEED,"transparent_background":True}
                    if col!="main":
                        style["math_writing_style"]=col
                    saved=(await call(client,"save_section",markdown=markdown,style=style)).structuredContent
                    ident=saved['draft_id']
                    rev=(await call(client,"tune_handwriting",draft_id=ident,expected_revision=1,changes=paper)).structuredContent['revision']
                    export=(await call(client,"export_handwriting",draft_id=ident,revision=rev,format="zip")).structuredContent
                    assert export["pages"]==1,(key,col,export["pages"])
                    target=pages/f'{key}-{col}.png'
                    with ZipFile(export['path']) as z:
                        target.write_bytes(z.read("0.png"))
                    with open_db(home) as db:
                        prepared,=db.execute("SELECT prepared FROM sections WHERE draft=? ORDER BY revision DESC LIMIT 1",[ident]).fetchone()
                    assert "\\" not in prepared,prepared
                    page=Image.open(target).convert("RGBA")
                    bounds=page.getchannel('A').getbbox()
                    assert bounds and 0<bounds[0]<bounds[2]<page.width and 0<bounds[1]<bounds[3]<page.height,(key,col,bounds)
                    images[key,col]=page
                    case['outputs'][col]={"path":str(target.relative_to(out).as_posix()),"sha256":digest(target),
                                           "prepared":prepared,"bbox":list(bounds),"canvas":list(page.size)}
    for key,case in manifest['cases'].items():
        outputs=case["outputs"]
        assert len(set(v["prepared"] for v in outputs.values()))==1,outputs
        assert len(set(tuple(v["canvas"]) for v in outputs.values()))==1,outputs
        case["main_vs_neat_identical_rgba"]=images[key,"main"].tobytes()==images[key,"neat"].tobytes()
        case["main_vs_loose_identical_rgba"]=images[key,"main"].tobytes()==images[key,"loose"].tobytes()
    fonts=lambda size: ImageFont.truetype(str(repo/'assets/font_assets/霞鹜文楷.ttf'),size)
    compose_problems(out,fonts,images)
    compose_notebook(out,fonts,images)
    (out/'manifest.json').write_text(json.dumps(manifest,ensure_ascii=False,indent=2)+'\n',encoding="utf8")
    for key,case in manifest["cases"].items():
        print(key,case["main_vs_neat_identical_rgba"],case["main_vs_loose_identical_rgba"])

if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    for key in ("repo","main","head","out"):
        parser.add_argument("--"+key,type=Path,required=True)
    asyncio.run(main(parser.parse_args()))
