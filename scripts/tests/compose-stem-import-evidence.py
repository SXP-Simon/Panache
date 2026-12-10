"""Label and arrange unmodified engine PNGs for review, without retouching pixels.

Usage: python scripts/tests/compose-stem-import-evidence.py EVIDENCE_DIR
Requires Pillow. Expected layout: {baseline,current}/{homework,lab}/manifest.json.
"""
import hashlib
import json
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[2]
FONT = ROOT / "assets/font_assets/霞鹜文楷.ttf"


def main():
    evidence = Path(sys.argv[1])
    font = ImageFont.truetype(str(FONT), 25)
    small = ImageFont.truetype(str(FONT), 20)
    for scenario, source_name in [("homework", "stem-homework.docx"), ("lab", "stem-lab-notes.pdf")]:
        columns = []
        manifests = []
        for version in ["baseline", "current"]:
            directory = evidence / version / scenario
            manifest = json.loads((directory / "manifest.json").read_text(encoding="utf-8"))
            assert hashlib.sha256((directory / "extract.txt").read_bytes()).hexdigest() == manifest["extract_sha256"], "stale extraction manifest"
            manifests.append(manifest)
            pages = []
            for page in manifest["pages"]:
                assert hashlib.sha256((directory / page["file"]).read_bytes()).hexdigest() == page["sha256"], "stale page manifest"
                image = Image.open(directory / page["file"]).convert("RGB")
                image.thumbnail((600, 849), Image.Resampling.LANCZOS)
                pages.append(image)
            columns.append(pages)
        assert manifests[0]["input_sha256"] == manifests[1]["input_sha256"], "inputs differ"
        assert manifests[0]["parameters"] == manifests[1]["parameters"], "parameters differ"
        assert manifests[0]["font"] == manifests[1]["font"], "fonts differ"
        max_pages = max(map(len, columns))
        canvas = Image.new("RGB", (1260, 225 + max_pages * 885), "#e9edf1")
        draw = ImageDraw.Draw(canvas)
        draw.text((25, 15), f"Panache 实际导入与渲染对比：{source_name}", font=font, fill="#16212d")
        draw.text((25, 52), "字体：云烟体（自动回退）  1200×1697  字号33  行距58  作业布局", font=small, fill="#263545")
        draw.text((25, 80), "seed=20261210；扰动关闭；等比例缩小展示全部输出页；未修改引擎画面", font=small, fill="#263545")
        draw.text((25, 108), f"输入SHA256：{manifests[0]['input_sha256'][:32]}…", font=small, fill="#263545")
        note = ("PDF文字导入：验证阅读顺序与正文；不重建图像/表格版式。图像保真请用原页模式。"
                if scenario == "lab" else "DOCX结构化导入：验证原生公式、编号、正文顺序与内嵌题图。")
        draw.text((25, 138), note, font=small, fill="#263545")
        for col, (pages, manifest) in enumerate(zip(columns, manifests)):
            x = 20 + col * 630
            label = "基线" if col == 0 else "当前"
            version = manifest["version_label"]
            heading = "当前工作区" if col == 1 and version == "current" else f"{label} {version}"
            draw.text((x, 183), f"{heading}，{len(pages)}页", font=font, fill="#16212d")
            for row, page in enumerate(pages):
                y = 225 + row * 885
                canvas.paste(page, (x, y))
                draw.text((x, y + 853), f"实际输出第 {row + 1} 页", font=small, fill="#263545")
        path = evidence / f"{scenario}-comparison.png"
        canvas.save(path)
        print(path)


if __name__ == "__main__":
    main()
