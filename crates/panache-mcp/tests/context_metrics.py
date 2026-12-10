# /// script
# requires-python = ">=3.11"
# dependencies = ["mcp>=1.12,<2", "Pillow"]
# ///
"""Measure compact JSON result bytes with the same fixture against any local MCP build."""

import asyncio
import base64
import json
import os
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
from mcp_client import call
from paper_scenes import PHOTO_HINTS, ROWS, paper_fixture

SAVE_HINTS = PHOTO_HINTS | {
    "diagram_perspective_check", "experience_search", "formula_review",
    "illustration_inspection", "placement_guidance",
}


def json_size(value):
    return len(json.dumps(value, ensure_ascii=False, separators=(",", ":")).encode())


def size(result):
    return json_size(result.model_dump(mode="json", by_alias=True, exclude_unset=True))


def server_params(command, directory):
    return StdioServerParameters(
        command=str(Path(command).resolve()),
        args=sys.argv[2:],
        cwd=str(directory),
        env={**os.environ, "PANACHE_MCP_HOME": str(directory)},
    )


async def scenario_samples(command, root):
    samples = {}
    cases = [
        ("plain", None, None, False),
        ("clean_notes", "flat", "clean_notes", True),
        ("photographed", "photo", "photographed", True),
        ("plain_homework", None, None, True),
        ("photographed_low_focus_evidence", "flat", "photographed", True),
    ]
    for name, fixture, scene, homework in cases:
        home = root / name
        home.mkdir()
        options = {}
        if fixture:
            path = home / "paper.png"
            paper, lines = paper_fixture(fixture, path)
            options.update(paper_path=str(path), paper_scene=scene)
            if name == "photographed_low_focus_evidence":
                # Preserve geometry but keep edges below the focus threshold.
                paper.point(lambda channel: 235 + channel * 20 // 255).save(path)
            # Use the drawn endpoints to hold layout constant across builds.
            options["paper_guides"] = [
                {"row": row, "left": left, "right": right}
                for row, (left, right) in enumerate(lines[1:])
            ]
        params = server_params(command, home)
        async with stdio_client(params) as streams, ClientSession(*streams) as c:
            await c.initialize()
            result = await call(
                c, "save_section", markdown="\n\n".join(ROWS),
                style={"font": "李国夫手写体.ttf", "font_size": 19, "seed": 35, "homework": homework},
                **options,
            )
            fields = result.structuredContent.keys()
            if name in {"plain", "clean_notes"}:
                assert not PHOTO_HINTS.intersection(fields), (name, sorted(fields))
            paper_info = result.structuredContent.get("paper") or {}
            focus_info = result.structuredContent.get("paper_focus_check") or {}
            samples[name] = {
                "bytes": size(result),
                "hint_fields": sorted(SAVE_HINTS.intersection(fields)),
                "scene": paper_info.get("scene"),
                "alignment": paper_info.get("alignment"),
                "ruled": paper_info.get("ruled"),
                "focus_status": focus_info.get("status"),
            }
    return samples


async def run(command):
    with TemporaryDirectory() as directory:
        root = Path(directory)
        home = root / "existing_metrics"
        home.mkdir()
        params = server_params(command, home)
        async with stdio_client(params) as streams, ClientSession(*streams) as c:
            info = await c.initialize()
            tools = await c.list_tools()
            names = {t.name for t in tools.tools}
            metrics = {
                "instructions_bytes": len((info.instructions or "").encode("utf-8")),
                "tools": len(names),
                "tools_list_bytes": size(tools),
                "tool_schema_bytes": {tool.name: size(tool) for tool in tools.tools},
            }
            font_tool = next((tool for tool in tools.tools if tool.name == "list_fonts"), None)
            if font_tool and "include_sample_guidance" in font_tool.inputSchema["properties"]:
                query = {"query": "李国夫", "source": "bundled", "limit": 1}
                default = await call(c, "list_fonts", **query)
                compact = await call(c, "list_fonts", **query, include_sample_guidance=False)
                assert default.structuredContent["entries"]
                assert {
                    key: value for key, value in default.structuredContent.items() if key != "sample_guidance"
                } == compact.structuredContent
                metrics["known_font_lookup_text_bytes"] = {
                    name: sum(len(block.text.encode("utf-8")) for block in result.content if block.type == "text")
                    for name, result in (("default", default), ("compact", compact))
                }
                metrics["known_font_lookup_result_bytes"] = {"default": size(default), "compact": size(compact)}
                assert metrics["known_font_lookup_text_bytes"]["compact"] < metrics["known_font_lookup_text_bytes"]["default"]
            paper = Path(__file__).resolve().parent / "fixtures" / "ruled.png"
            data = base64.b64encode(paper.read_bytes()).decode()
            md = "排版试稿\n![纸张](data:image/png;base64," + data + ")\n复查结尾。"
            draft = (
                await call(
                    c,
                    "save_section",
                    markdown=md,
                    style={"font": "志莽行书.ttf", "seed": 42},
                )
            ).structuredContent
            key = {"draft_id": draft["draft_id"], "revision": draft["revision"]}
            excerpt = await call(c, "read_section", **key)
            metrics["read_default_bytes"] = size(excerpt)
            metrics["read_contains_image_uri"] = (
                "data:image/" in excerpt.structuredContent["markdown"]
            )
            preview = await call(c, "preview_handwriting", **key)
            metrics["image_preview_bytes"] = size(preview)
            if "adjust_glyphs" in names:
                summary = await call(c, "read_section", **key, view="summary")
                raw = await call(c, "read_section", **key, view="source")
                assert (
                    "markdown" not in summary.structuredContent
                    and raw.structuredContent["markdown"] == md[:1000]
                )
                assert (
                    excerpt.structuredContent["markdown"]
                    == "排版试稿\n![纸张](attachment)\n复查结尾。"
                )
                metrics["summary_bytes"] = size(summary)
                index = await call(c, "describe_controls")
                metrics["control_index_bytes"] = size(index)
                group = await call(c, "describe_controls", group="ink", **key)
                assert set(group.structuredContent["controls"]) == set(
                    group.structuredContent["values"]
                )
                metrics["ink_controls_with_values_bytes"] = size(group)
                layout = await call(
                    c, "preview_handwriting", view="layout", limit=2, **key
                )
                metrics["two_glyph_layout_bytes"] = size(layout)
                metrics["layout_image_blocks"] = sum(
                    b.type == "image" for b in layout.content
                )
            if "annotate_review" in names:
                plain = await call(c, "preview_handwriting", **key, view="review")
                metrics["plain_review_bytes"] = size(plain)
                photo = await call(
                    c, "save_section", markdown="春风又绿江南岸。", paper_path=str(paper),
                    style={"font": "志莽行书.ttf", "seed": 42},
                )
                photo_id = photo.structuredContent["draft_id"]
                review = await call(
                    c, "preview_handwriting", draft_id=photo_id, revision=1, view="review",
                )
                metrics["photo_review_bytes"] = size(review)
                if "photo_appearance" in review.structuredContent:
                    metrics["photo_appearance_bytes"] = json_size(review.structuredContent["photo_appearance"])
                await call(c, "save_section", draft_id=photo_id, expected_revision=1, markdown="第二节")
                archive = await call(
                    c, "read_section", draft_id=photo_id, view="review",
                    review_id=review.structuredContent["review_id"],
                )
                metrics["archived_photo_review_bytes"] = size(archive)
        metrics["scenario_save_bytes"] = await scenario_samples(command, root)
        print(json.dumps(metrics, ensure_ascii=False))


if __name__ == "__main__":
    asyncio.run(run(sys.argv[1]))
