"""Render twelve original math examples and a whole notebook page using the local release MCP.
Requires Pillow and mcp 1.x. Run python make_complex.py REPO MCP_EXE OUTPUT.
"""
import argparse
import asyncio
import hashlib
import json
import os
from pathlib import Path
from zipfile import ZipFile
import sys
from tempfile import TemporaryDirectory
from PIL import Image, ImageDraw, ImageFont

# The labels and equations are editorial examples. Each handwriting sample comes from a real ZIP export.
GROUPS = [
    ("analysis", "微积分、级数与根式", [
        ("roots", "短根、根指数与嵌套长根", r"\sqrt{9}=3,\quad\sqrt[3]{1+\sqrt{x^2+y^2}}"),
        ("continued", "连分数的内外两层", r"1+\frac{1}{2+\frac{1}{3}}=\frac{10}{7}"),
        ("geometric", "极限与带上下界的求和", r"\lim_{n\to\infty}\sum_{k=0}^{n}2^{-k}=2"),
        ("laplace", "二阶偏导与拉普拉斯算子", r"\nabla^2 u=\frac{\partial^2 u}{\partial x^2}+\frac{\partial^2 u}{\partial y^2}"),
        ("fourier", "傅里叶积分与复指数", r"G(\omega)=\int_{-\infty}^{\infty}g(t)e^{-i\omega t}\,dt"),
        ("product", "连乘的上下界与分母", r"\prod_{k=1}^{n}\frac{k+1}{k}=n+1"),
    ]),
    ("structures", "矩阵、逻辑与概率", [
        ("rotation", "二维旋转矩阵", r"R(\theta)=\begin{pmatrix}\cos\theta&-\sin\theta\\\sin\theta&\cos\theta\end{pmatrix}"),
        ("cases", "绝对值的分段定义", r"|x|=\begin{cases}-x&x<0\\x&x\geq0\end{cases}"),
        ("sets", "量词、蕴含与差集", r"\forall x\in A,\quad x\notin B\Rightarrow x\in A\setminus B"),
        ("lorentz", "向量箭头、叉乘与加法", r"\vec{F}=q\big(\vec{E}+\vec{v}\times\vec{B}\big)"),
        ("conditional", "条件概率与交集", r"P(A\mid B)=\frac{P(A\cap B)}{P(B)},\quad P(B)>0"),
        ("normal", "正态密度的分母根式与分数指数", r"f(x)=\frac{1}{\sigma\sqrt{2\pi}}e^{-\frac{(x-\mu)^2}{2\sigma^2}},\quad\sigma>0"),
    ]),
]
NOTE = "\n\n".join([
    "统计课　样本的波动",
    r"四次读数　$2,\ 4,\ 4,\ 6$",
    r"样本均值　$\bar{x}=\frac{2+4+4+6}{4}=4$",
    r"离均差平方和　$\sum_{i=1}^{4}(x_i-\bar{x})^2=8$",
    r"样本方差　$s^2=\frac{8}{4-1}=\frac{8}{3}$",
    r"均值标准误的估计　$\frac{s}{\sqrt{4}}=\sqrt{\frac{2}{3}}$",
])
FONT = "李国夫手写体.ttf"
SIZE,SEED=44,23
BASE_CONTROL={"width":1350,"height":465,"left_margin":40,"right_margin":40,"top_margin":34,"bottom_margin":34,"line_spacing":108,"paper":"plain"}
NOTE_CONTROL={"width":730,"height":920,"left_margin":35,"right_margin":35,"top_margin":42,"bottom_margin":40,"line_spacing":96,"paper":"plain"}

def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

async def export_one(client,home,folder,key,markdown,mode):
    from mcp_client import call,open_db
    style={"font":FONT,"font_size":SIZE if key!="notebook" else 36,"seed":SEED,
           "math_writing_style":mode,"transparent_background":True}
    controls=NOTE_CONTROL if key=="notebook" else BASE_CONTROL
    ident=(await call(client,"save_section",markdown=markdown,style=style)).structuredContent["draft_id"]
    rev=(await call(client,"tune_handwriting",draft_id=ident,expected_revision=1,changes=controls)).structuredContent["revision"]
    result=(await call(client,"export_handwriting",draft_id=ident,revision=rev,format="zip")).structuredContent
    assert result["pages"]==1,(key,mode,result["pages"])
    file=folder/f"{key}-{mode}.png"
    with ZipFile(result["path"]) as archive: file.write_bytes(archive.read("0.png"))
    page=Image.open(file).convert("RGBA")
    with open_db(home) as db:
        prepared,=db.execute("SELECT prepared FROM sections WHERE draft=? ORDER BY revision DESC LIMIT 1",[ident]).fetchone()
    assert "\\" not in prepared,prepared
    bbox=page.getchannel("A").getbbox()
    assert bbox[1]>0 and bbox[2]<page.width and bbox[3]<page.height
    return {"bbox":list(bbox),"sha256":digest(file),"prepared":prepared}

