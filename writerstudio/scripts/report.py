"""Replay the Panache fixtures with WriterStudio 0.4.5, offline, at its defaults."""
from collections import Counter
from functools import lru_cache
from itertools import pairwise
from math import dist
from pathlib import Path
import sys

from PIL import Image, ImageDraw, ImageFont
from writerstudio.project import load_project
from writerstudio.machine.gcode_gen import generate_from_document
from writerstudio.machine.gcode_parser import parse_gcode

BEFORE = Path("before")
AFTER = Path("after")
SCALE = 148 / 640
PAGE_H = 540 * SCALE


def region(line):
    # There are three separate rows in these fixtures. The controller
    # coordinates are measured down from the upper edge of the sheet.
    y = line[0][1] / SCALE
    return 0 if y < 145 else 1 if y < 224 else 2


@lru_cache(maxsize=240)
def replay(stage, name, mode="H"):
    f = stage / f"{name}.{mode}.wsproj"
    document = load_project(f).document
    assert len(document.pages) == 1
    page = document.pages[0]
    assert abs(page.page.height - PAGE_H) < .0001
    assert page.page.width == 148
    job = generate_from_document(document)
    parsed = parse_gcode(job.lines)
    assert parsed.stroke_count == job.stroke_count
    paths = tuple(tuple(s.points) for s in parsed.strokes)
    assert paths
    for s in paths:
        assert all(0 <= x <= 148 and 0 <= y <= PAGE_H for x, y in s)
    return paths


def length(paths):
    return sum(dist(a, b) for path in paths for a, b in pairwise(path))


def rows(paths):
    return tuple(tuple(p for p in paths if region(p) == k) for k in range(3))


def geometry(stage, name, mode, row):
    import json
    f = stage / f"{name}.{mode}.wsproj"
    data = json.loads(f.read_bytes())
    paths = [tuple((x, PAGE_H-y) for x, y in s['pts'])
             for s in data['doc']['objects'][0]['strokes']]
    return Counter(rows(paths)[row])


def verify():
    counts = Counter()
    names = sorted(p.stem for p in BEFORE.glob("*.png"))
    assert len(names) == 51
    assert names == sorted(p.stem for p in AFTER.glob("*.png"))
    for name in names:
        assert (BEFORE / f"{name}.png").read_bytes() == (AFTER / f"{name}.png").read_bytes(), name
        counts["same PNG"] += 1
        no_change = name.endswith(("-off", "-control", "-normal")) or name in (
            "hidden-thin", "fade-0", "fade-1")
        matrix = name.startswith(("main-", "split-", "latin-"))
        for mode in ("H", "C"):
            a = replay(BEFORE, name, mode)
            b = replay(AFTER, name, mode)
            counts["replayed projects"] += 2
            if no_change:
                file = f"{name}.{mode}.wsproj"
                assert (BEFORE / file).read_bytes() == (AFTER / file).read_bytes(), file
                counts["same control files"] += 1
            if matrix:
                targets = [2]
                if name.endswith("-digit"):
                    targets.append(1)
                if name.endswith("-latin"):
                    targets.append(0)
                for k in targets:
                    assert geometry(BEFORE, name, mode, k) == geometry(AFTER, name, mode, k), (name, k)
                    counts["same Chinese rows" if k == 2 else "same non-target rows"] += 1
            if name in ("fade-0", "fade-1"):
                alpha = Image.open(BEFORE / f"{name}.png").getchannel("A")
                assert alpha.crop((0, 0, alpha.width, 145)).getextrema()[1] == 0
                assert not rows(b)[0]
            # These are not universal limits. They refer to the three reference lines.
            if name in ("split-true-both", "split-true-faded"):
                assert length(rows(b)[0]) > 130 and length(rows(b)[1]) > 100
            if name in ("flow-thin", "table-thin"):
                assert length(b) > .9 * length(replay(BEFORE, name.replace("thin", "normal"), mode))
            def lengths(paths):
                return " ".join(f"{length(group):8.3f}" for group in (paths, *rows(paths)))
            print(f"{name:<21} {mode} {lengths(a)}  ->  {lengths(b)}")
    print(dict(counts))


def chart():
    # Draw only parsed default paths. Do not rescale dark pixels from a PNG.
    factor = 3
    page = Image.new("RGB", (1550 * factor, 1530 * factor), "#eff3f2")
    draw = ImageDraw.Draw(page)
    ink, old, new = "#203c50", "#aa432f", "#116a58"

    def point(x, y):
        return round(x * factor), round(y * factor)

    @lru_cache(None)
    def font(size, bold):
        stem = "Bold" if bold else "Regular"
        return ImageFont.truetype("NotoSansCJK-" + stem + ".ttc", size * factor, index=2)

    def label(x, y, string, size=23, color=ink, bold=False):
        draw.text(point(x, y), string, font=font(size, bold), fill=color, anchor="lm")

    label(39, 59, "独立调细后，数字和英文还能写全吗？", 44, bold=True)
    label(42, 115, "神韵英子楷书 + Handlee   /   46 px   /   148 mm 宽   /   混合笔路   /   关闭补偿", 24)
    labels = ["英数未单独调细", "英数各调细 2 px · 修复前", "英数各调细 2 px · 修复后"]
    for i, text in enumerate(labels):
        label(49 + i * 497, 176, text, 28, [ink, old, new][i], True)
    for k, (title, normal, thin, top) in enumerate([
        ("正文，前两行分别是 0123456789 和 ABCDEF", "split-true-off", "split-true-both", 18),
        ("整页另调细 2 px，墨迹浓度 45%", "split-true-control", "split-true-faded", 18),
        ("表格内的数字和英文，保留原生格线", "table-normal", "table-thin", 10),
    ]):
        y = 228 + k * 405
        label(44, y, title, 24, bold=True)
        for j, (stage, name) in enumerate([(BEFORE, normal), (BEFORE, thin), (AFTER, thin)]):
            x = 36 + 497 * j
            color = [ink, old, new][j]
            paths = replay(stage, name)
            draw.rounded_rectangle([point(x, y + 27), point(x + 479, y + 373)], radius=17*factor, fill="white")
            mm = 5.7
            for path in paths:
                pts = [point(x + 46 + (a - 15) * mm, y + 40 + (b - top) * mm) for a, b in path]
                width = max(1, round(.35 * mm * factor))
                draw.line(pts, width=width, fill=color, joint="curve")
                r = width / 2
                for px, py in (pts[0], pts[-1]):
                    draw.ellipse([px-r, py-r, px+r, py+r], fill=color)
            draw.line([point(x + 18, y + 332), point(x + 458, y + 332)], width=factor, fill="#d3e2df")
            if k < 2:
                digits, latin, _ = map(length, rows(paths))
                info = f"数字 {digits:.2f} mm   ·   英文 {latin:.2f} mm"
            else:
                info = f"全页 {length(paths):.2f} mm   ·   {len(paths)} 笔"
            label(x + 24, y + 352, info, 21, color, True)
    label(43, 1460, "按 WriterStudio 0.4.5 默认设置离线生成并回读。色彩用于区分组别，长度为落笔距离。", 23)
    label(43, 1500, "同一比例放大局部，模拟 0.35 mm 圆笔。未连接设备。", 21)
    page.resize((1550, 1530), Image.Resampling.LANCZOS).save("comparison.png")


if __name__ == "__main__":
    if "--plot-only" not in sys.argv:
        verify()
    chart()
