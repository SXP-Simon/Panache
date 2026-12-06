# /// script
# requires-python = ">=3.11"
# dependencies = ["mcp>=1.12,<2", "pillow"]
# ///
"""Compare baseline and current math writing via real stdio drafts and ZIP exports."""
import argparse
import asyncio
import hashlib
import io
import os
from pathlib import Path
from tempfile import TemporaryDirectory
from zipfile import ZipFile

from PIL import Image

from mcp_client import call, isolated_session


EXAMPLES = {
    "quantifiers": r"$\exists \xi \in (a,c),\quad \exists \xi \in (c,b),\quad \forall x \notin A$",
    "sigma": r"$\Sigma \quad \sigma \quad \varsigma \quad \sum_{k=1}^{n} k \quad \prod_{i=1}^{m} a_i$",
    "radical": r"$\frac{dx}{\sqrt{1-\frac{1}{2}\sin^2{x}}}$",
    "nested": r"$\sqrt[3]{x} + \sqrt{1+\sqrt{x^2+y^2}} = z$",
    "relations": r"$a\ne b \Rightarrow a+b \ge c \quad A\cup B \subseteq C \quad \nexists y$",
    "prose": "普通笔记 Working notes 0123456789",
}
FONTS = [("李国夫手写体.ttf", 44), ("青叶手写体.ttf", 22), ("霞鹜文楷.ttf", 36)]


async def render(client, markdown, font, size, mode, seed=23, *, line_spacing=128):
    style = {"font": font, "font_size": size, "seed": seed, "transparent_background": True}
    if mode is not None:
        style["math_writing_style"] = mode
    saved = await call(client, "save_section", markdown=markdown, style=style)
    draft = saved.structuredContent["draft_id"]
    tuned = await call(client, "tune_handwriting", draft_id=draft, expected_revision=1, changes={
        "width": 1200, "height": 340, "line_spacing": line_spacing, "paper": "plain",
        "left_margin": 24, "right_margin": 24, "top_margin": 24, "bottom_margin": 24,
        "word_spacing": 1, "word_spacing_sigma": 0, "line_spacing_sigma": 0,
        "font_size_sigma": 0, "perturb_theta_sigma": 0, "perturb_x_sigma": 0,
        "perturb_y_sigma": 0, "ink_depth_sigma": 0, "strikethrough_probability": 0,
    })
    return await export_image(client, draft, tuned.structuredContent["revision"])


async def export_image(client, draft, revision):
    result = await call(client, "export_handwriting", draft_id=draft, revision=revision, format="zip")
    assert result.structuredContent["pages"] == 1
    with ZipFile(result.structuredContent["path"]) as archive:
        image = Image.open(io.BytesIO(archive.read("0.png"))).convert("RGBA")
    bounds = image.getchannel("A").getbbox()
    assert bounds and bounds[0] > 0 and bounds[2] < image.width and bounds[3] < image.height
    return image


async def replay_saved_edits(baseline, candidate):
    with TemporaryDirectory() as directory:
        home = Path(directory)
        async with isolated_session(baseline, home) as (client, _):
            saved = await call(client, "save_section", markdown=EXAMPLES["quantifiers"],
                               style={"font": FONTS[0][0], "seed": 23, "transparent_background": True})
            draft = saved.structuredContent["draft_id"]
            page = {"draft_id": draft, "page": 1, "section": 1}
            layout = await call(client, "preview_handwriting", **page, view="layout")
            glyph = next(g for g in layout.structuredContent["glyphs"] if g["text"] == "∃")
            await call(client, "adjust_glyphs", **page, expected_revision=1, ids=[glyph["id"]],
                       expected_texts=["∃"], dx=4)
            original = await export_image(client, draft, 1)
            adjusted = await export_image(client, draft, 2)
            assert original.tobytes() != adjusted.tobytes()
        async with isolated_session(candidate, home) as (client, _):
            for revision, expected in [(1, original), (2, adjusted)]:
                replay = await export_image(client, draft, revision)
                assert replay.tobytes() == expected.tobytes()
        print("Reopened baseline SQLite draft: both the original and the shifted ∃ match.", flush=True)


async def run(args):
    os.environ["PANACHE_MARKDOWN_WORKER"] = str(args.worker.resolve(strict=True))
    os.environ["PANACHE_FONT_DIR"] = str(Path(__file__).resolve().parents[3] / "assets/font_assets")
    if args.output:
        args.output.mkdir(parents=True, exist_ok=True)
    await replay_saved_edits(args.baseline.resolve(strict=True), args.candidate.resolve(strict=True))
    baseline_hashes = {}
    previous_hashes = {}
    builds = [("base", args.baseline, [None])]
    if args.previous_loose:
        builds.append(("previous", args.previous_loose, ["loose"]))
    builds.append(("head", args.candidate, [None, "neat", "loose"]))
    for label, executable, modes in builds:
        with TemporaryDirectory() as directory:
            async with isolated_session(executable.resolve(strict=True), Path(directory)) as (client, _):
                for font, size in FONTS:
                    for name, markdown in EXAMPLES.items():
                        for mode in modes:
                            image = await render(client, markdown, font, size, mode)
                            digest = hashlib.sha256(image.tobytes()).hexdigest()
                            key = (font, name)
                            if label == "base":
                                baseline_hashes[key] = digest
                            elif label == "previous":
                                previous_hashes[key] = digest
                                if args.output:
                                    image.save(args.output / f"{size}-{name}-previous.png")
                            else:
                                same = digest == baseline_hashes[key]
                                assert same == (mode != "loose" or name == "prose"), (key, mode, digest)
                                if previous_hashes and mode == "loose":
                                    assert (digest == previous_hashes[key]) == (name == "prose"), key
                                if args.output and mode:
                                    image.save(args.output / f"{size}-{name}-{mode}.png")
                    print(f"{label} {font} {size}px: {len(EXAMPLES) * len(modes)} exports", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for argument in ("baseline", "candidate", "worker"):
        parser.add_argument(argument, type=Path)
    parser.add_argument("--output", type=Path, help="Keep original candidate PNGs for inspection.")
    parser.add_argument("--previous-loose", type=Path, help="Also compare the previous implementation of loose.")
    asyncio.run(run(parser.parse_args()))