def draw_board(path,files,rows,title,fonts):
    col=522; width=col*2
    pairs=[]
    for key,name,_ in rows:
        masks=[Image.open(files/f"{key}-{mode}.png").getchannel("A") for mode in ("neat","loose")]
        masks=[im.crop(im.getbbox()) for im in masks]
        factor=min(1.0,(col-38)/max(im.width for im in masks))
        masks=[im.resize(tuple(round(n*factor) for n in im.size),Image.Resampling.LANCZOS) if factor<1 else im for im in masks]
        pairs.append((name,masks))
    heights=[max(im.height for im in masks)+68 for _,masks in pairs]
    im=Image.new("RGB",(width,137+sum(heights)),"white");d=ImageDraw.Draw(im)
    d.text((20,10),title,font=fonts(30),fill="#203d4a")
    d.text((21,55),"李国夫手写体 · 44 px · 种子 23 · 同一行两列同倍率展示",font=fonts(17),fill="#43626b")
    for j,mode in enumerate(("工整","潦草")):
        d.text((20+j*col,91),mode,font=fonts(22),fill="#284c59")
    y=128
    for (name,masks),height in zip(pairs,heights):
        d.line((18,y,width-18,y),fill="#bccbd1");d.text((20,y+6),name,font=fonts(16),fill="#49707e")
        for j,mask in enumerate(masks):
            im.paste("#1e2021",(21+j*col,y+43+(height-60-mask.height)//2),mask)
        y+=height
    im.save(path,optimize=True)

def draw_note(path,files,fonts):
    modes=("neat","loose")
    pages=[Image.open(files/f"notebook-{m}.png").getchannel("A") for m in modes]
    # Preserve exported page geometry, including the whitespace between lines.
    scale=.74;canvas=Image.new("RGB",(1140,824),"#f0f3f2");d=ImageDraw.Draw(canvas)
    d.text((19,9),"统计课上的一页演算",font=fonts(29),fill="#203d4a")
    d.text((20,50),"两栏各自在一页内导出，整页等比缩放 · 李国夫手写体 36 px · 种子 23",font=fonts(17),fill="#43626b")
    for i,im in enumerate(pages):
        x=20+559*i;y=112
        d.text((x,79),("工整","潦草")[i],font=fonts(20),fill="#284c59")
        im=im.resize(tuple(round(n*scale) for n in im.size),Image.Resampling.LANCZOS)
        d.rectangle((x-1,y-1,x+im.width,y+im.height),fill="#ffffff",outline="#b8c6ca")
        canvas.paste("#252525",(x,y),im)
    canvas.save(path,optimize=True)

async def main(args):
    root,binary,out=args.root.resolve(),args.binary.resolve(),args.output.resolve()
    os.environ["PANACHE_FONT_DIR"]=str(root/"assets/font_assets");worker=root/"app/web/prepare-text-worker.js"
    os.environ["PANACHE_MARKDOWN_WORKER"]=str(worker);sys.path.insert(0,str(root/"crates/panache-mcp/tests"))
    from mcp_client import isolated_session
    files=out/"exports";files.mkdir(parents=True,exist_ok=True)
    manifest={"mcp_sha256":digest(binary),"worker_sha256":digest(worker),"font":FONT,"font_sha256":digest(root/"assets/font_assets"/FONT),
              "size":SIZE,"note_size":36,"seed":SEED,"mode_pair":["neat","loose"],"other_style_fields":"defaults",
              "formula_page_controls":BASE_CONTROL,"notebook_page_controls":NOTE_CONTROL,"cases":{}}
    with TemporaryDirectory() as tmp:
        home=Path(tmp)
        async with isolated_session(binary,home) as (client,_):
            examples=[(key,name,"$"+tex+"$") for _,_,rows in GROUPS for key,name,tex in rows]+[("notebook","统计课上的一页演算",NOTE)]
            for key,name,markdown in examples:
                record={"label":name,"markdown":markdown}
                for m in ("neat","loose"):
                    record[m]=await export_one(client,home,files,key,markdown,m)
                assert record['neat']['prepared']==record['loose']['prepared']
                manifest["cases"][key]=record
                print(key,record['loose']['prepared'],flush=True)
    (out/"manifest.json").write_text(json.dumps(manifest,ensure_ascii=False,indent=2)+"\n",encoding="utf-8")
    fonts=lambda n: ImageFont.truetype(str(root/"assets/font_assets/霞鹜文楷.ttf"),n)
    for key,title,rows in GROUPS:draw_board(out/(key+".png"),files,rows,title,fonts)
    draw_note(out/"notebook.png",files,fonts)

if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    for arg in ("root","binary","output"):parser.add_argument(arg,type=Path)
    asyncio.run(main(parser.parse_args()))
