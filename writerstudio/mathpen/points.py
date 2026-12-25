"""Draw the actual saved vertices and compare the default WriterStudio replay."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont
import json
from writerstudio.machine.gcode_gen import generate_from_document
from writerstudio.machine.gcode_parser import parse_gcode
from writerstudio.project import load_project

def strokes(file):
    return [s["pts"] for s in json.loads(file.read_bytes())["doc"]["objects"][0]["strokes"]]

font=lambda n: ImageFont.truetype("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",n,index=2)
board=Image.new("RGB",(1512,1128),"#e3ebe9")
d=ImageDraw.Draw(board)
d.rectangle((0,0,1512,103),fill="#153f3b")
d.text((26,9),"少发一些坐标，保留同一条线",font=font(32),fill="white")
d.text((26,57),"粉点是工程坐标，绿线是表格。最右列按 WriterStudio 默认优化后的路径模拟 0.35 mm 笔迹。",font=font(21),fill="#c8ebe0")
for row,name in enumerate(("arrow","omega")):
    y=108+row*510
    for i,folder in enumerate(("before","after","after")):
        p=Path(folder)/f"{name}.wsproj"
        lines=strokes(p)
        k=sum(map(len,lines))
        grid=[st for st in lines if max(max(v)-min(v) for v in zip(*st))>8]
        assert len(grid)==6 and sum(map(len,grid))==198
        x=i*505
        m=(2. if name=="arrow" else 2.7)
        canvas=Image.new("RGB",(1500,1365),"white")
        draw=ImageDraw.Draw(canvas)
        def coords(x,y):return (75*(x-7.65+m),75*(82.45-y+1.1))
        label=f"{['优化前','优化后'][min(i,1)]}   ·   {k:,} 个坐标"
        if i==2:
            res=generate_from_document(load_project(p).document)
            label=f"优化后回放   ·   {res.stroke_count} 笔"
            lines=[[(u,95-v) for u,v in st.points] for st in parse_gcode(res.lines).strokes]
        for s in lines:
            pts=[coords(*v) for v in s]
            ink="#193652" if i==2 or s not in grid else "#0a8470"
            draw.line(pts,fill=ink,width=26 if i==2 else 8,joint="curve")
            for u,v in pts:
                r=13 if i==2 else 5.5
                draw.ellipse((u-r,v-r,u+r,v+r),fill=ink if i==2 else "#ca3361")
        d.rectangle((x,y,x+499,y+48),fill="#f4f9f6")
        d.text((x+20,y+7),label,font=font(22),fill="#124a41")
        board.paste(canvas.resize((500,455),Image.Resampling.LANCZOS),(x,y+49))
board.save("math-points.png")
