# /// script
# requires-python = ">=3.11"
# dependencies = ["mcp>=1.12,<2", "pillow"]
# ///
"""Compare real MCP chemistry drafts, including the previous layout of a saved edit."""
import argparse
import asyncio
import os
from pathlib import Path
from tempfile import TemporaryDirectory
from zipfile import ZipFile

from PIL import Image

from mcp_client import call, isolated_session

NOTES = "  \n".join([
    r"化学平衡　$\ce{N2 + 3H2 <=> 2NH3}$",
    r"正向在上　$A \rightleftharpoons B$　反向在上　$A \leftrightharpoons B$",
    r"可逆反应　$\ce{N2 + 3H2 <=>[Fe][500^\circ C] 2NH3}$",
])
CONTROL = r"$A \leftrightarrow B$　$\ce{N2 + 3H2 <=>[Fe][500^\circ C] 2NH3}$"


async def export_image(client, draft, revision):
    reply = await call(client, "export_handwriting", draft_id=draft, revision=revision, format="zip")
    assert reply.structuredContent["pages"] == 1, reply.structuredContent
    with ZipFile(reply.structuredContent["path"]) as archive, archive.open("0.png") as page:
        return Image.open(page).convert("RGBA")


async def render(client, markdown, mode):
    saved = await call(client, "save_section", markdown=markdown, style={
        "font": "李国夫手写体.ttf", "font_size": 68, "seed": 23, "math_writing_style": mode,
    })
    draft = saved.structuredContent["draft_id"]
    tuned = await call(client, "tune_handwriting", draft_id=draft, expected_revision=1, changes={
        "width": 1260, "height": 580, "line_spacing": 146, "paper": "plain",
        "left_margin": 48, "right_margin": 32, "top_margin": 24, "bottom_margin": 24,
        "word_spacing": 2, "word_spacing_sigma": 0, "line_spacing_sigma": 0,
        "font_size_sigma": 0, "perturb_theta_sigma": 0, "perturb_x_sigma": 0,
        "perturb_y_sigma": 0, "ink_depth_sigma": 0, "strikethrough_probability": 0,
    })
    revision = tuned.structuredContent["revision"]
    return draft, revision, await export_image(client, draft, revision)


async def compare(args, home, mode):
    async with isolated_session(args.baseline, home) as (client, _):
        _, _, control = await render(client, CONTROL, mode)
        _, _, before = await render(client, NOTES, mode)
        before.save(args.output / f"before-{mode}.png")
        draft, revision, original = await render(client, r"$A\rightleftharpoons B\leftrightharpoons C$", mode)
        page = {"draft_id": draft, "section": 1, "page": 1}
        layout = await call(client, "preview_handwriting", **page, view="layout", limit=32)
        arrows = [g for g in layout.structuredContent["glyphs"] if g.get("text") in ("⇌", "⇋")]
        assert [g["text"] for g in arrows] == ["⇌", "⇋"], layout.structuredContent
        shifted = await call(client, "adjust_glyphs", **page, expected_revision=revision,
                             ids=[arrows[0]["id"]], expected_texts=["⇌"], dx=5)
        adjusted = shifted.structuredContent["revision"]
        saved = await export_image(client, draft, adjusted)
        assert saved.tobytes() != original.tobytes()
    async with isolated_session(args.candidate, home) as (client, _):
        _, _, after = await render(client, NOTES, mode)
        after.save(args.output / f"after-{mode}.png")
        assert before.tobytes() != after.tobytes()
        _, _, check = await render(client, CONTROL, mode)
        assert control.tobytes() == check.tobytes()
        replay = await export_image(client, draft, adjusted)
        assert saved.tobytes() == replay.tobytes()
        print(mode, "updated arrows, unchanged control and saved edit")


async def main(args):
    os.environ["PANACHE_MARKDOWN_WORKER"] = str(args.worker)
    os.environ["PANACHE_FONT_DIR"] = str(Path(__file__).resolve().parents[3] / "assets/font_assets")
    args.output.mkdir(parents=True, exist_ok=True)
    for mode in ("neat", "loose"):
        with TemporaryDirectory() as directory:
            await compare(args, Path(directory), mode)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("baseline", "candidate", "worker", "output"):
        parser.add_argument(key, type=lambda value: Path(value).resolve())
    asyncio.run(main(parser.parse_args()))
