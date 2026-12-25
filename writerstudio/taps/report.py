"""Plot a close-up from the actual WriterStudio parser. No machine or G-code file."""
from functools import lru_cache
from math import dist
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont
from writerstudio.machine.gcode_gen import collect_strokes, generate_from_document
from writerstudio.machine.gcode_parser import parse_gcode
from writerstudio.project import load_project

sample = "page344-false-100-100-1-10"
source = Image.open("before/" + sample + ".png").getchannel("A")
assert Path("before/" + sample + ".png").read_bytes() == Path("after/" + sample + ".png").read_bytes()
s = 2
canvas = Image.new("RGB", (1392 * s, 872 * s), "#eff4f4")
draw = ImageDraw.Draw(canvas)
ink, red, green, muted = "#173650", "#b63321", "#026955", "#395568"


@lru_cache(None)
def font(size, bold):
    return ImageFont.truetype("NotoSansCJK-" + ("Bold" if bold else "Regular") + ".ttc", size * s, index=2)


def text(x, y, label, size, color=ink, bold=False, align="lm"):
    draw.text((x*s, y*s), label, font=font(size, bold), anchor=align, fill=color)


text(38, 49, "除号上边的两个点，能走到最后吗？", 40, bold=True)
text(39, 105, "344 × 344 像素　/　纸宽 10 mm　/　关闭笔序优化，单独检查三位小数对短笔画的影响", 24, muted)
centres = [243, 696, 1149]
for x in centres:
    draw.rounded_rectangle(((x-208)*s, 154*s, (x+208)*s, 714*s), 21*s, fill="white")

# Identical magnification. Coordinates are measured from the upper left of the paper.
def loc(k, x, y):
    return (centres[k] + (x-85.5)*11)*s, (415+(y-122.5)*11)*s


def dot(p, r, color, outline=False):
    x, y = p
    draw.ellipse([x-r*s, y-r*s, x+r*s, y+r*s], fill=None if outline else color,
                 outline=color, width=2*s)


for i, (label, color) in enumerate([("透明原稿",ink), ("修复前回读",red), ("修复后回读",green)]):
    text(centres[i], 189, label, 26, color, True, "mm")

for y in range(104,141):
    for x in range(76,95):
        a = source.getpixel((x,y))
        if a:
            rgb = tuple(round(255 - a*(255-c)/255) for c in (23,54,80))
            draw.rectangle([loc(0,x,y), loc(0,x+1,y+1)], fill=rgb)
text(centres[0], 670, "原生笔路共 18 笔", 25, ink, True, "mm")
lost = []
for k, name in enumerate(("before", "after"), 1):
    doc = load_project(name + "/" + sample + (".wsproj.json" if k == 1 else ".wsproj")).document
    page = doc.active_page
    replay = parse_gcode(generate_from_document(doc, optimize=False).lines)
    assert replay.stroke_count == [0,16,18][k]
    scale = source.width/page.page.width
    if k == 1:
        for stroke in collect_strokes(page.objects):
            pts = {(round(x,3), round(page.page.height-y,3)) for x,y in stroke.points}
            if len(pts)==1:
                lost.append(pts.pop())
        assert len(lost) == 2
    for stroke in replay.strokes:
        xy = [loc(k, x*scale, y*scale) for x,y in stroke.points]
        draw.line(xy, width=3*s, fill=ink)
        if dist(xy[0], xy[-1]) < 11*s:
            dot(xy[0], 4, ink)
            dot(xy[-1], 4, ink)
    shade = red if k==1 else green
    for x,y in lost:
        dot(loc(k, x*scale, y*scale), 16, shade, True)
    text(centres[k], 670, f"逐笔回读 {replay.stroke_count} / 18 笔", 25, shade, True, "mm")
text(39, 762, "圈内是相同位置。中图两笔的起点与终点舍入后重合，右图各保留一段长 0.001 mm 的短触笔。", 23)
text(39, 816, "仅放大笔尖轨迹，便于看清点画。默认优化下前后均合并为 4 笔。实际笔宽和机械分辨率需要另测。", 22, muted)
canvas.resize((1392,872), Image.Resampling.LANCZOS).save("comparison.png")
