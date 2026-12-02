# /// script
# requires-python = ">=3.11"
# dependencies = ["mcp>=1.12,<2", "pillow"]
# ///
"""Compare two MCP builds on exported set symbols. Pass BASELINE CANDIDATE MARKDOWN_WORKER."""
import argparse
import asyncio
import io
import json
import os
from pathlib import Path
from tempfile import TemporaryDirectory
from zipfile import ZipFile

from PIL import Image

from mcp_client import call, isolated_session

SYMBOLS = "{}∪∩⋃⋂∈∉∋∌⊂⊃⊆⊇⊄⊅⊈⊉⊊⊋∖∅⊎⨄⊔⊓⨆⨅⊏⊐⊑⊒⫅⫆⫋⫌∁⋢⋣⋐⋑⋒⋓"
FONTS = [("李国夫手写体.ttf", 40), ("青叶手写体.ttf", 24)]
CONTROL = "普通对照 U C O A 012 (A) Ω μ ≤ ≥ → ≠"


async def export_page(client, text, font, size):
    saved = await call(client, "save_section", markdown=text, style={
        "font": font, "font_size": size, "seed": 23,
    })
    key = {"draft_id": saved.structuredContent["draft_id"]}
    tuned = await call(client, "tune_handwriting", **key, expected_revision=1, changes={
        "width": 1024, "height": 420, "paper": "plain", "line_spacing": 72,
        "left_margin": 36, "right_margin": 36, "top_margin": 36, "bottom_margin": 32,
        "transparent_background": True, "word_spacing": 1, "word_spacing_sigma": 0,
        "line_spacing_sigma": 0, "font_size_sigma": 0, "perturb_theta_sigma": 0,
        "perturb_x_sigma": 0, "perturb_y_sigma": 0, "ink_depth_sigma": 0,
    })
    key["revision"] = tuned.structuredContent["revision"]
    reply = (await call(client, "export_handwriting", **key, format="zip")).structuredContent
    assert reply["pages"] == 1, (font, reply["pages"])
    with ZipFile(reply["path"]) as archive:
        image = Image.open(io.BytesIO(archive.read("0.png"))).convert("RGBA")
    return key, image


async def visible_symbols(client, text, font, size):
    key, image = await export_page(client, text, font, size)
    alpha = image.getchannel("A")
    visible = {}
    offset = 0
    while True:
        page = (await call(client, "preview_handwriting", **key, view="layout",
                           offset=offset, limit=32)).structuredContent
        for glyph in page["glyphs"]:
            char = glyph["text"]
            assert char in SYMBOLS and char not in visible, (font, char)
            x, y, w, h = glyph["bounds"]
            tile = alpha.crop((x, y, x + w, y + h))
            box = tile.getbbox()
            if box:
                ink = tile.crop(box)
                visible[char] = (ink.size, ink.tobytes())
        offset += len(page["glyphs"])
        if offset >= page["total"]:
            break
        assert page["glyphs"], page
    return visible


async def audit(binary):
    text = "\n\n".join(" ".join(SYMBOLS[i:i + 15]) for i in range(0, len(SYMBOLS), 15))
    results = {}
    with TemporaryDirectory() as tmp:
        async with isolated_session(binary, Path(tmp)) as (client, _):
            for font, size in FONTS:
                results[font] = await visible_symbols(client, text, font, size)
            _, control = await export_page(client, CONTROL, *FONTS[0])
            assert control.getchannel("A").getbbox()
    return results, control.tobytes()


async def main(args):
    os.environ["PANACHE_MARKDOWN_WORKER"] = str(args.markdown_worker.resolve(strict=True))
    bundled_fonts = Path(__file__).resolve().parents[3] / "assets/font_assets"
    os.environ["PANACHE_FONT_DIR"] = str(bundled_fonts.resolve(strict=True))
    baseline, old_control = await audit(args.baseline.resolve(strict=True))
    candidate, new_control = await audit(args.candidate.resolve(strict=True))
    assert len(SYMBOLS) == len(set(SYMBOLS)) == 43
    report = {"control_pixels_match": old_control == new_control, "fonts": []}
    for font, size in FONTS:
        old, new = baseline[font], candidate[font]
        report["fonts"].append({
            "font": font, "size_px": size, "symbols": len(SYMBOLS),
            "visible_before": len(old), "visible_after": len(new),
            "distinct_masks_after": len(set(new.values())),
            "restored": "".join(c for c in SYMBOLS if c in new and c not in old),
            "missing_after": "".join(c for c in SYMBOLS if c not in new),
        })
    print(json.dumps(report, ensure_ascii=False, indent=2))
    assert report["control_pixels_match"]
    for case in report["fonts"]:
        assert case["visible_after"] == case["distinct_masks_after"] == len(SYMBOLS), case


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("baseline", "candidate", "markdown_worker"):
        parser.add_argument(arg, type=Path)
    asyncio.run(main(parser.parse_args()))
