"""Measure Panache's native dots and WriterStudio's default pen-down movements."""
import json
from math import dist
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont
from writerstudio.machine.gcode_gen import generate_from_document
from writerstudio.machine.gcode_parser import parse_gcode
from writerstudio.project import load_project


def count_rings(points):
    # Point 0 is the centre. Each subsequent ring returns to its first vertex.
    rings, i = 0, 1
    while i < len(points):
        i = points.index(points[i], i + 1) + 1
        rings += 1
    return rings


def read(stage, name):
    file = Path(stage) / f"{name}.H.wsproj"
    doc = json.loads(file.read_bytes())["doc"]
    paths = [stroke["pts"] for stroke in doc["objects"][0]["strokes"]]
    assert len(paths) == 3
    wire = max(paths, key=lambda p: dist(p[0], p[-1]))
    paths.remove(wire)
    dots = sorted(paths, key=lambda p: p[0][0])
    assert [p[0] for p in dots] == [wire[0], wire[-1]]
    assert all(round(v, 4) == v for p in dots for point in p for v in point)
    counts = tuple(map(count_rings, dots))
    job = generate_from_document(load_project(file).document)
    parsed = parse_gcode(job.lines)
    assert parsed.stroke_count == job.stroke_count
    print(f"  {stage:6s}  dot points {tuple(map(len,dots))}  rings {counts}  "
          f"default replay {parsed.stroke_count} strokes, {parsed.draw_length:.6f} mm")
    return wire, dots, counts, parsed, doc['page']['height']


def compare(name):
    print(name)
    for suffix in (".png", ".C.wsproj"):
        assert (Path("before") / (name + suffix)).read_bytes() == (Path("after") / (name + suffix)).read_bytes()
    a, b = [read(stage, name) for stage in ("before", "after")]
    assert a[0] == b[0]
    assert b[2][0] == b[2][1]
    if name in ("a4", "a5", "small"):
        assert a[2][0] != a[2][1]
    else:
        assert a[2] == b[2]
    return a, b


S = 2
background = "#edf2f1"
ink = "#1e3848"
colors = ["#a24733", "#0e705d"]
canvas = Image.new("RGB", (1580*S, 1140*S), background)
draw = ImageDraw.Draw(canvas)


def xy(x, y):
    return (round(x*S), round(y*S))


def text(x, y, s, size=24, color=ink, bold=False, anchor="lm"):
    style = "Bold" if bold else "Regular"
    font = ImageFont.truetype(f"NotoSansCJK-{style}.ttc",size*S,index=2)
    draw.text(xy(x,y),s,font=font,anchor=anchor,fill=color)


def pair(paths, color, x, y, zoom):
    # Show the two dots, re-centred to allow side-by-side inspection.
    for i,path in enumerate(paths):
        cx, cy = path[0]
        line = [xy(x+284*i+(a-cx)*zoom, y-(b-cy)*zoom) for a,b in path]
        draw.line(line, width=4*S, fill=color, joint="curve")
        u,v=line[0]
        draw.ellipse((u-4*S,v-4*S,u+4*S,v+4*S), fill=ink)
        text(x+i*284, y+105, f"{'左' if i==0 else '右'}端  ·  {count_rings(path)} 圈", 22, color, True, 'mm')


def panel(idx, data, title, note):
    top = 167 + idx*405
    text(43, top, title, 29, bold=True)
    text(694,top,note,23)
    for i, (_, dots, counts, parsed, _) in enumerate(data):
        left = 39+i*763
        color=colors[i]
        draw.rounded_rectangle([xy(left,top+34),xy(left+738,top+377)], radius=18*S, fill="white")
        text(left+33,top+77,"提前舍入" if i==0 else "输出时舍入",26,color,True)
        text(left+704,top+77,f"默认回放全页 {parsed.draw_length:.3f} mm",21,ink,False,'rm')
        draw.line([xy(left+31,top+111),xy(left+705,top+111)],fill="#d6e0de",width=S)
        pair(dots,color,left+225,top+221,268 if idx==0 else 143)


text(40,56,"同一条导线，两端的接点为什么会多写或少写一圈？",43,bold=True)
text(42,111,"混合模式  /  圆笔 0.35 mm  /  关闭补偿  /  旋转前两个实心端子等大",25)
panel(0, compare("a5"), "宽 148 mm   ·   旋转 30°   ·   100%", "右端半径原先被算到 0.455 mm 以上，多绕一圈")
panel(1, compare("a4"), "宽 210 mm   ·   旋转 17°   ·   121%", "右端半径原先被算到 0.742 mm 以下，少绕一圈")
for n in ("small", "control", "off-boundary"):
    compare(n)
text(44,1018,"按实际工程绘出两端中心线，左右分别居中。每行同一倍率，深色点表示起笔位置。",24)
text(44,1066,"长度来自 WriterStudio 0.4.5 默认生成后在内存中回读，包含两端之间的导线。",23)
text(44,1111,"颜色和细线仅标出笔尖轨迹，实际墨迹取决于笔和纸张。未连接设备。",22)
canvas.resize((1580,1140),Image.Resampling.LANCZOS).save("comparison.png")
