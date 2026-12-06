# /// script
# requires-python = ">=3.11"
# dependencies = ["mcp>=1.12,<2", "pillow"]
# ///
"""Compare loose Greek forms in real notes and prepare unlabelled reading sheets."""
import argparse
import asyncio
import json
import os
import random
from pathlib import Path
from tempfile import TemporaryDirectory

from PIL import ImageFont

from greek_writing_atlas import glyph_tiles, heading, put_ink
from math_writing_samples import FONTS, render
from mcp_client import isolated_session


NOTES = [
    ("阻尼振动", r"$x(t)=A e^{-\beta t}\cos(\omega t+\theta_0)$"),
    ("频率与周期", r"$\omega=2\pi f,\quad T=\frac{2\pi}{\omega}$"),
    ("经过半个周期", r"$\theta(t+\frac{\pi}{\omega})=\theta(t)+\pi$"),
    ("同一行的重复笔形", "β β β β    π π π π    ω ω ω ω    θ θ θ θ"),
]
LETTERS = "βπωθϐϖϑυμψφδ"
SEED = 23


async def collect(binary, font, size):
    with TemporaryDirectory() as directory:
        async with isolated_session(binary, Path(directory)) as (client, _):
            rows = []
            for _, source in NOTES:
                mask = (await render(client, source, font, size, "loose", SEED)).getchannel("A")
                rows.append(mask.crop(mask.getbbox()))
            tiles, _ = await glyph_tiles(client, font, size, "loose")
            lesson = "\n\n".join(f"{caption}　{source}" for caption, source in NOTES[:3])
            page = await render(client, lesson, font, size, "loose", SEED, line_spacing=round(size * 1.75))
            note = page.getchannel("A")
    return rows, tiles, note.crop(note.getbbox())


def stacked(path, before, after, title, caption, label_font):
    width = max(610, before.width + 74, after.width + 74)
    sheet, draw = heading(width, before.height + after.height + 211, title, caption, label_font)
    y = 96
    for title, note in (("上一版潦草", before), ("本版潦草", after)):
        draw.line((18, y, width - 18, y), fill="#c8d3d2")
        draw.text((24, y + 7), title, font=label_font(17), fill="#486066")
        sheet.paste("#242424", (28, y + 39), note)
        y += note.height + 57
    sheet.save(path)


def comparison(path, before, after, face, size, label_font, swaps=None):
    blind = swaps is not None
    col = max(352, max(im.width for im in before + after) + 65)
    heights = [max(a.height, b.height) + 67 for a, b in zip(before, after)]
    title = "两种课堂笔迹" if blind else "连续写下振动与相位"
    sub = ("各行独立换边。可选 A、B、相近或难以判断，并记下误读。" if blind else
           f"{face} · {size} px · 两列均为潦草 · 同种子、同字距，关闭整字抖动。")
    sheet, draw = heading(2 * col, 103 + sum(heights), title, sub, label_font)
    y = 98
    for index, (left, right, height) in enumerate(zip(before, after, heights)):
        draw.line((18, y, sheet.width - 18, y), fill="#c8d3d2")
        images = [left, right] if not blind or not swaps[index] else [right, left]
        for j, im in enumerate(images):
            x = j * col + 23
            label = (f"{index + 1} · {'AB'[j]}" if blind else
                     f"{NOTES[index][0]} · {('上一版', '本版')[j]}")
            draw.text((x, y + 6), label, font=label_font(16), fill="#486066")
            sheet.paste("#242424", (x, y + 37), im)
        y += height
    sheet.save(path)


def transcription(path, rows, tiles, order, label_font):
    width = max(610, max(im.width for im in rows[:3]) + 62)
    heights = [im.height + 32 for im in rows[:3]]
    top = 102 + sum(heights)
    cell = (width - 38) // 6
    sheet, draw = heading(width, top + 174, "数学笔记抄读",
                          "按行写出公式，再逐个抄下单字。拿不准时可记录第一读法和备选。", label_font)
    y = 94
    for i, (mask, height) in enumerate(zip(rows[:3], heights)):
        draw.line((18, y, width - 18, y), fill="#c8d3d2")
        draw.text((19, y + 9), str(i + 1), font=label_font(15), fill="#486066")
        sheet.paste("#242424", (44, y + 11), mask)
        y += height
    for i, c in enumerate(order):
        x, y = 19 + (i % 6) * cell, top + (i // 6) * 80
        draw.line((x, y, x + cell - 8, y), fill="#c8d3d2")
        draw.text((x, y + 5), str(i + 1), font=label_font(13), fill="#486066")
        put_ink(sheet, tiles[c], (x + cell // 2, y + 43))
    sheet.save(path)


async def run(args):
    fonts = Path(__file__).resolve().parents[3] / "assets/font_assets"
    os.environ["PANACHE_FONT_DIR"] = str(fonts)
    os.environ["PANACHE_MARKDOWN_WORKER"] = str(args.worker.resolve(strict=True))
    args.output.mkdir(parents=True, exist_ok=True)
    previous = args.previous.resolve(strict=True)
    candidate = args.candidate.resolve(strict=True)

    def label_font(px):
        return ImageFont.truetype(str(fonts / "霞鹜文楷.ttf"), px)

    report = {}
    for font, size in FONTS[:2]:
        (before, _, old_note), (after, tiles, new_note) = await asyncio.gather(
            collect(previous, font, size), collect(candidate, font, size))
        changed = [a.size != b.size or a.tobytes() != b.tobytes() for a, b in zip(before, after)]
        rng = random.Random(901 + size)
        swaps = [False, True, False, True]
        rng.shuffle(swaps)
        order = list(LETTERS)
        rng.shuffle(order)
        face = Path(font).stem
        stacked(args.output / f"notes-{size}-page.png", old_note, new_note, "振动课笔记",
                f"{face} · {size} px · 两次均整稿导出，图中保持原始字距和行距。", label_font)
        stacked(args.output / f"notes-{size}-repeat.png", before[-1], after[-1], "一行连写四次",
                f"{face} · {size} px · 同一行依次写 β、π、ω、θ，每字四遍。", label_font)
        comparison(args.output / f"notes-{size}.png", before, after, face, size, label_font)
        comparison(args.output / f"notes-{size}-blind.png", before, after, face, size, label_font, swaps)
        transcription(args.output / f"notes-{size}-read.png", after, tiles, order, label_font)
        report[str(size)] = {"font": font, "changed_rows": changed, "new_side": ["A" if s else "B" for s in swaps],
                             "letters": "".join(order), "source": [source for _, source in NOTES], "seed": SEED}
    (args.output / "notes-key.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n",
                                                encoding="utf-8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("previous", "candidate", "worker", "output"):
        parser.add_argument(key, type=Path)
    asyncio.run(run(parser.parse_args()))
