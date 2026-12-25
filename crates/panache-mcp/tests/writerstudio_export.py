# /// script
# requires-python = ">=3.11"
# dependencies = ["mcp>=1.12,<2"]
# ///
"""Verify a single-page plotter project against a real Panache MCP process."""
import argparse
import asyncio
import base64
import json
import os
from pathlib import Path
from tempfile import TemporaryDirectory

from mcp_client import call, isolated_session


async def run(binary):
    root = Path(__file__).resolve().parents[3]
    os.environ["PANACHE_MARKDOWN_WORKER"] = str(root / "app/web/prepare-text-worker.js")
    os.environ["PANACHE_FONT_DIR"] = str(root / "assets/font_assets")
    with TemporaryDirectory() as home:
        async with isolated_session(binary, Path(home)) as (client, _):
            saved = (await call(client, "save_section", markdown="甲",
                                style={"seed": 23, "font": "李国夫手写体.ttf",
                                       "font_size": 64})).structuredContent
            key = {"draft_id": saved["draft_id"]}
            await call(client, "tune_handwriting", **key, expected_revision=1,
                       changes={"width": 740, "height": 1050, "left_margin": 90,
                                "top_margin": 90, "line_spacing": 110, "paper": "ruled",
                                "strikethrough_probability": 0})
            args = dict(**key, width_mm=148)
            for invalid in ({"width_mm": 0}, {"page": 0}, {"page": 2}, {"section": 0}):
                assert (await client.call_tool("export_writerstudio", args | invalid)).isError

            async def export(revision):
                result = await call(client, "export_writerstudio", **args, revision=revision,
                                    include_file=True)
                meta = result.structuredContent
                assert meta["revision"] == revision and meta["mode"] == "estimated_centerlines"
                assert meta["file_transfer"]["status"] == "included"
                path = Path(meta["path"])
                blob = next(item.resource.blob for item in result.content if item.type == "resource")
                assert path.suffix == ".wsproj" and base64.b64decode(blob) == path.read_bytes()
                data = json.loads(path.read_bytes())
                assert data["format"] == "writerstudio-project" and "machine" not in data
                doc = data["doc"]
                assert (doc["page"]["width"], doc["page"]["height"]) == (148, 210)
                strokes = doc["objects"][0]["strokes"]
                assert len(strokes) == meta["strokes"] > 0
                pts = [p for s in strokes for p in s["pts"]]
                # A ruled background must leave no paths beyond the single character.
                assert all(0 < x < 70 and 140 < y < 210 for x, y in pts)
                return pts

            before = await export(2)
            glyph = (await call(client, "preview_handwriting", **key,
                                view="layout")).structuredContent["glyphs"][0]
            await call(client, "adjust_glyphs", **key, ids=[glyph["id"]], section=1, page=1,
                       expected_revision=2, dx=50, dy=20)
            moved = await export(3)
            assert abs(min(x for x, _ in moved) - min(x for x, _ in before) - 10) < 0.5
            assert abs(min(y for _, y in moved) - min(y for _, y in before) + 4) < 0.5
            assert before == await export(2)
            plan = (await call(client, "plan_cleanup", **key)).structuredContent
            assert plan["plan_id"] is None and len(plan["entries"]) == 3
            assert all(entry["class"] == "delivered_report_only" for entry in plan["entries"])
            print("WriterStudio page geometry, edits, replay, transfer and cleanup OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    asyncio.run(run(parser.parse_args().binary.resolve(strict=True)))
