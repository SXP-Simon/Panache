# /// script
# dependencies = ["mcp>=1.12,<2", "Pillow"]
# ///
"""Export the same handwritten exercise with isolated and combined controls."""

import argparse
import asyncio
import io
import json
import os
import time
from pathlib import Path
from tempfile import TemporaryDirectory
from zipfile import ZipFile

from PIL import Image, ImageChops
from mcp_client import call, isolated_session

ROOT = Path(__file__).resolve().parents[3]
SAMPLE = ROOT / "examples/handwriting/demo.panache-hand.json"
TEXT = r"""田野调查　量一量田埂的长度
清明前的一个早晨，我们沿着田埂出发。
小明和我一人拿尺，一人记录。两段笔直的田埂恰好垂直，中间的小路穿过稻田。
量得两段的长度分别为三十米和四十米。
沿田埂走　$s=30+40=70$
走直线　$d=\sqrt{30^2+40^2}=50$
两条路的长度相差二十米。可田里刚刚插了秧，谁也没有走那条近路。
回来的路上，小明又问，弯曲的田埂呢？
把每段的东西、南北位移记作 $x_i$ 和 $y_i$。
分段求和　$L\approx\sum_{i=1}^n\sqrt{x_i^2+y_i^2}$
明天再去量一次，比较两个人的记录。"""


async def export(client, draft, revision):
    start = time.perf_counter()
    result = (await call(client, "export_handwriting", draft_id=draft,
                         revision=revision, format="zip")).structuredContent
    elapsed = round(time.perf_counter() - start, 3)
    with ZipFile(result["path"]) as archive:
        pages = [archive.read(f"{n}.png") for n in range(result["pages"])]
    return pages, {"export_seconds": elapsed, "pages": len(pages),
                   "png_bytes": sum(map(len, pages)),
                   "zip_bytes": Path(result["path"]).stat().st_size}


def difference(before, after):
    old = Image.open(io.BytesIO(before)).convert("RGB")
    new = Image.open(io.BytesIO(after)).convert("RGB")
    r, g, b = ImageChops.difference(old, new).split()
    changed = ImageChops.lighter(r, ImageChops.lighter(g, b))
    return sum(changed.histogram()[1:])


async def run(args, home):
    output = args.output
    output.mkdir(parents=True, exist_ok=True)
    os.environ.setdefault("PANACHE_FONT_DIR", str(ROOT / "assets/font_assets"))
    os.environ.setdefault("PANACHE_MARKDOWN_WORKER", str(ROOT / "app/web/prepare-text-worker.js"))
    source = args.text.read_text(encoding="utf-8") if args.text else TEXT
    save = dict(markdown="  \n".join(source.splitlines()), style={
        "font": args.font, "font_size": 36 if args.narrow else 48,
        "seed": 23, "math_writing_style": "loose",
    })
    # Lock per-component jitter so one extra loop in a sample cannot advance
    # the ink randomness of every following character in a non-layered export.
    layout = dict(width=570 if args.narrow else 1120, height=935 if args.narrow else 1450,
                  line_spacing=72 if args.narrow else 98, word_spacing=2,
                  left_margin=34 if args.narrow else 58, right_margin=34 if args.narrow else 58,
                  top_margin=35, bottom_margin=35, paper="plain", font_size_sigma=1,
                  line_spacing_sigma=1, word_spacing_sigma=1, perturb_theta_sigma=0,
                  perturb_x_sigma=0, perturb_y_sigma=0, ink_depth_sigma=0,
                  strikethrough_probability=0)
    # All four settings are explicit so any case can be run on a fresh draft.
    cases = {
        "before": (False, 0, 0, False),
        "samples": (True, 0, 0, False),
        "rhythm": (False, 62, 0, False),
        "spacing": (False, 0, 72, False),
        "pressure": (False, 0, 0, True),
        "low": (True, 22, 25, True),
        "high": (True, 100, 100, True),
        "after": (True, 62, 72, True),
    }
    metrics, patches = {}, {}
    async with isolated_session(args.binary.resolve(), home) as (client, _):
        saved = (await call(client, "save_section", **save)).structuredContent
        draft, rev = saved["draft_id"], saved["revision"]
        for name, (pack, rhythm, spacing, pressure) in cases.items():
            if args.narrow and name in ("samples", "rhythm", "spacing", "pressure"):
                continue
            changes = dict(layout, writing_rhythm=rhythm, optical_spacing=spacing,
                           math_pen_dynamics=pressure)
            patch = {"changes": changes}
            if pack:
                patch["hand_samples_path"] = str(args.pack.resolve())
            else:
                changes["hand_samples"] = None
            patches[name] = dict(patch)
            if pack:
                # Keep private directory names out of shareable reports.
                patches[name]["hand_samples_path"] = args.pack.name
            tuned = (await call(client, "tune_handwriting", draft_id=draft,
                                expected_revision=rev, **patch)).structuredContent
            rev = tuned["revision"]
            pages, stats = await export(client, draft, rev)
            if name == "before":
                before = pages
                original = rev
            assert len(before) == len(pages)
            stats["changed_pixels"] = sum(difference(a, b) for a, b in zip(before, pages))
            if not args.text and args.pack == SAMPLE and name != "before":
                assert stats["changed_pixels"], name
            for index, page in enumerate(pages):
                suffix = "" if index == 0 else f"-{index + 1}"
                (output / f"{name}{suffix}.png").write_bytes(page)
            print(name, stats, flush=True)
            metrics[name] = stats
        assert (await export(client, draft, original))[0] == before
    async with isolated_session(args.binary.resolve(), home) as (client, _):
        assert (await export(client, draft, rev))[0] == pages
        reset = (await call(client, "tune_handwriting", draft_id=draft,
                            expected_revision=rev, **patches["before"])).structuredContent
        assert (await export(client, draft, reset["revision"]))[0] == before
    inputs = dict(save_section=save, tune_handwriting=patches, export_handwriting={"format": "zip"})
    for label, value in (("input", inputs), ("metrics", metrics)):
        (output / f"{label}.json").write_text(
            json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--pack", type=Path, default=SAMPLE)
    parser.add_argument("--font", default="霞鹜文楷.ttf")
    parser.add_argument("--text", type=Path, help="UTF-8 source, one hard break per line")
    parser.add_argument("--narrow", action="store_true")
    with TemporaryDirectory() as tmp:
        asyncio.run(run(parser.parse_args(), Path(tmp)))
