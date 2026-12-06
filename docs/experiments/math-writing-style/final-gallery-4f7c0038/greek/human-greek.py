"""Draw the 18 Greek symbol records in Google's MathWriting excerpt against the two Panache exports."""
import argparse
import hashlib
import json
from pathlib import Path
import tarfile
import xml.etree.ElementTree as ET
from PIL import Image,ImageDraw,ImageFont

SYMBOLS={"gamma":"γ","epsilon":"ε","zeta":"ζ","theta":"θ","nu":"ν","xi":"ξ","sigma":"σ",
         "upsilon":"υ","phi":"φ","psi":"ψ","Theta":"Θ","Psi":"Ψ"}

def input_records(out,archive):
    dest=out/"inks";dest.mkdir(exist_ok=True)
    if archive:
        with tarfile.open(archive) as tf:
            for member in tf:
                name=Path(member.name)
                if not (name.parent.name=="symbols" and name.suffix==".inkml"):continue
                payload=tf.extractfile(member).read(); root=ET.fromstring(payload)
                a={e.get("type"):e.text for e in root.findall("{*}annotation")}
                if a.get("inkCreationMethod")=="human" and a.get("label","").removeprefix("\\") in SYMBOLS:
                    assert a["sampleId"]==name.stem
                    (dest/name.name).write_bytes(payload)
    data={}
    for p in sorted(dest.glob("*.inkml")):
        tree=ET.parse(p)
        a={e.get("type"):e.text for e in tree.findall("{*}annotation")}
        assert a["inkCreationMethod"]=="human" and a["sampleId"]==p.stem
        c=SYMBOLS[a["label"].removeprefix("\\")]
        traces=[[tuple(map(float,pt.split()))[:2] for pt in tr.text.split(",")] for tr in tree.findall("{*}trace")]
        data.setdefault(c,[]).append((p.stem,traces,hashlib.sha256(p.read_bytes()).hexdigest(),a["label"]))
    assert set(data)==set(SYMBOLS.values()) and sum(map(len,data.values()))==18
    return data

def build(args):
    source=input_records(args.out,args.archive)
    index=json.loads((args.out/"parameters.json").read_text(encoding="utf8"))
    sheets={}
    for m in ("neat","loose"):
        e=index["pages"][f"li46-{m}-single"]; raw=Image.open(args.out/e["file"]).getchannel("A")
        sheets[m]={c:raw.crop(e["tight_xyxy"][e["glyphs"].index(c)]) for c in SYMBOLS.values()}
    page=Image.new("RGB",(980,900),"white"); draw=ImageDraw.Draw(page);face=args.repo/"assets/font_assets/霞鹜文楷.ttf"
    def label(x,y,s,size=17,color="#253d46"):
        draw.text((x,y),s,font=ImageFont.truetype(str(face),size),fill=color)
    label(20,9,"真人独立写下的希腊字母",30)
    label(21,53,"MathWriting 单字样本 · 每格左侧是真人记录，右侧两字来自李国夫手写体 46 px、种子 23。",17)
    for j in range(2):
        x=j*475+20
        for xx,t in [(3,"真人 · 各自独立记录"),(260,"工整"),(374,"潦草")]: label(x+xx,91,t,17)
    for i,c in enumerate(SYMBOLS.values()):
        x=20+(i%2)*475;y=123+(i//2)*118
        draw.line((x,y,x+449,y),fill="#bccdd0");label(x+2,y+6,f"{c}    {next(k for k,v in SYMBOLS.items() if v==c)}    U+{ord(c):04X}",16)
        records=source[c]
        for j,(_,paths,_,_) in enumerate(records):
            # A common bounding height preserves aspect ratio. Centers are display positions.
            xs,ys=zip(*(p for trace in paths for p in trace))
            factor=52/max(1,max(ys)-min(ys))
            im=Image.new("L",(round((max(xs)-min(xs))*factor*3)+16,174))
            dd=ImageDraw.Draw(im)
            for trace in paths:
                pts=[((xx-min(xs))*factor*3+8,(yy-min(ys))*factor*3+8) for xx,yy in trace]
                dd.line(pts,fill=255,width=8,joint="curve")
                for a,b in (pts[0],pts[-1]):dd.ellipse((a-4,b-4,a+4,b+4),fill=255)
            im=im.resize((round(im.width/3),round(im.height/3)),Image.Resampling.LANCZOS)
            pos=x+20+j*73; page.paste("#222526",(pos,y+41),im)
        for j,m in enumerate(("neat","loose")):
            im=sheets[m][c]; scale=52/im.height
            im=im.resize((round(im.width*scale),52),Image.Resampling.LANCZOS)
            page.paste("#222526",(x+278+j*115-im.width//2,y+43),im)
    label(20,841,"每个字按同高等比显示。真人轨迹以统一圆笔重绘；不同记录的执笔人身份未知。",15)
    label(20,867,"真人原始轨迹 © Google LLC 与 MathWriting 贡献者 · CC BY-NC-SA 4.0 · 18 条记录，12 类字母。",14)
    page.save(args.out/"human-symbols.png",optimize=True)
    info={"source_archive":"https://storage.googleapis.com/mathwriting_data/mathwriting-2024-excerpt.tgz",
      "readme":"https://github.com/google-research/google-research/blob/master/mathwriting/archive_readme.md",
      "license":"CC BY-NC-SA 4.0","license_url":"https://creativecommons.org/licenses/by-nc-sa/4.0/",
      "derivative":"The handwritten images on human-symbols.png retain XY trace shape and independently normalize height. One fixed round pen is used for all human records. The dataset does not identify the writers.",
      "records":[dict(letter=c,label=lab,id=id,ink_creation_method="human",source_member="mathwriting-2024-excerpt/symbols/"+id+".inkml",sha256=digest) for c,records in source.items() for id,_,digest,lab in records]}
    (args.out/"human-sources.json").write_text(json.dumps(info,ensure_ascii=False,indent=2),encoding="utf8")
if __name__=="__main__":
    p=argparse.ArgumentParser()
    for k in ("out","repo","archive"):p.add_argument("--"+k,type=Path,required=k!="archive")
    build(p.parse_args())
