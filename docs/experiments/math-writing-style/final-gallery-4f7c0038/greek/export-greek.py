"""Rebuild the Greek plates from Panache's stdio MCP. Requires Pillow and the Python MCP SDK."""
import argparse
import asyncio
import hashlib
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from PIL import Image, ImageDraw

CONFIGS=[
    ("li46","李国夫手写体.ttf",46),("li22","李国夫手写体.ttf",22),
    ("qing22","青叶手写体.ttf",22),("wen36","霞鹜文楷.ttf",36),
]
FIXTURE={
    "width":1200,"height":1200,"line_spacing":65,"paper":"plain",
    "left_margin":40,"right_margin":40,"top_margin":40,"bottom_margin":40,
}
QUIET={
    "word_spacing":5,"word_spacing_sigma":0,"line_spacing_sigma":0,"font_size_sigma":0,
    "perturb_theta_sigma":0,"perturb_x_sigma":0,"perturb_y_sigma":0,"ink_depth_sigma":0,
    "strikethrough_probability":0,
}
# Literal groups deliberately compare confusable shapes. The formulas use the actual TeX preparation pipeline.
GROUPS=[
 ("confusions","近形小写","ν　v　υ　u　　 ρ　p　ϱ　　 ο　o"),
 ("theta_phi","θ、ϑ、φ、ϕ",r"$\theta+\vartheta,\quad\phi+\varphi,\quad\Phi(\theta)$"),
 ("series","大写、词尾与求和",r"$\Sigma_k=\sum_{i=1}^{k}\sigma_i,\quad \varsigma\ne\sigma$"),
 ("coordinates","曲线坐标",r"$\rho^2=x^2+y^2,\quad x=\rho\cos\varphi,\quad y=\rho\sin\varphi$"),
 ("oscillator","阻尼振动",r"$x(t)=A e^{-\zeta\omega t}\cos(\omega t+\varphi)$"),
 ("normal","高斯密度",r"$f(x)=\frac{1}{\sigma\sqrt{2\pi}}\exp\left(-\frac{(x-\mu)^2}{2\sigma^2}\right)$"),
 ("tensor","哑指标与上下标",r"$\delta^\mu_\nu v^\nu=v^\mu,\quad \epsilon_{ijk}a_j b_k$"),
]
def shape_sha(im): return hashlib.sha256(im.tobytes()).hexdigest()
def dump(path,value): path.write_text(json.dumps(value,ensure_ascii=False,indent=2),encoding="utf8")

