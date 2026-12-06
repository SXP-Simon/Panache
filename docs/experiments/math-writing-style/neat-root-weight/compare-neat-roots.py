"""Export neat-mode roots through two actual MCP binaries and compare their JSON/PNGs.

python compare-neat-roots.py --repo . --old BASELINE --new CANDIDATE --out evidence
Optional: omit --new to prepare the baseline. Requires Pillow and mcp (1.x).
"""
import argparse
import asyncio
import hashlib
import json
import math
import os
import sys
from pathlib import Path
from tempfile import TemporaryDirectory
from statistics import median

from PIL import Image, ImageDraw, ImageFont


FORMULAS = {
    "fraction": r"$\frac{dx}{\sqrt{1-\frac{1}{2}\sin^2{x}}}$",
    "short": r"$\sqrt{x}$",
    "squares": r"$\sqrt{x^2+y^2}$",
}
FONTS = [("liguofu46", "李国夫手写体", 46), ("qingye22", "青叶手写体", 22)]
PAPER = {"width": 1450, "height": 600, "left_margin": 46, "right_margin": 32,
         "top_margin": 35, "bottom_margin": 30, "line_spacing": 95, "paper": "plain"}


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def vertical_runs(alpha, x):
    # Integrate along one column. A gap under 6% opacity separates two strokes.
    runs = []
    run = []
    for y in range(alpha.height):
        value = alpha.getpixel((x, y))
        if value >= 16:
            run.append((y, value / 255))
        elif run:
            runs.append(run)
            run = []
    if run:
        runs.append(run)
    return runs


def normal_scale(position, centers):
    # Cross-sections perpendicular to the horizontal/vertical image axes
    # overestimate stroke width by sqrt(1+slope^2); estimate the line locally.
    px = sum(position) / len(position)
    py = sum(centers) / len(centers)
    slope = sum((x-px) * (y-py) for x, y in zip(position, centers)) / sum((x-px)**2 for x in position)
    return slope, math.hypot(1, slope)


# Pixel coordinates on the tightly cropped exports. Each rectangle lies on
# the straight part of the rising arm, clear of its hook, shoulder and body.
# Checked against the overlay and individual rows at both testing sizes.
SHAFT_BOXES = {
    ("liguofu46", "fraction"): (11, 43, 21, 57),
    ("liguofu46", "short"): (9, 8, 20, 19),
    ("liguofu46", "squares"): (9, 7, 21, 24),
    ("qingye22", "fraction"): (6, 19, 13, 27),
    ("qingye22", "short"): (4, 4, 11, 9),
    ("qingye22", "squares"): (4, 4, 11, 13),
}


def measure_shaft(image, box):
    alpha = image.getchannel("A")
    x0, y0, x1, y1 = box
    widths, centers = [], []
    for y in range(y0, y1):
        assert alpha.getpixel((x0, y)) < 16 and alpha.getpixel((x1-1, y)) < 16, (box, y)
        row = [(x, alpha.getpixel((x, y))/255) for x in range(x0, x1) if alpha.getpixel((x,y)) >= 16]
        assert row and len(row) == row[-1][0] - row[0][0] + 1, (box, y, row)
        width = sum(a for _, a in row)
        widths.append(width)
        centers.append(sum(x*a for x,a in row)/width)
    slope, scale = normal_scale(range(y0, y1), centers)
    return {"crop_box_xyxy_half_open": box, "dx_dy": round(slope, 4),
            "median_normal_alpha_width_px": round(median(widths) / scale, 3)}


def measure(image, case):
    # In the right-hand part of this *specific formula* there is no dx above
    # the outer fraction bar. Its first two runs are the fraction bar and roof.
    # For simple roots the top run is the roof. Nothing is inferred from OCR.
    alpha = image.getchannel("A")
    count = 2 if case == "fraction" else 1
    start, stop = round(0.68 * alpha.width), round(0.82 * alpha.width)
    measured = [[] for _ in range(count)]
    for x in range(start, stop + 1):
        runs = vertical_runs(alpha, x)
        assert len(runs) >= count
        for i, run in enumerate(runs[:count]):
            opacity = sum(a for _, a in run)
            center = sum(y * a for y, a in run) / opacity
            measured[i].append((x, center, opacity))
    names = ["fraction_bar", "roof"] if count == 2 else ["roof"]
    result = {}
    for name, values in zip(names, measured):
        xs, ys, widths = zip(*values)
        assert max(ys) - min(ys) < 0.08 * (stop - start) + 1.5, (name, ys)
        key = len(values) // 2
        slope, scale = normal_scale(xs, ys)
        result[name] = {"columns": [start, stop], "mark_xy": [xs[key], ys[key]],
                        "dy_dx": round(slope, 4), "median_alpha_width_px": round(median(widths), 3),
                        "median_normal_alpha_width_px": round(median(widths)/scale, 3)}
    return result


