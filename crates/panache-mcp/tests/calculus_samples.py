# /// script
# requires-python = ">=3.11"
# dependencies = ["mcp>=1.12,<2", "pillow"]
# ///
"""Compare a TeX wave equation and replay a moved operator from a previous MCP."""
import argparse
import asyncio
import os
from pathlib import Path
from tempfile import TemporaryDirectory

from math_writing_samples import export_image, render
from mcp_client import call, isolated_session

WAVE = r"$i\hbar\frac{\partial\psi}{\partial t}=-\frac{\hbar^2}{2m}\nabla^2\psi$"
FONT = "李国夫手写体.ttf"


async def check(args, home, mode):
    async with isolated_session(args.baseline, home) as (client, _):
        before = await render(client, WAVE, FONT, 68, mode, line_spacing=172)
        before.save(args.output / f"wave-before-{mode}.png")
        saved = await call(client, "save_section", markdown=r"$\nabla \quad \partial \quad \hbar$",
                           style={"font": FONT, "seed": 23, "math_writing_style": mode,
                                  "transparent_background": True})
        draft = saved.structuredContent["draft_id"]
        page = {"draft_id": draft, "section": 1, "page": 1}
        layout = await call(client, "preview_handwriting", **page, view="layout")
        glyphs = layout.structuredContent["glyphs"]
        assert [g["text"] for g in glyphs] == ["∇", "∂", "ℏ"], glyphs
        await call(client, "adjust_glyphs", **page, expected_revision=1,
                   ids=[glyphs[0]["id"]], expected_texts=["∇"], dx=5)
        moved = await export_image(client, draft, 2)
    async with isolated_session(args.candidate, home) as (client, _):
        after = await render(client, WAVE, FONT, 68, mode, line_spacing=172)
        after.save(args.output / f"wave-after-{mode}.png")
        assert before.tobytes() != after.tobytes()
        replay = await export_image(client, draft, 2)
        assert replay.tobytes() == moved.tobytes()
        print(mode, "new equation and pixel-identical adjusted draft")


async def main(args):
    os.environ["PANACHE_MARKDOWN_WORKER"] = str(args.worker)
    os.environ["PANACHE_FONT_DIR"] = str(Path(__file__).resolve().parents[3] / "assets/font_assets")
    args.output.mkdir(parents=True, exist_ok=True)
    for mode in ("neat", "loose"):
        with TemporaryDirectory() as directory:
            await check(args, Path(directory), mode)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("baseline", "candidate", "worker", "output"):
        parser.add_argument(key, type=lambda value: Path(value).resolve())
    asyncio.run(main(parser.parse_args()))
