# /// script
# requires-python = ">=3.11"
# dependencies = ["mcp>=1.12,<2", "pillow"]
# ///
"""Build a labelled Greek handwriting atlas and blind transcription sheets from real ZIP exports."""
import argparse
import asyncio
import hashlib
import json
import os
import random
from pathlib import Path
from tempfile import TemporaryDirectory

from PIL import Image, ImageDraw, ImageFont

from math_writing_samples import FONTS, export_image, render
from mcp_client import call, isolated_session


NAMES = ("Alpha Beta Gamma Delta Epsilon Zeta Eta Theta Iota Kappa Lambda Mu "
         "Nu Xi Omicron Pi Rho Sigma Tau Upsilon Phi Chi Psi Omega").split()
UPPER = "ΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡΣΤΥΦΧΨΩ"
LOWER = "αβγδεζηθικλμνξοπρστυφχψω"
VARIANTS = {"ς": "词尾 sigma", "ϑ": "theta 变体", "ϕ": "phi 变体", "ϵ": "epsilon 变体",
            "ϱ": "rho 变体", "ϖ": "pi 变体", "ϰ": "kappa 变体", "ϐ": "beta 变体", "ϴ": "大写 theta 变体"}
LATIN = "ABEZHIKMNOPTYXvpuo"
GREEK = UPPER + LOWER + "".join(VARIANTS)
SYMBOLS = GREEK + LATIN
FORMULAS = [
    ("阻尼振动", r"$x(t)=A e^{-\zeta\omega t}\cos(\omega t+\varphi)$"),
    ("单位圆", r"$\sin^2\theta+\cos^2\theta=1$"),
    ("正态分布", r"$f(x)=\frac{1}{\sigma\sqrt{2\pi}}e^{-\frac{(x-\mu)^2}{2\sigma^2}}$"),
    ("易混字母串", "ν v υ u   ρ p ϱ   φ ϕ θ ϑ   ζ ξ ς   Σ ε"),
]
STYLES = {"neat": "工整", "previous": "上版潦草", "loose": "本版潦草"}


def signature(mask):
    return (mask.size, hashlib.sha256(mask.tobytes()).hexdigest())


async def glyph_tiles(client, font, size, mode):
    # Space the glyphs so their layout bounds unambiguously select one glyph's ink.
    lines = [" ".join(SYMBOLS[i:i + 12]) for i in range(0, len(SYMBOLS), 12)]
    saved = await call(client, "save_section", markdown="\n\n".join(lines), style={
        "font": font, "font_size": size, "seed": 23, "math_writing_style": mode,
        "transparent_background": True,
    })
    draft = saved.structuredContent["draft_id"]
    tuned = await call(client, "tune_handwriting", draft_id=draft, expected_revision=1, changes={
        "width": 1000, "height": 1150, "line_spacing": 66, "paper": "plain",
        "left_margin": 42, "right_margin": 42, "top_margin": 42, "bottom_margin": 42,
        "word_spacing": 5, "word_spacing_sigma": 0, "line_spacing_sigma": 0,
        "font_size_sigma": 0, "perturb_theta_sigma": 0, "perturb_x_sigma": 0,
        "perturb_y_sigma": 0, "ink_depth_sigma": 0, "strikethrough_probability": 0,
    })
    revision = tuned.structuredContent["revision"]
    alpha = (await export_image(client, draft, revision)).getchannel("A")
    # If any ink remains outside the reported glyphs, our crops are incomplete.
    uncovered = alpha.copy()
    erase = ImageDraw.Draw(uncovered)
    tiles = {}
    offset = 0
    while offset < len(SYMBOLS):
        layout = (await call(client, "preview_handwriting", draft_id=draft, revision=revision,
                             view="layout", offset=offset, limit=32)).structuredContent
        assert layout["total"] == len(SYMBOLS) and layout["glyphs"], (font, mode, layout)
        for glyph in layout["glyphs"]:
            c = glyph["text"]
            assert c == SYMBOLS[offset], (font, mode, c, SYMBOLS[offset])
            x, y, w, h = glyph["bounds"]
            assert 0 < x < x+w < alpha.width and 0 < y < y+h < alpha.height, (c, glyph["bounds"])
            tile = alpha.crop((x, y, x+w, y+h))
            box = tile.getbbox()
            assert box, (font, size, mode, c, "empty glyph")
            tiles[c] = tile.crop(box)
            erase.rectangle((x, y, x+w-1, y+h-1), fill=0)
            offset += 1
    assert not uncovered.getbbox(), (font, mode, "ink clipped by layout bounds")
    return tiles, signature(alpha)


