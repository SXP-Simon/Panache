"""Export a single page per case, and assemble the acceptance plates from the archived PNGs."""
import argparse
import asyncio
from hashlib import sha256
import importlib.util
from io import BytesIO
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from zipfile import ZipFile, ZIP_DEFLATED
import xml.etree.ElementTree as ET
from PIL import Image, ImageDraw, ImageFont,ImageChops

TOP=Path(__file__).resolve().parent
FIVE=lambda s: r"\quad ".join([s]*5)
CASES={
    "short":("参考图一 · 两个不同高度的根号",r"\frac{s}{\sqrt{4}}=\sqrt{\frac{2}{3}}"),
    "five":("√x · 同一行连续写五个根号",FIVE(r"\sqrt{x}")),
    "original":("原分式 · 外分数线、长根顶和内分数",r"\frac{dx}{\sqrt{1-\frac{1}{2}\sin^2{x}}}"),
    "nested":("带指数的嵌套根式",r"\sqrt[3]{1+\sqrt{x^2+y^2}}"),
    "fourier":("傅里叶积分",r"G(\omega)=\int_{-\infty}^{\infty}g(t)e^{-i\omega t}\,dt"),
    "bars":("长分数线 · 同一行三次独立落笔",r"\quad ".join([r"\frac{x_1+x_2+x_3+x_4}{n}"]*3)),
    "int5":("∫ · 同一行连续写五次",FIVE(r"\int")),
}
GREEK={"xi":"ξ", "zeta":"ζ","nu":"ν","sigma":"σ"}
for key,c in GREEK.items():CASES[key]=(f"{c} · 同一行连续写五次",FIVE("\\"+key))
SETS={"li44":("李国夫手写体.ttf",44,23),"qing22":("青叶手写体.ttf",22,71)}

def write(path,obj):path.write_text(json.dumps(obj,ensure_ascii=False,indent=2)+"\n","utf-8")
def module(path):
    spec=importlib.util.spec_from_file_location("complex",path)
    m=importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m

async def export(args):
    version=args.stage
    repo=args.repo.resolve()
    helper=module(args.helper)
    worker=repo/"app/web/prepare-text-worker.js"
    os.environ.update(PANACHE_FONT_DIR=str(repo/"assets/font_assets"),PANACHE_MARKDOWN_WORKER=str(worker))
    sys.path.insert(0,str(repo/"crates/panache-mcp/tests"))
    from mcp_client import isolated_session
    binary=args.binary.resolve()
    manifest={"mcp_sha256":helper.digest(binary),"worker_sha256":helper.digest(worker),"controls":helper.BASE_CONTROL,"settings":{}}
    with TemporaryDirectory() as tmp,ZipFile(TOP/(version+"-pages.zip"),"w",compression=ZIP_DEFLATED,compresslevel=4) as pages:
        temp=Path(tmp);home=temp/"session";home.mkdir()
        async with isolated_session(binary,home) as (client,_):
            for setting,(font,size,seed) in SETS.items():
                helper.FONT,helper.SIZE,helper.SEED=font,size,seed
                folder=temp/setting;folder.mkdir()
                conf={"font":font,"font_size":size,"seed":seed,"font_sha256":helper.digest(repo/"assets/font_assets"/font),"cases":{}}
                for key,(label,tex) in CASES.items():
                    row={"label":label,"markdown":"$"+tex+"$"}
                    for mode in ("neat","loose"):
                        row[mode]=await helper.export_one(client,home,folder,key,row["markdown"],mode)
                        p=folder/(key+"-"+mode+".png")
                        pages.write(p,setting+"/"+p.name)
                    assert row["loose"]["prepared"]==row["neat"]["prepared"]
                    conf["cases"][key]=row
                manifest["settings"][setting]=conf
    write(TOP/(version+"-manifest.json"),manifest)

