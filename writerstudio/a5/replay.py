"""复验这张 A5 样张。只读 Panache 工程，用 WriterStudio 的默认回放绘制对照图。"""
import math
import runpy
import sys
from collections import Counter
from pathlib import Path

import writerstudio
from PIL import Image, ImageDraw, ImageFont
from writerstudio import _native
from writerstudio.machine.gcode_gen import collect_strokes
from writerstudio.machine.gcode_parser import parse_gcode

PX = 40  # 每毫米 40 像素。0.35 mm 圆笔直径为 14 像素。
FONT = "/usr/share/fonts/opentype/noto/NotoSansCJK-{}.ttc"
MODES = (("off", "关闭"), ("light", "轻补"), ("full", "充分"))


def crop(image, mm, scale):
    return image.crop(tuple(round(value * scale) for value in mm))


def plot(strokes):
    image = Image.new("L", (148 * PX, 210 * PX), 255)
    draw = ImageDraw.Draw(image)
    for stroke in strokes:
        line = [(round(x * PX), round(y * PX)) for x, y in stroke.points]
        draw.line(line, fill=0, width=14, joint="curve")
        for x, y in (line[0], line[-1]):
            draw.ellipse((x - 7, y - 7, x + 6, y + 6), fill=0)
    return image


def components(image, mm):
    # 只统计指定字框里的墨块和封闭白区。外部白底和接触裁边的区域不参与。
    tile = crop(image, mm, PX)
    w, h = tile.size
    counts = Counter()
    for x in range(w):
        for y in (0, h - 1):
            ImageDraw.floodfill(tile, (x, y), 127)
    for y in range(h):
        for x in (0, w - 1):
            ImageDraw.floodfill(tile, (x, y), 127)
    area = tile.histogram()[127]
    for y in range(h):
        for x in range(w):
            color = tile.getpixel((x, y))
            if color == 127:
                continue
            ImageDraw.floodfill(tile, (x, y), 127)
            filled = tile.histogram()[127]
            if filled - area >= 16:  # 排除栅格化后不足 0.01 平方毫米的小点。
                counts[color] += 1
            area = filled
    return counts[0], counts[255]


def base_and_dots(doc, kinds):
    lines = collect_strokes(doc.objects)
    base, dots = Counter(), []
    for kind, line in zip(kinds, lines, strict=True):
        if kind == "E":
            continue
        pts = tuple(line.points)
        base[kind, min(pts, pts[::-1])] += 1  # 允许换序和反向走笔
        if kind == "N" and len(pts) > 10 and pts[0] != pts[-1]:
            # 两个外侧实心端子的填充从圆心出发，连接线也以圆心为端点。
            xs, ys = zip(*pts)
            if 0.8 < max(xs) - min(xs) < 1.8 and 0.8 < max(ys) - min(ys) < 1.8:
                dots.append((pts[0][0], 210 - pts[0][1]))
    assert len(dots) == 2 and abs(math.dist(*dots) - 80) < 0.001
    return base, sorted(dots)


def check_image(image):
    expected = {
        "Bb": ((52, 71.5, 60, 79.4), (2, 3)),
        "0": ((62, 71.5, 67, 79.4), (1, 1)),
        "8": ((77, 82.2, 81.8, 90.6), (1, 2)),
        "6.09": ((92, 82.2, 106, 90.6), (4, 3)),
        "空心端子": ((72, 95, 76, 99), (0, 1)),
    }
    for name, (box, want) in expected.items():
        got = components(image, box)
        assert got == want, f"{name} 墨块与白区数量 {got}，预期 {want}"