def put_ink(sheet, mask, center, scale=1):
    if scale != 1:
        mask = mask.resize((mask.width * scale, mask.height * scale), Image.Resampling.NEAREST)
    x, y = center
    sheet.paste("#222222", (x-mask.width//2, y-mask.height//2,
                             x-mask.width//2+mask.width, y-mask.height//2+mask.height), mask)


def heading(width, height, title, subtitle, label_font):
    sheet = Image.new("RGB", (width, height), "white")
    draw = ImageDraw.Draw(sheet)
    draw.text((22, 10), title, font=label_font(31), fill="#172f39")
    draw.text((24, 56), subtitle, font=label_font(17), fill="#405760")
    return sheet, draw


def atlas(output, title, filename, labels, views, face, size, label_font):
    columns, cw, ch = 4, 310, 152
    header = 96
    rows = (len(labels)+columns-1)//columns
    styles = list(views)
    reference = "previous" if "previous" in styles else "neat"
    comparison = "本版潦草与" + STYLES[reference]
    subtitle = f"{face} · {size} px · 种子 23 · 墨迹以 2 倍显示。格内标记指{comparison}裁片是否相同。"
    sheet, draw = heading(columns*cw, header+rows*ch, title, subtitle, label_font)
    for i, (c, name) in enumerate(labels):
        x, y = (i % columns)*cw, header+(i//columns)*ch
        draw.line((x+9, y, x+cw-9, y), fill="#bccacf")
        draw.text((x+12, y+5), f"{c}  {name}  U+{ord(c):04X}", font=label_font(17), fill="#24424d")
        changed = signature(views[reference][c]) != signature(views["loose"][c])
        draw.text((x+cw-14, y+5), "异" if changed else "同", font=label_font(15),
                  fill="#80501c" if changed else "#526570", anchor="rt")
        for j, style in enumerate(styles):
            center = x+(2*j+1)*cw//(2*len(styles))
            put_ink(sheet, views[style][c], (center, y+77), 2)
            draw.text((center, y+126), STYLES[style], font=label_font(15), fill="#405760", anchor="mt")
    sheet.save(output/f"greek-{size}-{filename}.png")


def blind_letters(output, masks, size, label_font):
    order = list("γνυημρϱκϰδζξλθϑφϕψ")
    random.Random(3397+size).shuffle(order)
    cw, ch = 126, 106
    sheet, draw = heading(6*cw, 91+3*ch, "希腊字母无提示识读",
                          "按编号写出第一眼的读法，无法分辨的格子可以留空。墨迹以 2 倍显示。", label_font)
    for i, c in enumerate(order):
        x, y = i%6*cw, 91+i//6*ch
        draw.line((x+8, y, x+cw-8, y), fill="#bccacf")
        draw.text((x+8, y+3), str(i+1), font=label_font(15), fill="#405760")
        put_ink(sheet, masks[c], (x+cw//2, y+ch//2+2), 2)
    sheet.save(output/f"greek-{size}-blind-letters.png")
    return "".join(order)


def latin_pairs(output, masks, face, size, label_font):
    # Some Greek capitals are conventionally indistinguishable from Latin letters.
    pairs = ["ΑA", "ΒB", "ΕE", "ΖZ", "ΗH", "ΙI", "ΚK", "ΜM", "ΝN", "ΟO", "ΡP", "ΤT", "ΥY", "ΧX",
             "νv", "υu", "ρp", "οo"]
    cw, ch = 184, 126
    sheet, draw = heading(6*cw, 92+3*ch, "希腊字母与拉丁参照",
                          f"{face} · {size} px · 本版潦草 · 每格左为希腊，右为拉丁。墨迹以 2 倍显示。", label_font)
    for i, pair in enumerate(pairs):
        x, y = i%6*cw, 92+i//6*ch
        draw.line((x+8, y, x+cw-8, y), fill="#bccacf")
        for j, c in enumerate(pair):
            center = x+(2*j+1)*cw//4
            put_ink(sheet, masks[c], (center, y+56), 2)
            draw.text((center, y+103), f"{c} {ord(c):04X}", font=label_font(14), fill="#405760", anchor="mt")
    sheet.save(output/f"greek-{size}-latin.png")


def formula_sheets(output, samples, face, size, label_font):
    styles = ["neat", "loose"]
    width = max(325, max(im.width for im in samples.values())+48)
    row_heights = [max(samples[(i, s)].height for s in styles)+84 for i in range(len(FORMULAS))]
    for blind in (False, True):
        swap_rows = [i % 2 for i in range(len(FORMULAS))]
        random.Random(24301+size).shuffle(swap_rows)
        subtitle = ("请逐行辨认两列公式与字母，记录第一眼的读法。" if blind else
                    f"{face} · {size} px · 种子 23 · 以下均为实际导出原尺寸。")
        title = "希腊字母盲读" if blind else "公式与易混字母"
        sheet, draw = heading(2*width, 95+sum(row_heights), title, subtitle, label_font)
        y = 95
        order = []
        for i, (name, _) in enumerate(FORMULAS):
            pair = styles.copy()
            if blind and swap_rows[i]:
                pair.reverse()
            order.append(pair)
            draw.line((18, y, 2*width-18, y), fill="#bccacf")
            for j, style in enumerate(pair):
                label = f"{i+1} · {'AB'[j]}" if blind else f"{name} · {STYLES[style]}"
                draw.text((16+j*width, y+5), label, font=label_font(18), fill="#405760")
                put_ink(sheet, samples[(i, style)], (width//2+j*width, y+(row_heights[i]+27)//2))
            y += row_heights[i]
        name = "blind" if blind else "formulas"
        sheet.save(output/f"greek-{size}-{name}.png")
    return order


async def collect(binary, font, size, modes, with_formulas):
    tiles, samples, page_signatures = {}, {}, {}
    with TemporaryDirectory() as home:
        async with isolated_session(binary, Path(home)) as (client, _):
            for mode in modes:
                tiles[mode], page_signatures[mode] = await glyph_tiles(client, font, size, mode)
                if with_formulas:
                    for i, (_, source) in enumerate(FORMULAS):
                        im = (await render(client, source, font, size, mode)).getchannel("A")
                        samples[(i, mode)] = im.crop(im.getbbox())
    return tiles, samples, page_signatures


async def run(args):
    fonts_dir = Path(__file__).resolve().parents[3]/"assets/font_assets"
    os.environ["PANACHE_FONT_DIR"] = str(fonts_dir)
    os.environ["PANACHE_MARKDOWN_WORKER"] = str(args.worker.resolve(strict=True))
    args.output.mkdir(parents=True, exist_ok=True)
    binary = args.binary.resolve(strict=True)
    def label_font(px):
        return ImageFont.truetype(str(fonts_dir/"霞鹜文楷.ttf"), px)

    report = {}
    for font, size in FONTS:
        tiles, samples, pages = await collect(binary, font, size, ["neat", "loose"], True)
        views = {"neat": tiles["neat"]}
        if args.previous_loose:
            previous, _, old_pages = await collect(
                args.previous_loose.resolve(strict=True), font, size, ["neat", "loose"], False)
            assert pages["neat"] == old_pages["neat"], (font, "previous neat page changed")
            views["previous"] = previous["loose"]
        views["loose"] = tiles["loose"]
        face = Path(font).stem
        if args.save_tiles:
            for style, masks in views.items():
                folder = args.output/"tiles"/f"{size}-{style}"
                folder.mkdir(parents=True, exist_ok=True)
                for c, mask in masks.items():
                    mask.save(folder/f"U{ord(c):04X}.png")
        for title, file, labels in [
            ("希腊小写字母", "lower", zip(LOWER, NAMES)),
            ("希腊大写字母", "upper", zip(UPPER, NAMES)),
            ("词尾与希腊变体", "variants", VARIANTS.items()),
        ]:
            atlas(args.output, title, file, list(labels), views, face, size, label_font)
        blind_order = formula_sheets(args.output, samples, face, size, label_font)
        blind_key = blind_letters(args.output, views["loose"], size, label_font)
        latin_pairs(args.output, views["loose"], face, size, label_font)
        entry = {"zip_exports": len(views)+int(bool(args.previous_loose))+2*len(FORMULAS),
                 "size": size, "blind_order": blind_order,
                 "blind_letters": blind_key,
                 "formula_sources": [source for _, source in FORMULAS],
                 "glyphs_with_ink": GREEK, "latin_controls": LATIN}
        for mode, masks in views.items():
            groups = {}
            for c in GREEK:
                groups.setdefault(signature(masks[c]), []).append(c)
            duplicates = ["".join(chars) for chars in groups.values() if len(chars)>1]
            entry[mode+"_identical_greek_masks"] = duplicates
            # Latin/Greek lookalikes are intentional. Among the Greek entries, repeated
            # boxes for unrelated symbols would indicate the renderer emitted missing glyphs.
            if mode == "loose":
                assert not duplicates, (font, mode, duplicates)
        for mode in views.keys()-{"loose"}:
            entry["changed_from_"+mode] = "".join(
                c for c in SYMBOLS if signature(views[mode][c]) != signature(views["loose"][c]))
        if args.previous_loose:
            entry["previous_neat_page_matches"] = True
            assert not (set(LATIN) & set(entry["changed_from_previous"])), (font, "Latin controls changed")
        report[font] = entry
        print(face, size, entry, flush=True)
    (args.output/"greek-report.json").write_text(json.dumps(report, indent=2, ensure_ascii=False), encoding="utf-8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("binary", "worker", "output"):
        parser.add_argument(key, type=Path)
    parser.add_argument("--previous-loose", type=Path, help="Include an earlier build's loose glyphs.")
    parser.add_argument("--save-tiles", action="store_true", help="Keep the original alpha mask of each exported glyph.")
    asyncio.run(run(parser.parse_args()))

