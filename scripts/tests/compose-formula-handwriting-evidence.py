"""Arrange real formula renderer pages without retouching them (requires Pillow).

Usage: python compose-formula-handwriting-evidence.py EVIDENCE_DIR
Builds baseline/current contact sheets and per-case comparisons when both exist.
"""
import hashlib
import json
import re
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

REPO = Path(__file__).resolve().parents[2]
FONT = REPO / "assets/font_assets/霞鹜文楷.ttf"


def display_version(value):
    """Keep full revisions in manifests while preventing figure-label overflow."""
    return value[:8] if re.fullmatch(r"[0-9a-fA-F]{7,40}", value) else value


def read_records(directory):
    result = {}
    for path in sorted(directory.glob("*/*/manifest.json")):
        record = json.loads(path.read_text(encoding="utf-8"))
        assert hashlib.sha256((path.parent / "source.txt").read_bytes()).hexdigest() == record["source_sha256"]
        for page in record["pages"]:
            assert hashlib.sha256((path.parent / page["file"]).read_bytes()).hexdigest() == page["sha256"]
        result[(record["profile"], record["scene"])] = (record, path.parent)
    return result


def thumbnail(path, width, height):
    image = Image.open(path).convert("RGB")
    image.thumbnail((width, height), Image.Resampling.LANCZOS)
    return image


def contact(root, version, records, font):
    for scene in ["radicals", "matrices", "derivation"]:
        items = [(r, directory, p) for (profile, s), (r, directory) in records.items()
                 if s == scene for p in r["pages"]]
        if not items:
            continue
        columns, cw, ch = 4, 395, 625
        canvas = Image.new("RGB", (columns * cw, 70 + ((len(items) + columns - 1) // columns) * ch), "#e9edf1")
        draw = ImageDraw.Draw(canvas)
        draw.text((15, 15), f"Panache {version} / {scene} / 全部实际输出页（等比例缩小）", font=font, fill="#182634")
        for i, (record, directory, page) in enumerate(items):
            x, y = (i % columns) * cw + 10, 70 + (i // columns) * ch
            draw.text((x, y), record["profile"], font=font, fill="#182634")
            draw.text((x, y + 26), f"{display_version(record['version'])} / {page['file']}", font=font, fill="#182634")
            canvas.paste(thumbnail(directory / page["file"], 375, 550), (x, y + 58))
        canvas.save(root / f"contact-{version}-{scene}.png")


def compare(root, before, after, font):
    assert before.keys() == after.keys(), "baseline/current profile and scene sets differ"
    for key in sorted(before):
        old, old_dir = before[key]
        new, new_dir = after[key]
        for field in ["source_sha256", "font", "font_sha256", "fallbacks", "parameters", "node_counts"]:
            assert old[field] == new[field], f"{key}: comparison changed {field}"
        count = max(len(old["pages"]), len(new["pages"]))
        canvas = Image.new("RGB", (1550, 140 + count * 1140), "#e9edf1")
        draw = ImageDraw.Draw(canvas)
        draw.text((20, 15), f"{key[0]} / {key[1]}：相同输入、字体、参数与seed=20261210", font=font, fill="#182634")
        draw.text((20, 45), "实际引擎输出；仅等比缩小和标注，不修补笔画；全部输出页均展示", font=font, fill="#182634")
        for col, (record, directory) in enumerate([(old, old_dir), (new, new_dir)]):
            x = 15 + col * 775
            draw.text((x, 90), f"{'修改前' if col == 0 else '修改后'} {display_version(record['version'])} / {record['font']} / {record['parameters']['font_size']:g}px", font=font, fill="#182634")
            for row, page in enumerate(record["pages"]):
                y = 140 + row * 1140
                canvas.paste(thumbnail(directory / page["file"], 750, 1100), (x, y))
                draw.text((x, y + 1104), page["file"], font=font, fill="#182634")
        canvas.save(root / f"compare-{key[0]}-{key[1]}.png")
        if key[1] in ["matrices", "radicals"]:
            # The same explicitly labeled coordinate window on both raw pages.
            detail = Image.new("RGB", (1510, 760), "#e9edf1")
            d = ImageDraw.Draw(detail)
            d.text((15, 10), f"{key[0]} / {key[1]}：原图区域 x=60..900, y=150..950（近景）", font=font, fill="#182634")
            for col, (record, directory) in enumerate([(old, old_dir), (new, new_dir)]):
                d.text((15 + 755 * col, 45), f"{display_version(record['version'])}，原图第1页", font=font, fill="#182634")
                image = Image.open(directory / record["pages"][0]["file"]).convert("RGB").crop((60, 150, 900, 950))
                image.thumbnail((735, 680), Image.Resampling.LANCZOS)
                detail.paste(image, (15 + 755 * col, 80))
            detail.save(root / f"detail-{key[0]}-{key[1]}.png")


def main():
    root = Path(sys.argv[1])
    font = ImageFont.truetype(str(FONT), 20)
    before, after = read_records(root / "baseline"), read_records(root / "current")
    contact(root, "baseline", before, font)
    contact(root, "current", after, font)
    if after:
        compare(root, before, after, font)
    print(f"Verified {len(before)} baseline and {len(after)} current cases: {root}")


if __name__ == "__main__":
    main()
