"""Draw only the coordinates and source tags in the supplied .wsproj files."""
from functools import lru_cache
import json
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

S = 2
im = Image.new("RGB", (1480*S, 887*S), "#f1f5f6")
draw = ImageDraw.Draw(im)
navy, grey, blue, green = "#14334b", "#425c70", "#215db6", "#00755d"


@lru_cache(None)
def font(sz, bold):
    return ImageFont.truetype("NotoSansCJK-" + ("Bold" if bold else "Regular") + ".ttc", sz*S, index=2)


def text(x, y, label, sz=24, ink=navy, bold=False, anchor="lm"):
    draw.text((x*S,y*S),label,ink,font=font(sz,bold),anchor=anchor)


text(40, 55, "端子缩成一个像素，旁边的导线还能沿原路写吗？", 41, bold=True)
text(40, 110, "读取同一组电路的工程坐标，按来源着色。", 24, grey)
text(756, 110, "蓝色   取自墨迹的中心线", 24, blue, True)
text(1116, 110, "绿色   保留的原生笔路", 24, green, True)
for col, (name, title) in enumerate([("before","修复前　整个图形从墨迹取线"),("after","修复后　只对缩小的端子取线")]):
    x0 = 36+col*719
    text(x0+12, 185, title, 28, navy if not col else green, True)
    for j, scene in enumerate(["一对开路端子和一根独立短线","手动放置的单个端子和一根长线"]):
        y0 = 222+j*267
        draw.rounded_rectangle([x0*S,y0*S,(x0+690)*S,(y0+247)*S],20*S,fill="white")
        text(x0+24,y0+39,scene,23,grey)
        data = json.loads((Path(name)/f"case{j}.wsproj").read_bytes())
        obj = data["doc"]["objects"][0]
        meta = data["metadata"]["panache"]["pages"][0]
        assert len(obj["strokes"]) == len(meta["stroke_kinds"])
        for stroke, k in zip(obj["strokes"],meta["stroke_kinds"]):
            color = green if k=="N" else blue
            points = [((x0+345+(x-97.75)*3.4)*S,(y0+123+(29.75-y)*3.4)*S) for x,y in stroke["pts"]]
            draw.line(points, color, width=4*S)
            if len(points)==2:
                x,y=points[0]
                for r in (5*S,14*S):
                    draw.ellipse([x-r,y-r,x+r,y+r],fill=color if r==5*S else None,outline=color,width=2*S)
        n = meta["stroke_kinds"].count("N")
        c = meta["stroke_kinds"].count("C")
        total=meta["pen_down_mm"]
        text(x0+24,y0+208, f"原生 {n} 笔　中心线 {c} 笔", 23, green if n else blue, True)
        text(x0+661,y0+208, f"落笔 {total:.2f} mm",22,grey,False,"rm")
text(39, 786, "每个小圈标出一个端子的位置，已放大便于辨认。原稿中的圆环只剩一个像素，无法恢复出空心。", 23)
text(39, 837, "两例均保留所有可见落点，落笔总长度相同。线色表示笔路来源，线宽与标记大小仅用于说明。", 23, grey)
im.resize((1480,887), Image.Resampling.LANCZOS).save("comparison.png")
