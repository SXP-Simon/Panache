"""Use the captured WriterStudio project files and replay them offline."""
from pathlib import Path
import json
from PIL import Image, ImageDraw, ImageFont
from writerstudio.project import load_project
from writerstudio.machine.gcode_gen import generate_from_document
from writerstudio.machine.gcode_parser import parse_gcode

def project(side, name, mode="H"):
    file=Path(side) / (name+"."+mode+".wsproj")
    meta=json.loads(file.read_text(encoding="utf-8"))["metadata"]["panache"]
    assert meta["pen_mm"] == .35 and meta["compensation"] == "off"
    page=meta["pages"][0]
    job=generate_from_document(load_project(file).document)
    replay=parse_gcode(job.lines)
    assert replay.stroke_count == job.stroke_count > 0
    return page, job, replay

def check(samples, controls):
    for name in samples:
        assert (Path("before")/(name+".png")).read_bytes() == (Path("after")/(name+".png")).read_bytes()
        print(name, "original PNG unchanged")
        for mode in ["H","C"]:
            if name in controls:
                source=name+"."+mode+".wsproj"
                assert (Path("before")/source).read_bytes() == (Path("after")/source).read_bytes()
            for side in ["before","after"]:
                p,j,r=project(side,name,mode)
                print(f"  {mode} {side:6}  strokes {p['strokes']:3}  native {p['native_strokes']:2}  project {p['pen_down_mm']:8.3f} mm  replay {r.stroke_count:3} strokes  {j.draw_length:8.3f} mm")

def preview(side,name,mode,box,out_size):
    if mode=="png":
        ink=Image.open(Path(side)/(name+".png")).convert("RGBA")
        background=Image.new("RGB",ink.size,"white")
        background.paste(ink,mask=ink.getchannel("A"))
        return background.crop(box).resize(out_size,Image.Resampling.LANCZOS)
    _,_,parsed=project(side,name,mode)
    x0,y0,x1,y1=box
    scale=8
    image=Image.new("RGB",((x1-x0)*scale,(y1-y0)*scale),"white")
    draw=ImageDraw.Draw(image)
    radius=0.35*5*scale/2
    color="#24394a"
    for path in parsed.strokes:
        pts=[((x*5-x0)*scale,(y*5-y0)*scale) for x,y in path.points]
        draw.line(pts,fill=color,width=round(radius*2),joint="curve")
        for x,y in (pts[0],pts[-1]):
            draw.ellipse((x-radius,y-radius,x+radius,y+radius),fill=color)
    return image.resize(out_size,Image.Resampling.LANCZOS)

def text(x, y, label, size, color="#193343", anchor="lm"):
    font=ImageFont.truetype("NotoSansCJK-Regular.ttc",size,index=2)
    draw.text((x,y),label,font=font,fill=color,anchor=anchor)

def page(h,title,note):
    global image,draw
    image=Image.new("RGB",(1480,h),"#f4f8f8")
    draw=ImageDraw.Draw(image)
    draw.rectangle((0,0,1480,118),fill="#153a43")
    text(36,38,title,35,"white")
    text(36,86,note,22,"#cbe9e5")

def footer(y):
    text(34,y,"148 × 210 mm  ·  0.35 mm 圆头笔模拟  ·  补偿关闭  ·  WriterStudio 0.4.5 默认回放  ·  未接设备",22)

def thin():
    check(["thickness"+n for n in ("1.0","0.0","-0.5","-1.0","-2.0")],["thickness1.0","thickness0.0"])
    page(1008,"细字和实心接点写在一起，表格不能消失","「整体笔画粗细」调到 −2 px。第一列是 Panache 原稿，后面三列以相同笔宽回放，距离统计整页落笔。")
    name="thickness-2.0"
    box=(42,125,351,679)
    for i,(side,mode,label) in enumerate([("before","png","透明原稿"),("before","H","原混合模式"),("after","C","修复后 · 仅中心线"),("after","H","修复后 · 混合")]):
        x=30+i*360
        color="#984326" if i==1 else ("#0d7160" if i==3 else "#1c3645")
        text(x+170,159,label,25,color,"mm")
        image.paste(preview(side,name,mode,box,(340,610)),(x,193))
        if mode=="png":
            metric="保留微调后的浅墨迹"
        else:
            p,job,_=project(side,name,mode)
            metric=f"{p['native_strokes']} 条原生  ·  {job.draw_length:.2f} mm"
        text(x+170,838,metric,21,color,"mm")
    text(34,898,"细化前先按减细后保留的墨量调整阈值。混合模式还保留表格线、实心接点和删除线的原始笔路。",23)
    footer(963)
    image.save("comparison.png")

if __name__ == "__main__":
    thin()