def white(ink):
    canvas = Image.new("RGB", ink.size, "white")
    canvas.paste(ink, (0, 0), ink.getchannel("A"))
    return canvas


def compare(repo, out):
    fonts = repo / "assets/font_assets/霞鹜文楷.ttf"
    def font(size):
        return ImageFont.truetype(str(fonts), size)
    def label(draw, x, y, string, size=18, color="#253b43"):
        draw.text((x, y), string, fill=color, font=font(size))

    manifest = {}
    for group, name, size in FONTS:
        samples = {(case, version): Image.open(out / version / f"{group}-{case}.png").convert("RGBA")
                   for case in FORMULAS for version in ("old", "new")}
        for (case, version), im in samples.items():
            rows = measure(im, case)
            rows["shaft"] = measure_shaft(im, SHAFT_BOXES[group, case])
            rows["shaft_over_roof"] = round(rows["shaft"]["median_normal_alpha_width_px"]
                                            / rows["roof"]["median_normal_alpha_width_px"], 3)
            manifest[f"{group}/{version}/{case}"] = rows
        max_ink_heights = [max(samples[case, v].height for v in ("old", "new")) for case in FORMULAS]
        sheet = Image.new("RGB", (1140, 800 + 4 * sum(max_ink_heights)), "white")
        draw = ImageDraw.Draw(sheet)
        label(draw, 24, 14, f"工整模式的根号  ·  {name} {size} px", 28)
        label(draw, 25, 58, "同一个种子 23，保留默认笔迹扰动。两列均来自草稿的 PNG 导出。", 17)
        for x, title in [(25, "修改前"), (590, "修改后")]:
            label(draw, x, 96, title, 23)
        y = 148
        for case, title in [("fraction", "原题分式"), ("short", "短根式  √x"), ("squares", "长根式  √(x² + y²)")]:
            draw.line((24, y - 8, 1116, y - 8), fill="#b8c8ce")
            label(draw, 25, y + 1, title, 19)
            y += 36
            biggest = max(samples[case, v].height for v in ("old", "new"))
            for x, v in [(25, "old"), (590, "new")]:
                im = white(samples[case, v])
                sheet.paste(im, (x, y))
                label(draw, x + im.width + 18, y + (biggest - 20) // 2, "原尺寸  1×", 15)
            y += biggest + 18
            for x, v in [(25, "old"), (590, "new")]:
                src = samples[case, v]
                im = white(src)
                measurements = manifest[f"{group}/{v}/{case}"]
                # Both columns have the same nearest-neighbor enlargement.
                # No resampling of the original ink takes place.
                factor = 3
                expanded = im.resize((factor * im.width, factor * im.height), Image.Resampling.NEAREST)
                sheet.paste(expanded, (x, y))
                if case == "fraction":
                    # Use an outboard leader: it never paints over a source pixel.
                    for idx, (mark, display, color) in enumerate([
                        ("fraction_bar", "分数线", "#88431c"), ("roof", "根顶线", "#1c607a")]):
                        _, at = measurements[mark]["mark_xy"]
                        # The source can be slanted. Follow the same separate
                        # run almost to its right endpoint before drawing the key.
                        alpha = src.getchannel("A")
                        for xx in range(round(alpha.width * .76), alpha.width):
                            nearby = []
                            for run in vertical_runs(alpha, xx):
                                weight = sum(a for _, a in run)
                                cy = sum(yy*a for yy, a in run) / weight
                                if abs(cy-at) <= 2:
                                    nearby.append(cy)
                            if not nearby:
                                break
                            at = min(nearby, key=lambda cy: abs(cy-at))
                        py = y + round(factor * (at + 0.5))
                        lx = x + expanded.width + 4
                        dy = -9 if idx == 0 else 9
                        draw.line([(lx,py), (lx+7,py), (lx+15,py+dy), (lx+20,py+dy)], fill=color, width=2)
                        label(draw, lx + 23, py + dy - 10, display, 15, color)
            y += biggest * 3 + 16
            if case == "fraction":
                label(draw, 25, y - 4, "放大 3×  ·  右侧引线标出两条横笔", 14)
                y += 22
            for x, v in [(25, "old"), (590, "new")]:
                ink = manifest[f"{group}/{v}/{case}"]
                line = (f"上升臂 {ink['shaft']['median_normal_alpha_width_px']:.2f} px    "
                        f"根顶 {ink['roof']['median_normal_alpha_width_px']:.2f} px    "
                        f"上升臂 / 根顶  {ink['shaft_over_roof']:.2f}")
                label(draw, x, y + 1, line, 16)
            y += 42
            if group == 'liguofu46' and case == 'fraction':
                sheet.crop((0, 0, sheet.width, y)).save(out / 'original-fraction.png', optimize=True)
        label(draw, 25, y + 1, "笔宽取自原尺寸导出。沿垂直于笔画方向计算等效黑墨宽度，报告每条笔画采样区的中位数。", 15)
        sheet.crop((0, 0, sheet.width, y + 35)).save(out / f"neat-roots-{group}.png", optimize=True)
        overlay = Image.new("RGB", (1140, 350 + 3 * sum(max_ink_heights)), "white")
        marker = ImageDraw.Draw(overlay)
        label(marker, 25, 12, f"笔宽采样位置  ·  {name} {size} px", 25)
        label(marker, 25, 52, "绿框取根钩上升臂的中段，蓝框取根顶线。每张图放大 3×。", 17)
        for px, version in [(25, "修改前"), (590, "修改后")]:
            label(marker, px, 87, version, 19)
        y = 126
        for case, title in [("fraction","原题分式"), ("short","短根式"), ("squares","长根式")]:
            label(marker, 25, y, title, 16)
            y += 27
            for x, v in [(25, "old"), (590, "new")]:
                im = white(samples[case, v])
                overlay.paste(im.resize((3*im.width,3*im.height),Image.Resampling.NEAREST), (x,y))
                values = manifest[f"{group}/{v}/{case}"]
                x0,y0,x1,y1 = values["shaft"]["crop_box_xyxy_half_open"]
                marker.rectangle((x+3*x0-1,y+3*y0-1,x+3*x1,y+3*y1), outline="#198358", width=1)
                roof = values["roof"]
                x0,x1 = roof["columns"]
                _,mid = roof["mark_xy"]
                half = math.ceil(roof["median_normal_alpha_width_px"] / 2) + 1
                marker.rectangle((x+3*x0-1,y+3*(mid-half)-1,x+3*(x1+1),y+3*(mid+half+1)), outline="#166c97", width=1)
            y += 3*max(samples[case,v].height for v in ("old","new")) + 18
        overlay.crop((0,0,overlay.width,y+6)).save(out / f"sampling-{group}.png",optimize=True)
    (out / "line-measurements.json").write_text(json.dumps(manifest, indent=2), encoding="utf8")


async def export(binary, destination):
    from mcp_client import call, isolated_session
    from math_writing_samples import export_image

    destination.mkdir(exist_ok=True, parents=True)
    manifest = {"binary_sha256": digest(binary), "seed": 23, "paper": PAPER, "formulas": FORMULAS,
                "writing_style": "neat", "fonts": FONTS, "renders": {}}
    with TemporaryDirectory() as td:
        async with isolated_session(binary, Path(td)) as (client, _):
            for group, font, size in FONTS:
                for case, formula in FORMULAS.items():
                    stem = f"{group}-{case}"
                    result = await call(client, "save_section", markdown=formula, style={
                        "font": font + ".ttf", "font_size": size, "seed": 23,
                        "math_writing_style": "neat", "transparent_background": True})
                    draft = result.structuredContent["draft_id"]
                    tuned = await call(client, "tune_handwriting", draft_id=draft,
                                       expected_revision=1, changes=PAPER)
                    page = await export_image(client, draft, tuned.structuredContent["revision"])
                    bounds = page.getchannel("A").getbbox()
                    path = destination / (stem + ".png")
                    page.crop(bounds).save(path)
                    manifest["renders"][stem] = {"png_sha256": digest(path), "bounds": bounds}
    (destination / "renders.json").write_text(json.dumps(manifest, indent=2, ensure_ascii=False), encoding="utf8")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ["repo", "old", "out", "new"]:
        parser.add_argument("--" + name, type=Path, required=name != "new")
    args = parser.parse_args()
    repo = args.repo.resolve()
    sys.path.insert(0, str(repo / "crates/panache-mcp/tests"))
    os.environ["PANACHE_MARKDOWN_WORKER"] = str(repo / "app/web/prepare-text-worker.js")
    os.environ["PANACHE_FONT_DIR"] = str(repo / "assets/font_assets")
    asyncio.run(export(args.old.resolve(strict=True), args.out / "old"))
    if args.new:
        asyncio.run(export(args.new.resolve(strict=True), args.out / "new"))
        compare(repo, args.out)


if __name__ == "__main__":
    main()
