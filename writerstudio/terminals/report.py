"""Compare the native .wsproj geometry and WriterStudio's default offline replay."""
from collections import Counter
from pathlib import Path
from math import dist
import json
from PIL import Image, ImageDraw, ImageFont
from writerstudio.project import load_project
from writerstudio.machine.gcode_gen import generate_from_document
from writerstudio.machine.gcode_parser import parse_gcode

def read(stage, name):
    file = Path(stage) / (name + ".H.wsproj")
    data = json.loads(file.read_text(encoding="utf-8"))
    page = data["metadata"]["panache"]["pages"][0]
    paths = [tuple(map(tuple, s["pts"])) for s in data["doc"]["objects"][0]["strokes"]]
    assert len(page["stroke_kinds"]) == len(paths)
    job = generate_from_document(load_project(file).document)
    assert parse_gcode(job.lines).stroke_count == job.stroke_count
    return paths, page, job

def compare(name):
    for suffix in [".png", ".C.wsproj"]:
        assert (Path("before") / (name+suffix)).read_bytes() == (Path("after") / (name+suffix)).read_bytes()
    a, aa, raw = read("before", name)
    b, bb, changed = read("after", name)
    removed = list((Counter(a)-Counter(b)).elements())
    assert not (Counter(b)-Counter(a)) and len(removed) == 1
    points = removed[0]
    assert aa["native_strokes"] == bb["native_strokes"] + 1
    first = next(i for i, p in enumerate(a)
                 if dist(p[0], points[0]) < 0.001 and len(p) > 20)
    duplicate = max(i for i, p in enumerate(a) if p == points)
    assert first != duplicate
    assert aa["stroke_kinds"][first] == aa["stroke_kinds"][duplicate] == "N"
    saving = sum(dist(x,y) for x,y in zip(points,points[1:]))
    assert abs(aa["pen_down_mm"] - bb["pen_down_mm"] - saving) < 1e-6
    print(f"{name}  raster/trace equal  native {aa['native_strokes']} -> {bb['native_strokes']}  "
          f"pen-down {aa['pen_down_mm']:.4f} -> {bb['pen_down_mm']:.4f} mm  "
          f"default replay {raw.draw_length:.4f} -> {changed.draw_length:.4f} mm  "
          f"strokes {first+1}, {duplicate+1}  identical {a[first] == points}")
    return a, first, duplicate, saving, raw.draw_length - changed.draw_length

def text(x, y, value, size, color="#1a3544", anchor="lm"):
    font = ImageFont.truetype("NotoSansCJK-Regular.ttc", size, index=2)
    draw.text((x, y), value, font=font, fill=color, anchor=anchor)

def fit(paths, x, y, w, h, width, color):
    xx, yy = zip(*(p for path in paths for p in path))
    scale = min((w - 10)/(max(xx)-min(xx)), (h-10)/(max(yy)-min(yy)))
    midx, midy = (min(xx)+max(xx))/2, (min(yy)+max(yy))/2
    for path in paths:
        draw.line([(x + (u-midx)*scale, y - (v-midy)*scale) for u,v in path],
                  fill=color, width=width, joint="curve")

if __name__ == "__main__":
    img = Image.new("RGB", (1470,1020), "#f5f8f9")
    draw = ImageDraw.Draw(img)
    draw.rectangle((0,0,1470,128),fill="#173945")
    text(42,41,"一个接点，只需画一遍",38,"white")
    text(42,91,"同一个端子被相邻两支路各标一次。中间三列放大显示单笔原始中心路径，便于看清重叠。",23,"#c9ede8")
    for x, title in [(255,"原工程局部"),(604,"原来的第一笔"),(842,"重复的第二笔"),(1082,"修复后保留"),(1320,"少走的距离")]:
        text(x,162,title,24,anchor="mm")
    for i,(name, label) in enumerate([("closed-double","实心接点"),("open-double","空心端子"),("RC","两级 RC 电路")]):
        paths, first, duplicate, saved, actual = compare(name)
        y=301+243*i
        draw.rounded_rectangle((20,y-110,1450,y+115),radius=19,fill="white")
        context=paths
        if name=="RC":
            context=[p for p in paths if min(x for x,y in p) > 80 and min(y for x,y in p)>135]
        fit(context,253,y-18,390,147,3,"#243b52")
        text(250,y+79,label,24,anchor="mm")
        for x,j,color in [(604,first,"#0c7364"),(842,duplicate,"#b14626"),(1082,first,"#0c7364")]:
            fit([paths[j]],x,y-15,143,143,4,color)
            text(x,y+79,f"第 {j+1} 笔" if x<1000 else "一次",22,color,"mm")
        text(1322,y-35,f"{saved:.3f} mm",29,"#0c635c","mm")
        text(1322,y+8,"默认回放",20,"#405872","mm")
        text(1322,y+39,f"{actual:.3f} mm",22,"#405872","mm")
    text(43,954,"148 × 210 mm  ·  笔宽 0.35 mm  ·  关闭粗细补偿  ·  WriterStudio 0.4.5 内存回放，未接设备",22)
    text(43,992,"每例的透明原稿和纯中心线工程在修复前后逐字节相同。空心圈因手绘扰动稍有差别，取第一条。",21)
    img.save("comparison.png")
    compare("explicit-double")
    for sample in ["closed-single", "open-single", "explicit-single"]:
        for suffix in [".png", ".H.wsproj", ".C.wsproj"]:
            assert (Path("before") / (sample+suffix)).read_bytes() == (Path("after") / (sample+suffix)).read_bytes()
    print("Three single-use controls unchanged in PNG, hybrid and centerline.")
