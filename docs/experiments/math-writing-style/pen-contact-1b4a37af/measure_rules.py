"""Read two loose exports of the original fraction. Coordinates address the 44 px PNG, not a redrawn path."""
import argparse
import json
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

RULES=[("fraction","外层分数线",46,187,127.4,0.046),("roof","根顶横线",70,185,135.5,0.048)]

def sample(mask,x,predicted):
    # Partition at the zero-coverage rows. Select the cluster whose centre is nearest the expected rule.
    groups=[]
    for y in range(round(predicted)-5,round(predicted)+6):
        value=mask.getpixel((x,y))
        if value==0: continue
        if not groups or y!=groups[-1][-1][0]+1:groups.append([])
        groups[-1].append((y,value/255))
    candidates=[]
    for points in groups:
        coverage=sum(a for _,a in points)
        center=sum(y*a for y,a in points)/coverage
        if coverage>=0.5:
            candidates.append((abs(center-predicted),coverage,center))
    err,cov,center=min(candidates)
    assert err<2.5 and 0.5<cov<4.0,(x,predicted,center,cov)
    return cov

def main(root,out):
    masks={version:Image.open(out/version/"li44"/"original-loose.png").getchannel("A") for version in ("before","after")}
    font=lambda n:ImageFont.truetype(str(root/"assets/font_assets/霞鹜文楷.ttf"),n)
    page=Image.new("RGB",(960,650),"white")
    draw=ImageDraw.Draw(page)
    title="#203d4a"; muted="#43626b"
    draw.text((20,10),"同一分式的两条长横，沿笔迹逐列取样",font=font(27),fill=title)
    draw.text((20,54),"李国夫手写体 · 44 px · 种子 23 · 同一原图区域放大 2×",font=font(17),fill=muted)
    colors={"before":"#737b80","after":"#a04424"}
    for j,v in enumerate(masks):
        x=28+j*470
        draw.text((x,97),("上版潦草","本版潦草")[j],fill=colors[v],font=font(21))
        crop=masks[v].crop((38,101,196,182)).resize((316,162),Image.Resampling.NEAREST)
        page.paste("#1e2021",(x,136),crop)
    results={}
    draw.text((20,316),"纵轴为一列像素的墨迹覆盖量（px）。每个点平均相邻五列，颜色与上方两版相同。",font=font(16),fill=muted)
    draw.text((20,344),"根顶从上升笔转平后开始。根内笔迹贴近横线的列留白。两图采用相同纵轴。",font=font(16),fill=muted)
    for i,(key,label,start,end,y0,slope) in enumerate(RULES):
        results[key]={}
        panel_x=20+i*470
        draw.text((panel_x,394),label,font=font(22),fill=title)
        xbase=panel_x+50; ybase=559; plot_w=363
        for val in (0,1,2,3):
            y=ybase-40*val
            draw.text((panel_x+19,y-10),str(val),font=font(14),fill=muted)
            draw.line((xbase,y,xbase+plot_w,y),fill="#dae4e5")
        for s,t in [(0,"起"),(.5,"中"),(1,"收")]:
            draw.text((xbase+s*plot_w-6,563),t,font=font(15),fill=muted)
        for v,mask in masks.items():
            xs=list(range(start,end+1))
            series=[0 if key=="roof" and 105<=x<=113 else sample(mask,x,y0+(x-start)*slope) for x in xs]
            avg=[None if key=="roof" and 103<=xs[j]<=115 else sum(series[j-2:j+3])/5 for j in range(2,len(series)-2)]
            for j in range(1,len(avg)):
                if avg[j] is not None and avg[j-1] is not None:
                    draw.line([(xbase+n/(len(avg)-1)*plot_w,ybase-avg[n]*40) for n in (j-1,j)],fill=colors[v],width=2)
            valid=[v for v in avg if v is not None]
            results[key][v]={"first_x":xs[2],"last_x":xs[-3],"coverage_five_columns_px":[None if a is None else round(a,4) for a in avg],"range_px":[round(min(valid),3),round(max(valid),3)]}
        a,b=[results[key][v]["range_px"] for v in masks]
        draw.text((panel_x,606),f"上版 {a[0]:.2f}–{a[1]:.2f} px　本版 {b[0]:.2f}–{b[1]:.2f} px",font=font(17),fill=muted)
    page.save(out/"rule-profiles.png",optimize=True)
    (out/"rule-profiles.json").write_text(json.dumps(results,ensure_ascii=False,indent=2)+"\n",encoding="utf-8")

if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--repo",type=Path,required=True)
    p.add_argument("--out",type=Path,default=Path(__file__).resolve().parent)
    args=p.parse_args()
    main(args.repo,args.out)
