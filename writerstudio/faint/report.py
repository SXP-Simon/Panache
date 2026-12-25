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

def faint():
    check(["opacity"+str(n) for n in (0,20,35,55,100)],["opacity0","opacity100"])
    page(963,"只调淡一条线，就会漏掉整条线吗？","只改变中间导线的不透明度，字母保持不变。裁取同一片区域，核对落笔位置。")
    for i,(title,side,mode) in enumerate([("原稿","before","png"),("修复前","before","H"),("修复后","after","H")]):
        y=190+214*i
        color=["#1c3645","#984326","#0d7160"][i]
        text(75,y+94,title,23,color,"mm")
        for j,alpha in enumerate([0,35,100]):
            x=142+439*j
            name="opacity"+str(alpha)
            if i==0:
                text(x+210,157,f"不透明度  {alpha}%",24,"#1c3645","mm")
            image.paste(preview(side,name,mode,(49,131,349,274),(422,201)),(x,y))
    text(36,856,"0% 继续留白。35% 修复后恢复约 48.42 mm 导线。普通定宽笔只能模拟位置，无法还原屏幕上的灰度。",23)
    footer(917)
    image.save("comparison.png")

if __name__ == "__main__":
    faint()
