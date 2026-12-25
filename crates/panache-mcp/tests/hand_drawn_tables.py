# /// script
# requires-python = ">=3.11"
# dependencies = ["mcp>=1.12,<2"]
# ///
"""Check opt-in table strokes through stdio and optionally keep native PNG exports."""
import argparse
import asyncio
import base64
import os
from pathlib import Path
from tempfile import TemporaryDirectory
from zipfile import ZipFile

from mcp_client import call, isolated_session

TABLE = """实验记录　水的加热过程

| 时间（分） | 0 | 2 | 4 | 6 | 8 |
| --- | --- | --- | --- | --- | --- |
| 水温（℃） | 22 | 43 | 65 | 86 | 98 |
| 气泡 | 无 | 少 | 少 | 多 | 多 |

观察结果　水温逐渐升高。"""
DASHED = "⟦ ╌╌ ; ┆ 时间 ┆ 0 秒 ┆ 5 秒 ┆ ; ╌╌ ; ┆ 距离 ┆ 0 米 ┆ 4 米 ┆ ; ╌╌ ⟧"
STYLE = {"font": "李国夫手写体.ttf", "font_size": 48, "seed": 23, "ink": "#233858"}
PAGE = {"width": 650, "height": 482, "line_spacing": 96, "left_margin": 52,
        "right_margin": 40, "top_margin": 28, "bottom_margin": 28, "perturb_theta_sigma": 0.01}
KEY = "hand_drawn_tables"


async def render(client, draft, revision):
    args = {"draft_id": draft, "revision": revision}
    preview = await call(client, "preview_handwriting", **args, view="image")
    png = base64.b64decode(next(item.data for item in preview.content if item.type == "image"))
    export = (await call(client, "export_handwriting", **args, format="zip")).structuredContent
    assert export["pages"] == 1
    with ZipFile(export["path"]) as archive:
        assert archive.read("0.png") == png
    return png


async def create(client, markdown=TABLE, **style):
    saved = await call(client, "save_section", markdown=markdown, style={**STYLE, **style})
    draft = saved.structuredContent["draft_id"]
    await call(client, "tune_handwriting", draft_id=draft, expected_revision=1, changes=PAGE)
    return draft


async def run(args):
    root = Path(__file__).resolve().parents[3]
    os.environ["PANACHE_MARKDOWN_WORKER"] = str(root / "app/web/prepare-text-worker.js")
    os.environ["PANACHE_FONT_DIR"] = str(root / "assets/font_assets")
    with TemporaryDirectory() as home:
        binary = args.binary.resolve(strict=True)
        async with isolated_session(binary, Path(home)) as (client, _):
            draft = await create(client)
            before = await render(client, draft, 2)
            for revision, value in [(2, True), (3, False), (4, None)]:
                result = await call(client, "tune_handwriting", draft_id=draft,
                                    expected_revision=revision, changes={KEY: value})
                assert result.structuredContent["fine_layout"] == "preserved"
                controls = await call(client, "describe_controls", group="ink", draft_id=draft)
                assert controls.structuredContent["values"][KEY] is bool(value)
            after = await render(client, draft, 3)
            assert before != after
            assert before == await render(client, draft, 4) == await render(client, draft, 5)
            enabled = await create(client, hand_drawn_tables=True)
            assert await render(client, enabled, 2) == after

            # With no solid borders, a difference must come from the dashes.
            dashed = await create(client, DASHED)
            result = await call(client, "tune_handwriting", draft_id=dashed,
                                expected_revision=2, changes={KEY: True})
            assert result.structuredContent["fine_layout"] == "preserved"
            ink = await render(client, dashed, 3)
            assert ink != await render(client, dashed, 2)
            enabled = await create(client, DASHED, hand_drawn_tables=True)
            assert ink == await render(client, enabled, 2)
        async with isolated_session(binary, Path(home)) as (client, _):
            assert after == await render(client, draft, 3)
            assert before == await render(client, draft, 2)
        if args.baseline:
            with TemporaryDirectory() as old:
                async with isolated_session(args.baseline.resolve(strict=True), Path(old)) as (client, _):
                    assert before == await render(client, await create(client), 2)
    if args.output:
        args.output.mkdir(parents=True, exist_ok=True)
        (args.output / "before.png").write_bytes(before)
        (args.output / "after.png").write_bytes(after)
    print("Table previews, ZIP exports, style and revision replay agree.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--baseline", type=Path)
    parser.add_argument("--output", type=Path)
    asyncio.run(run(parser.parse_args()))