class Plates:
    def __init__(self,repo):
        self.face=str(repo/"assets/font_assets/霞鹜文楷.ttf")
        self.pages={}
        for v in ("before","after"):
            with ZipFile(TOP/(v+"-pages.zip")) as archive:
                for name in archive.namelist():
                    setting,file=name.split("/")
                    key,mode=Path(file).stem.split("-")
                    self.pages[v,setting,key,mode]=Image.open(BytesIO(archive.read(name))).getchannel("A")
    def label(self,dr,xy,text,n=17,color="#284954"):
        dr.text(xy,text,font=ImageFont.truetype(self.face,n),fill=color)
    def title(self,canvas,title,sub):
        d=ImageDraw.Draw(canvas);self.label(d,(20,9),title,29);self.label(d,(22,52),sub,17)
        return d
    def pair(self,setting,key,versions):
        ims=[self.pages[v,setting,key,m] for v,m in versions]
        bb=[im.getbbox() for im in ims]
        box=min(x[0] for x in bb)-2,min(x[1] for x in bb)-2,max(x[2] for x in bb)+2,max(x[3] for x in bb)+2
        return [im.crop(box) for im in ims]
    def board(self,file,title,sub,setting,rows,vs,cols):
        pairs=[(label,self.pair(setting,key,vs[i] if isinstance(vs,dict) else vs),scale) for i,(key,label,scale) in enumerate(rows)]
        col=max(420,max(im.width*k+48 for _,ims,k in pairs for im in ims))
        h=136+sum(60+max(im.height*k for im in ims) for _,ims,k in pairs)
        page=Image.new("RGB",(col*2,h),"white");d=self.title(page,title,sub)
        for i,text in enumerate(cols):self.label(d,(22+i*col,91),text,22)
        y=130
        for label,ims,k in pairs:
            d.line((20,y,page.width-20,y),fill="#bccbd1");self.label(d,(20,y+4),label,16)
            for j,im in enumerate(ims):
                if k!=1:im=im.resize((im.width*k,im.height*k),Image.Resampling.NEAREST)
                page.paste("#202122",(21+j*col,y+36),im)
            y+=60+max(im.height*k for im in ims)
        page.save(TOP/file,optimize=True)
    def sources(self):
        page=Image.new("RGB",(1000,630),"white");d=self.title(page,"从参考图看根号的三个转折","用户提供的三张局部 · 保留原图色调和方向 · 第一张附同式两种产品稿")
        for i,(file,cap,note,size) in enumerate([
            ("short","图一 · 分式里的两枚根号","小根号和高根号均可见",(220,150)),
            ("vertical","图二 · 近直立上杆","短脚接近直立的上杆",(150,155)),
            ("slanted","图三 · 倾斜上杆","短脚接斜杆，根顶较平",(202,155)),
        ]):
            x=22+i*329;self.label(d,(x,101),cap,19)
            im=Image.open(TOP/"references"/(file+".png")).convert("RGB")
            im=im.resize((round(im.width*min(size[0]/im.width,size[1]/im.height)),round(im.height*min(size[0]/im.width,size[1]/im.height))),Image.Resampling.NEAREST)
            page.paste(im,(x,143));self.label(d,(x,320),note,16)
        d.line((20,366,980,366),fill="#bccbd1")
        self.label(d,(20,378),"图一按 s/√4 = √(2/3) 释读；图小，字形结合先前的统计课同式核对。下面为本版实际导出。",17)
        ims=self.pair("li44","short",[("after","neat"),("after","loose")])
        for i,(im,head) in enumerate(zip(ims,["本版工整","本版潦草"])):
            x=23+i*482;self.label(d,(x,423),head,20)
            page.paste("#202122",(x,466),im.resize((im.width*2,im.height*2),Image.Resampling.NEAREST))
        page.save(TOP/"reference.png",optimize=True)
    def greek(self):
        records=json.loads((TOP/"references/mathwriting.json").read_text("utf-8"))["records"]
        page=Image.new("RGB",(1030,1120),"white")
        d=self.title(page,"ξ、ζ、ν、σ：真人独立字形与同稿五连写","真人笔迹据 MathWriting 坐标等高重绘 · 产品为李国夫 44 px / 种子 23，保留原字号")
        for i,(key,c) in enumerate(GREEK.items()):
            y=93+i*240;d.line((20,y,1010,y),fill="#bccbd1")
            self.label(d,(20,y+7),c+" · 真人单字",20)
            for j,r in enumerate(v for v in records if v["letter"]==c):
                nodes=ET.parse(TOP/"references"/(r["id"]+".inkml")).findall("{*}trace")
                traces=[[tuple(map(float,p.split()))[:2] for p in tr.text.split(",")] for tr in nodes]
                xs,ys=zip(*(p for tr in traces for p in tr));scale=52*3/(max(ys)-min(ys))
                im=Image.new("L",(round((max(xs)-min(xs))*scale)+15,174));pen=ImageDraw.Draw(im)
                for tr in traces:
                    pts=[((x-min(xs))*scale+7,(v-min(ys))*scale+7) for x,v in tr]
                    pen.line(pts,fill=255,width=8,joint="curve")
                    for a,b in (pts[0],pts[-1]):pen.ellipse((a-4,b-4,a+4,b+4),fill=255)
                im=im.resize((round(im.width/3),round(im.height/3)),Image.Resampling.LANCZOS)
                page.paste("#202122",(23+j*74,y+66),im)
            for j,m in enumerate(("neat","loose")):
                xx=300+j*365
                self.label(d,(xx,y+7),("工整" if m=="neat" else "潦草")+" · 同稿五次",20)
                ims=self.pair("li44",key,[("before",m),("after",m)])
                for h,im in enumerate(ims):
                    self.label(d,(xx,y+54+h*80),("上版","本版")[h],16)
                    page.paste("#202122",(xx+45,y+50+h*80),im)
        self.label(d,(21,1068),"真人记录各自独立，未给出可跨样本识别的作者。© Google LLC 与 MathWriting 贡献者，CC BY-NC-SA 4.0。",16)
        page.save(TOP/"greek-human.png",optimize=True)