async def run(args):
    sys.path.insert(0,str(args.repo/"crates/panache-mcp/tests"))
    from mcp_client import call,isolated_session
    from math_writing_samples import export_image
    from greek_writing_atlas import UPPER,LOWER,VARIANTS,NAMES,LATIN
    chars=LOWER+UPPER+"".join(VARIANTS)
    os.environ["PANACHE_FONT_DIR"]=str(args.repo/"assets/font_assets")
    os.environ["PANACHE_MARKDOWN_WORKER"]=str(args.repo/"app/web/prepare-text-worker.js")
    args.out.mkdir(parents=True,exist_ok=True)
    raw=args.out/"raw";raw.mkdir(exist_ok=True)
    index={"mcp_sha256":hashlib.sha256(args.binary.read_bytes()).hexdigest(),
           "worker_sha256":hashlib.sha256(Path(os.environ["PANACHE_MARKDOWN_WORKER"]).read_bytes()).hexdigest(),
           "seed":23,"lower":LOWER,"upper":UPPER,"variants":VARIANTS,"names":NAMES,"latin":LATIN,"pages":{},
           "configs":CONFIGS,"formula_rows":GROUPS}
    async def render(client,key,source,path,style,settings,expected=None):
        saved=await call(client,"save_section",markdown=source,style=style)
        id=saved.structuredContent["draft_id"]
        changed=await call(client,"tune_handwriting",draft_id=id,expected_revision=1,changes=settings)
        rev=changed.structuredContent["revision"]
        im=await export_image(client,id,rev)
        alpha=im.getchannel("A")
        entry={"source":source,"style":style,"changes":settings,"file":str(path.relative_to(args.out)).replace("\\","/"),
               "pixel_sha256":shape_sha(im),"size":im.size,"ink_bounds":alpha.getbbox()}
        if expected:
            offset=0; records=[]
            while offset<len(expected):
                layout=(await call(client,"preview_handwriting",draft_id=id,revision=rev,view="layout",
                                   offset=offset,limit=32)).structuredContent
                assert layout["total"]==len(expected) and layout["glyphs"],(key,layout["total"],len(expected))
                records += layout["glyphs"];offset+=len(layout["glyphs"])
            assert "".join(g.get("text","?") for g in records)==expected,(key,expected,records)
            remaining=alpha.copy(); clear=ImageDraw.Draw(remaining); bounds=[]
            for g in records:
                x,y,w,h=g["bounds"]
                assert 0<x<x+w<alpha.width and 0<y<y+h<alpha.height
                tile=alpha.crop((x,y,x+w,y+h))
                b=tile.getbbox()
                assert b,(key,g["text"],g["bounds"])
                bounds.append([x+b[0],y+b[1],x+b[2],y+b[3]])
                clear.rectangle((x,y,x+w-1,y+h-1),fill=0)
            if "-repeat-" in key:
                # keep the complete line, including ink that extends a pixel beyond editor bounds
                groups=[bounds[i:i+5] for i in range(0,len(bounds),5)]
                cuts=[0]
                for before,after in zip(groups,groups[1:]):
                    lo=max(b[3] for b in before);hi=min(b[1] for b in after)
                    good=[y for y in range(lo,hi+1) if not alpha.crop((0,y,alpha.width,y+1)).getbbox()]
                    assert good,(key,lo,hi)
                    cuts.append(good[len(good)//2])
                cuts.append(alpha.height)
                row_bounds=[]
                for a,b in zip(cuts,cuts[1:]):
                    x,y,z,t=alpha.crop((0,a,alpha.width,b)).getbbox()
                    row_bounds.append([x,a+y,z,a+t])
                entry["row_xyxy"]=row_bounds
            else:
                assert remaining.getbbox() is None,key
            entry["glyphs"]=expected
            entry["tight_xyxy"]=bounds
        im.save(path,optimize=True)
        index["pages"][key]=entry

    with TemporaryDirectory() as temp:
        async with isolated_session(args.binary,Path(temp)) as (client,_):
            for group,font,size in CONFIGS:
                for mode in ("neat","loose"):
                    style={"font":font,"font_size":size,"math_writing_style":mode,"seed":23,"transparent_background":True}
                    key=f"{group}-{mode}-single"
                    allchars=chars+LATIN
                    source="\n\n".join(" ".join(allchars[n:n+12]) for n in range(0,len(allchars),12))
                    await render(client,key,source,raw/(key+".png"),style,{**FIXTURE,**QUIET},allchars)
                    if group in ("li46","li22"):
                        for i in range(0,len(chars),8):
                            batch=chars[i:i+8]
                            source="\n\n".join(" ".join(c*5) for c in batch)
                            key=f"{group}-{mode}-repeat-{i//8+1:02}"
                            await render(client,key,source,raw/(key+".png"),style,FIXTURE,
                                         "".join(c*5 for c in batch))
                        for slug,_,source in GROUPS:
                            key=f"{group}-{mode}-{slug}"
                            await render(client,key,source,raw/(key+".png"),style,{**FIXTURE,"height":350,"line_spacing":95})
                    print(group,mode,len(index["pages"]),flush=True)
                    dump(args.out/"parameters.json",index)
if __name__=="__main__":
    p=argparse.ArgumentParser()
    for flag in ("repo","binary","out"):p.add_argument("--"+flag,type=Path,required=True)
    args=p.parse_args()
    args.repo=args.repo.resolve();args.binary=args.binary.resolve();args.out=args.out.resolve()
    asyncio.run(run(args))