def inspect(repo, out):
    checker = runpy.run_path(str(repo / "scripts/check-writerstudio.py"))
    assert writerstudio.__version__ == "0.4.5"
    print("WriterStudio 0.4.5", "原生加速" if _native.is_available() else "Python")
    first, extra = None, -1
    for name, label in MODES:
        doc, meta = checker["roundtrip"](out / (name + ".wsproj"))
        assert doc.page_count == 1 and (doc.page.width, doc.page.height) == (148, 210)
        assert meta["mode"] == "hybrid" and meta["pen_mm"] == 0.35 and meta["compensation"] == name
        kinds = meta["pages"][0]["stroke_kinds"]
        base, dots = base_and_dots(doc, kinds)
        first = first or base
        assert base == first and kinds.count("E") > extra
        extra = kinds.count("E")
        job = checker["replay"](doc, 0)
        played = parse_gcode(job.lines)
        points = [p for stroke in played.strokes for p in stroke.points]
        xs, ys = zip(*points)
        margins = min(xs) - .175, min(ys) - .175, 148 - max(xs) - .175, 210 - max(ys) - .175
        assert min(margins) > 32
        centers = [min(points, key=lambda p: math.dist(p, dot)) for dot in dots]
        assert all(math.dist(a, b) < .001 for a, b in zip(dots, centers))
        assert abs(math.dist(*centers) - 80) < .001
        page = plot(played.strokes)
        check_image(page)
        print(f"{name}  工程 {len(kinds)} 笔（原生 {kinds.count('N')}，中心线 {kinds.count('C')}，补线 {extra}）")
        print(f"默认回放 {job.stroke_count} 笔，落笔 {job.draw_length:.1f} mm，空程 {job.travel_length:.1f} mm")
        print("左上右下留白（mm）", *(round(m, 3) for m in margins))
        print(f"圆心（mm）{centers}，间距 {math.dist(*centers):.6f} mm")
        yield name, label, job, page, kinds


def board(repo, out):
    image = Image.new("RGB", (2120, 1080), "#f2f5f4")
    draw = ImageDraw.Draw(image)

    def text(x, y, line, size=25, bold=False, color="#466061", anchor="lm"):
        font = ImageFont.truetype(FONT.format("Bold" if bold else "Regular"), size, index=2)
        draw.text((x, y), line, fill=color, font=font, anchor=anchor)

    def panel(i, label, caption, page, scale):
        left = 36 + i * 516
        text(left + 8, 149, label, 32, True, "#126963")
        text(left + 488, 150, caption, 24, False, "#394f52", "rm")
        for y, box, size in [
            (190, (27, 26, 119, 110), (496, 453)),
            (731, (76.5, 79.5, 107.5, 94.0), (496, 232)),
        ]:
            region = crop(page, box, scale).resize(size, Image.Resampling.LANCZOS)
            image.paste(region, (left, y))

    text(42, 60, "A5 试笔  /  同一页，三档粗细补偿", 43, True, "#183539")
    text(2076, 62, "混合笔路    ·    0.35 mm    ·    WriterStudio 0.4.5 默认离线回放", 28, anchor="rm")
    draw.line((36, 105, 2084, 105), fill="#bcccca", width=2)
    source = Image.open(out / "paper.png")
    assert source.mode == "RGBA" and source.size == (1480, 2100)
    assert source.getchannel("A").getextrema() == (0, 255)
    panel(0, "原稿", "Panache    148 × 210 mm", Image.alpha_composite(
        Image.new("RGBA", source.size, "white"), source).convert("RGB"), 10)
    measurements = []
    for i, (name, label, job, page, kinds) in enumerate(inspect(repo, out), 1):
        measurements.append(f"| [{label}]({name}.wsproj) | {len(kinds)} | {job.stroke_count} | "
                            f"{job.draw_length / 1000:.2f} m | {job.travel_length / 1000:.2f} m |")
        panel(i, label, f"{job.stroke_count} 笔    落笔 {job.draw_length / 1000:.2f} m", page, PX)
    text(42, 685, "同一处放大", 28, True, "#183539")
    text(230, 685, "看 8 的两个孔、6.09 的小数点和手绘格线。")
    text(42, 1018, "上排裁去纸边留白。三档回放中两实心圆的中心距均为 80.00 mm。", 25)
    text(2074, 1018, "回放按圆笔绘制，未模拟纸张洇墨。", 25, anchor="rm")
    image.save(out / "comparison.png", optimize=True)
    template = Path(__file__).with_name("README.md.in").read_text(encoding="utf-8")
    (out / "README.md").write_text(template.format(
        measurements="\n".join(measurements), native=kinds.count("N"), traced=kinds.count("C")
    ), encoding="utf-8")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("复验需要启用断言")
    board(*map(Path, sys.argv[1:]))
