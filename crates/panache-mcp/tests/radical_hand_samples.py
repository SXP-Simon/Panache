# /// script
# requires-python = ">=3.11"
# dependencies = ["mcp>=1.12,<2", "pillow"]
# ///
"""Export identical radical exercises from two MCP versions using their loose hand."""
import argparse
import asyncio
import json
import os
from pathlib import Path
from tempfile import TemporaryDirectory

from PIL import Image, ImageDraw, ImageFont

from math_writing_samples import EXAMPLES, FONTS, render
from mcp_client import isolated_session

SIMPLE = r"$\sqrt{x^2+y^2}$"
CASES = [
    ("短根", r"$\sqrt{x}$"),
    ("分母中的长根", EXAMPLES["radical"]),
    ("三次根和嵌套根", EXAMPLES["nested"]),
    ("独立根号", "√   ∛   ∜"),
]
LABEL_FONT = Path(__file__).resolve().parents[3] / "assets/font_assets/霞鹜文楷.ttf"


async def export_rows(binary, rows):
    crops = []
    with TemporaryDirectory() as directory:
        async with isolated_session(binary.resolve(strict=True), Path(directory)) as (client, _):
            for _, formula, font, size, seed in rows:
                image = await render(client, formula, font, size, "loose", seed)
                crops.append(image.crop(image.getchannel("A").getbbox()))
    return crops


def write_comparison(path, title, rows, before, after, zoom):
    # Enlarge the short examples by an integer factor to show the original pixels.
    label = ImageFont.truetype(str(LABEL_FONT), 19)
    heading = ImageFont.truetype(str(LABEL_FONT), 26)
    gutter = max(165, max(round(label.getlength(row[0])) for row in rows) + 38)
    width = max(220, max(im.width for im in before + after) * zoom + 32)
    row_heights = [max(left.height, right.height) * zoom + 22 for left, right in zip(before, after)]
    sheet = Image.new("RGB", (gutter + 2 * width, 85 + sum(row_heights)), "white")
    draw = ImageDraw.Draw(sheet)
    draw.text((16, 8), title, font=heading, fill="#20383b")
    for i, name in enumerate(("上一版潦草", "本版潦草")):
        draw.text((gutter + i * width, 50), name, font=label, fill="#264346")
    y = 80
    for row, left, right, height in zip(rows, before, after, row_heights):
        draw.line((14, y, sheet.width - 14, y), fill="#d4dcdd")
        draw.text((16, y + (height - 24) // 2), row[0], font=label, fill="#314548")
        for i, im in enumerate((left, right)):
            ink = im.resize((im.width * zoom, im.height * zoom), Image.Resampling.NEAREST)
            sheet.paste(ink, (gutter + i * width, y + (height - ink.height) // 2), ink)
        y += height
    sheet.save(path)


def measure_simple_root(image):
    mask = image.getchannel("A").point(lambda a: 255 if a >= 96 else 0)
    top = mask.getbbox()[1]
    start = next(x for x in range(mask.width) if mask.getpixel((x, top)))
    # In this exercise the first ink row belongs to the roof. Keep only the
    # root so the plus, superscripts and letters cannot change the measurement.
    ink = {(start, top)}
    pending = list(ink)
    while pending:
        x, y = pending.pop()
        for nx in range(max(0, x - 1), min(mask.width, x + 2)):
            for ny in range(max(0, y - 1), min(mask.height, y + 2)):
                if (nx, ny) not in ink and mask.getpixel((nx, ny)):
                    ink.add((nx, ny))
                    pending.append((nx, ny))
    left, right = min(x for x, _ in ink), max(x for x, _ in ink)
    def center(column):
        ys = [y for x, y in ink if x == column]
        return (min(ys) + max(ys)) / 2
    roof = [center(x) for x in range(left + int(0.38 * (right - left)), right - 2)]
    return {"foot_drop_px": max(y for _, y in ink) - center(left),
            "roof_range_px": max(roof) - min(roof), "roof_rise_px": roof[0] - roof[-1]}


async def run(args):
    os.environ["PANACHE_FONT_DIR"] = str(LABEL_FONT.parent)
    os.environ["PANACHE_MARKDOWN_WORKER"] = str(args.worker.resolve(strict=True))
    args.output.mkdir(parents=True, exist_ok=True)
    font, size = FONTS[0]
    # For this exercise these seeds reach the four cached hands.
    hands = [(f"种子 {seed} · {size} px", SIMPLE, font, size, seed) for seed in (1, 2, 3, 5)]
    contexts = [(f"{name} · {px} px", formula, face, px, 23)
                for face, px in FONTS[:2] for name, formula in CASES]
    rows = hands + contexts
    previous, candidate = await asyncio.gather(*(export_rows(bin_path, rows)
                                                for bin_path in (args.previous, args.candidate)))
    for row, left, right in zip(rows, previous, candidate):
        assert left.size != right.size or left.tobytes() != right.tobytes(), row
    measurements = {row[-1]: {"previous": measure_simple_root(old), "current": measure_simple_root(new)}
                    for row, old, new in zip(hands, previous, candidate)}
    roofs = [v["current"] for v in measurements.values()]
    assert sum(v["roof_range_px"] <= 1 for v in roofs) == 2, measurements
    assert any(v["roof_rise_px"] >= 3 for v in roofs), measurements
    assert any(1 < v["roof_range_px"] < 3 for v in roofs), measurements
    (args.output / "radical-measurements.json").write_text(
        json.dumps(measurements, indent=2) + "\n", encoding="utf-8")
    write_comparison(args.output / "radical-hands.png", "同一个根号，四次落笔（放大两倍）",
                     hands, previous[:len(hands)], candidate[:len(hands)], 2)
    write_comparison(args.output / "radical-contexts.png", "不同长度、根指数和嵌套（原尺寸）",
                     contexts, previous[len(hands):], candidate[len(hands):], 1)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("previous", "candidate", "worker", "output"):
        parser.add_argument(name, type=Path)
    asyncio.run(run(parser.parse_args()))
