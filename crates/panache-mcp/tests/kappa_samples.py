# /// script
# requires-python = ">=3.11"
# dependencies = ["mcp>=1.12,<2", "pillow"]
# ///
"""Compare neat kappa forms and replay a saved MCP draft over stdio."""
import argparse
import asyncio
import os
from pathlib import Path
from tempfile import TemporaryDirectory
from zipfile import ZipFile

from PIL import Image

from mcp_client import call, isolated_session

NOTES = "  \n".join([
    r"字形对照　$\kappa \quad \varkappa \quad u \quad x \quad k$",
    # Use a finite difference so the separate change to ∇ cannot affect this comparison.
    r"热传导　$q=-\kappa (T_2-T_1)/L$",
    r"变体与下标　$\varkappa_1 + \varkappa_2$　$T_{\kappa} + T_{\varkappa}$",
])


async def export(client, draft, revision):
    result = await call(client, "export_handwriting", draft_id=draft, revision=revision, format="zip")
    assert result.structuredContent["pages"] == 1
    with ZipFile(result.structuredContent["path"]) as archive, archive.open("0.png") as page:
        return Image.open(page).convert("RGBA")


async def render(client, source, mode):
    saved = await call(client, "save_section", markdown=source, style={
        "font": "李国夫手写体.ttf", "font_size": 68, "seed": 23, "math_writing_style": mode,
    })
    draft = saved.structuredContent["draft_id"]
    tuned = await call(client, "tune_handwriting", draft_id=draft, expected_revision=1, changes={
        "width": 1080, "height": 490, "line_spacing": 126, "paper": "plain",
        "left_margin": 48, "right_margin": 32, "top_margin": 24, "bottom_margin": 24,
        "word_spacing": 3, "word_spacing_sigma": 0, "line_spacing_sigma": 0,
        "font_size_sigma": 0, "perturb_theta_sigma": 0, "perturb_x_sigma": 0,
        "perturb_y_sigma": 0, "ink_depth_sigma": 0, "strikethrough_probability": 0,
    })
    return draft, await export(client, draft, tuned.structuredContent["revision"])


async def compare(args, home):
    async with isolated_session(args.baseline, home) as (client, _):
        _, before = await render(client, NOTES, "neat")
        before.save(args.output / "before-neat.png")
        _, previous_loose = await render(client, NOTES, "loose")
        draft, original = await render(client, r"$\kappa \quad \varkappa$", "neat")
        page = {"draft_id": draft, "section": 1, "page": 1}
        layout = await call(client, "preview_handwriting", **page, view="layout")
        letters = layout.structuredContent["glyphs"]
        assert [g.get("text") for g in letters] == ["κ", "ϰ"], letters
        shifted = await call(client, "adjust_glyphs", **page, expected_revision=2,
                             ids=[letters[1]["id"]], expected_texts=["ϰ"], dx=5)
        revision = shifted.structuredContent["revision"]
        edited = await export(client, draft, revision)
        assert edited.tobytes() != original.tobytes()
    async with isolated_session(args.candidate, home) as (client, _):
        _, after = await render(client, NOTES, "neat")
        after.save(args.output / "after-neat.png")
        assert before.tobytes() != after.tobytes()
        _, loose = await render(client, NOTES, "loose")
        loose.save(args.output / "loose.png")
        assert previous_loose.tobytes() == loose.tobytes()
        replay = await export(client, draft, revision)
        assert edited.tobytes() == replay.tobytes()
        print("Neat kappa forms updated, loose notes and saved edit replayed pixel for pixel.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("baseline", "candidate", "worker", "output"):
        parser.add_argument(key, type=lambda value: Path(value).resolve())
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    os.environ["PANACHE_MARKDOWN_WORKER"] = str(args.worker)
    os.environ["PANACHE_FONT_DIR"] = str(Path(__file__).resolve().parents[3] / "assets/font_assets")
    with TemporaryDirectory() as directory:
        asyncio.run(compare(args, Path(directory)))