def plates(args):
    p=Plates(args.repo.resolve())
    old=("before","loose");new=("after","loose");neat=("after","neat")
    blind_keys=["short","original","bars","fourier","xi","zeta"]
    # Randomize presentation once, then archive the answer key separately.
    import random
    seq=[False]*3+[True]*3
    random.Random(812).shuffle(seq)
    vs={i:([new,old] if flip else [old,new]) for i,flip in enumerate(seq)}
    write(TOP/"blind-key.json",{k:("A" if f else "B") for k,f in zip(blind_keys,seq)})
    p.board("blind.png","原字号盲看 · 哪栏的落笔更自然？","两栏为同一稿设置的前后两版潦草 · 每行单独换位 · 李国夫 44 px / 种子 23","li44",[(k,CASES[k][0],1) for k in blind_keys],vs,["A","B"])
    for setting,(font,size,seed) in SETS.items():
        note=f"{font[:-4]} · {size} px · 种子 {seed} · 同一行同倍率"
        rows=[(k,CASES[k][0],1) for k in ("short","five","original","nested","fourier","bars","int5")]
        p.board(f"loose-{setting}.png","从短根、长根看到分数线和积分",note,setting,rows,[old,new],["上版潦草","本版潦草"])
        p.board(f"modes-{setting}.png","同题两种笔形",note,setting,rows,[neat,new],["本版工整","本版潦草"])
        p.board(f"neat-{setting}.png","工整根号的上杆与封顶",note,setting,rows[:4],[("before","neat"),neat],["上版工整","本版工整"])
    p.board("junction-detail.png","短等式、长分母和嵌套根中的转折","同一张 44 px 原稿，两列使用相同的取样框 · 原始像素放大 2×","li44",[(k,CASES[k][0],2) for k in ("short","original","nested")],[old,new],["上版潦草","本版潦草"])
    p.sources()
    p.greek()
    change={}
    for s in SETS:
        change[s]={}
        for k in CASES:
            change[s][k]={}
            for m in ("neat","loose"):
                a=p.pages["before",s,k,m];b=p.pages["after",s,k,m]
                change[s][k][m]=sum(ImageChops.difference(a,b).histogram()[1:])
    write(TOP/"changed-pixels.json",change)
if __name__=="__main__":
    q=argparse.ArgumentParser(description=__doc__)
    q.add_argument("stage",choices=["before","after","plates"])
    q.add_argument("--repo",type=Path,required=True)
    q.add_argument("--helper",type=Path,help="complex/make_complex.py from the linked original gallery")
    q.add_argument("--binary",type=Path)
    args=q.parse_args()
    if args.stage=="plates":plates(args)
    else:asyncio.run(export(args))
