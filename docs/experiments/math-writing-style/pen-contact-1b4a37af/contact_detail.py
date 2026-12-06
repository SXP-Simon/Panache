"""Show actual first and third symbols from each original five-symbol line and changes in pixel coverage."""
import argparse
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont
import json

def main(root,out):
    page=Image.new("RGB",(1020,820),"white")
    draw=ImageDraw.Draw(page)
    font=lambda n:ImageFont.truetype(str(root/"assets/font_assets/霞鹜文楷.ttf"),n)
    draw.text((20,12),"积分与希腊字母，近看同一行的两次落笔",font=font(28),fill="#203d4a")
    draw.text((20,54),"李国夫手写体 · 44 px · 种子 23 · 截取五连写中的第 1 和第 3 字 · 同一坐标框放大 3×",font=font(16),fill="#43626b")
    headers=["上版潦草","本版潦草","墨迹覆盖量的变化"]
    for col,header in enumerate(headers):draw.text((30+col*326,94),header,font=font(21),fill="#203d4a")
    stats={}
    for idx,(key,cap) in enumerate([("int5","∫ · 回钩和主干"),("xi5","ξ · 两层折返和尾钩"),("omega5","ω · 两个底弯与收笔")]):
        imgs=[Image.open(out/v/"li44"/f"{key}-loose.png").getchannel("A") for v in ("before","after")]
        spans=[]
        for x in range(imgs[0].width):
            if any(im.crop((x,0,x+1,im.height)).getbbox() for im in imgs):
                if not spans or x>spans[-1][-1]+2:spans.append([])
                spans[-1].append(x)
        assert len(spans)==5,(key,len(spans))
        y=137+idx*207
        draw.line((20,y,1000,y),fill="#b8c8cc")
        draw.text((23,y+5),cap,font=font(17),fill="#43626b")
        stats[key]=[]
        for j,which in enumerate([0,2]):
            span=spans[which]
            trims=[im.crop((span[0]-1,0,span[-1]+2,im.height)) for im in imgs]
            bb=[a.getbbox() for a in trims]
            y0=min(b[1] for b in bb)-1;y1=max(b[3] for b in bb)+1
            crops=[a.crop((0,y0,a.width,y1)) for a in trims]
            for col,a in enumerate(crops):
                x=30+col*326+j*137
                page.paste("#1e2021",(x,y+44),a.resize((a.width*3,a.height*3),Image.Resampling.NEAREST))
            a,b=crops
            delta=Image.new("RGB",a.size)
            samples=list(zip(a.tobytes(),b.tobytes()))
            plus=sum(max(0,n-o) for o,n in samples);minus=sum(max(0,o-n) for o,n in samples)
            stats[key].append({"occurrence":which+1,"added_coverage_px2":round(plus/255,3),"removed_coverage_px2":round(minus/255,3)})
            def encode(old,new):
                # A neutral faint imprint preserves the glyph's location; color magnitude is amplified 4x.
                background=255-round(max(old,new)*.20)
                strength=min(1,abs(new-old)*4/255)
                target=(168,59,27) if new>=old else (28,106,153)
                return tuple(round(background*(1-strength)+s*strength) for s in target)
            delta.putdata([encode(o,n) for o,n in samples])
            page.paste(delta.resize((a.width*3,a.height*3),Image.Resampling.NEAREST),(30+2*326+j*137,y+44))
    draw.text((22,766),"右栏为差值示意，棕色是新增覆盖，蓝色是减少覆盖，差值按 4 倍着色。",font=font(17),fill="#43626b")
    page.save(out/"contact-detail.png",optimize=True)
    (out/"contact-detail.json").write_text(json.dumps(stats,ensure_ascii=False,indent=2)+"\n",encoding="utf-8")
if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--repo",type=Path,required=True)
    p.add_argument("--out",type=Path,default=Path(__file__).resolve().parent)
    args=p.parse_args()
    main(args.repo,args.out)
