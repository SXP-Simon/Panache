# /// script
# requires-python = ">=3.11"
# dependencies = ["mcp>=1.12,<2"]
# ///
"""Check real WriterStudio projects, receipts and publication through MCP stdio."""
import argparse
import asyncio
import base64
import json
import math
import os
from pathlib import Path
from tempfile import TemporaryDirectory

from mcp_client import call, isolated_session, open_db

TOOL = "export_writerstudio"
EXPERIMENT = """伏安法测电阻
电压表并联。
电流表串联。
调节变阻器。
稳定后读数。
记录电压 U，
电流 I。
断开开关。

| U | I |
| --- | --- |
| 2.0 | 0.2 |

R = 10 Ω"""


def manuscript(home):
    with open_db(home) as db:
        return [db.execute(f"SELECT * FROM {table} ORDER BY rowid").fetchall()
                for table in ("drafts", "sections", "settings", "glyph_edits",
                              "review_observations", "rsi_exports")]


async def export(client, key, sources, **options):
    progress = []

    async def report(value, total, message=None):
        progress.append(value)

    args = {**key, "width_mm": 148, "include_file": True, **options}
    result = await client.call_tool(TOOL, args, progress_callback=report)
    assert not result.isError, result.content[0]
    meta = result.structuredContent
    assert meta["draft_id"] == key["draft_id"] and meta["format"] == "wsproj"
    assert meta["pages"] == len(sources) and progress == list(range(1, len(sources) + 1))
    assert meta["source_pages"] == [{"section": s, "page": p} for s, p in sources]
    if not args.get("all_pages"):
        assert (meta["section"], meta["page"]) == sources[0]
    if "revision" in args:
        assert meta["revision"] == args["revision"]
    path = Path(meta["path"])
    raw = path.read_bytes()
    assert path.suffix == ".wsproj" and meta["export_id"] in path.name
    resources = [item.resource for item in result.content if item.type == "resource"]
    if args["include_file"]:
        assert meta["file_transfer"] == {"status": "included", "max_bytes": 512 * 1024}
        assert len(resources) == 1 and resources[0].mimeType == "application/json"
        assert base64.b64decode(resources[0].blob, validate=True) == raw
    else:
        assert not resources and "file_transfer" not in meta
    data = json.loads(raw)
    assert data["format"] == "writerstudio-project" and "machine" not in data
    assert all(word in meta["notice"] for word in ("未连接设备", "使用上次使用的参数", "起点标记", "轴向"))
    doc, stats = data["doc"], data["metadata"]["panache"]
    assert stats["mode"] == meta["requested_mode"] == args.get("mode", "hybrid")
    assert stats["pen_mm"] == meta["pen_mm"] == args.get("pen_mm", 0.35)
    assert stats["compensation"] == meta["compensation"] == args.get("compensation", "off")
    assert meta["mode"] == ("hybrid" if meta["native_strokes"] else "estimated_centerlines")
    sheets = [doc] if len(sources) == 1 else doc["pages"]
    assert len(sheets) == len(stats["pages"]) == len(sources)
    for field in ("strokes", "native_strokes", "extra_strokes", "pen_down_mm"):
        assert math.isclose(meta[field], sum(p[field] for p in stats["pages"]))
    for i, (sheet, row) in enumerate(zip(sheets, stats["pages"], strict=True), 1):
        assert row["page"] == args.get("page", i)
        assert sheet["page"]["width"] == meta["width_mm"] == 148
        assert sheet["page"]["height"] == meta["height_mm"] == 210
        strokes = [s for obj in sheet["objects"] for s in obj["strokes"]]
        assert len(strokes) == row["strokes"] > 0
        length = sum(math.dist(a, b) for stroke in strokes
                     for a, b in zip(stroke["pts"], stroke["pts"][1:]))
        assert math.isclose(length, row["pen_down_mm"])
    return meta, [sheet["objects"] for sheet in sheets]


async def check_draft(client, home):
    schema = next(t.inputSchema for t in (await client.list_tools()).tools if t.name == TOOL)
    assert set(schema["required"]) == {"draft_id", "width_mm"}
    defaults = {
        "all_pages": False,
        "format": "wsproj",
        "mode": "hybrid",
        "compensation": "off",
        "pen_mm": 0.35,
    }
    assert all(schema["properties"][k]["default"] == v for k, v in defaults.items())
    saved = (await call(client, "save_section", markdown="甲",
                        style={"seed": 23, "font": "李国夫手写体.ttf", "font_size": 64,
                               "hand_drawn_tables": True})).structuredContent
    key = {"draft_id": saved["draft_id"]}
    await call(client, "tune_handwriting", **key, expected_revision=1,
               changes={"width": 740, "height": 1050, "left_margin": 90,
                        "top_margin": 90, "line_spacing": 110, "paper": "ruled",
                        "strikethrough_probability": 0})
    for invalid in ({"width_mm": 0}, {"width_mm": 1000}, {"page": 0}, {"page": 2},
                    {"section": 0}, {"section": 2, "all_pages": True}, {"revision": 3},
                    {"all_pages": True, "page": 1}, {"all_pages": True, "format": "svg"},
                    {"all_pages": True, "format": "gcode"}, {"format": "svg", "gcode": {}},
                    {"format": "gcode", "gcode": {"draw_feed_mm_min": 5}},
                    {"format": "gcode", "gcode": {"lift": {"kind": "servo", "pen_up_pwm": 50, "pen_down_pwm": 50}}},
                    {"format": "dxf"}, {"pen_mm": 0.09}, {"pen_mm": 2.1},
                    {"mode": "outline"}, {"compensation": "on"}, {"rsi_task_id": "unused"},
                    {"machine": {}}):
        assert (await client.call_tool(TOOL, {**key, "width_mm": 148, **invalid})).isError, invalid

    async def single(revision):
        meta, [objects] = await export(client, key, [(1, 1)], revision=revision)
        assert meta["mode"] == "estimated_centerlines" and meta["extra_strokes"] == 0
        pts = [p for obj in objects for s in obj["strokes"] for p in s["pts"]]
        # The ruled paper must leave no paths outside the single character.
        assert all(0 < x < 70 and 140 < y < 210 for x, y in pts)
        return pts, objects

    before, _ = await single(2)
    glyph = (await call(client, "preview_handwriting", **key,
                        view="layout")).structuredContent["glyphs"][0]
    await call(client, "adjust_glyphs", **key, ids=[glyph["id"]], section=1, page=1,
               expected_revision=2, dx=50, dy=20)
    moved, first = await single(3)
    assert abs(min(x for x, _ in moved) - min(x for x, _ in before) - 10) < 0.5
    assert abs(min(y for _, y in moved) - min(y for _, y in before) + 4) < 0.5
    assert before == (await single(2))[0]
    plan = (await call(client, "plan_cleanup", **key)).structuredContent
    assert plan["plan_id"] is None and len(plan["entries"]) == 3
    assert all(entry["class"] == "delivered_report_only" for entry in plan["entries"])

    await call(client, "save_section", **key, expected_revision=3, markdown=EXPERIMENT)
    original = manuscript(home)
    sources = [(1, 1), (2, 1), (2, 2)]
    whole, pages = await export(client, key, sources, all_pages=True)
    assert whole["revision"] == 4 and pages[0] == first
    assert (await single(4))[1] == first
    _, section = await export(client, key, sources[1:], section=2, all_pages=True)
    assert pages[1:] == section
    _, [second] = await export(client, key, [(2, 1)], section=2)
    assert second == section[0]
    selected = dict(section=2, page=2)
    table, [hybrid] = await export(client, key, [(2, 2)], **selected)
    assert hybrid == pages[2] and 0 < table["native_strokes"] < table["strokes"]
    svg_res = await call(client, TOOL, **key, width_mm=148, **selected, format="svg", include_file=True)
    svg_meta = svg_res.structuredContent
    assert svg_meta["format"] == "svg" and svg_meta["pages"] == 1
    assert svg_meta["path"].endswith(".svg") and svg_meta["strokes"] == table["strokes"]
    svg_raw = Path(svg_meta["path"]).read_bytes()
    svg_resources = [item.resource for item in svg_res.content if item.type == "resource"]
    assert len(svg_resources) == 1 and svg_resources[0].mimeType == "image/svg+xml"
    assert base64.b64decode(svg_resources[0].blob, validate=True) == svg_raw
    svg_text = svg_raw.decode("utf-8")
    assert 'width="148mm" height="210mm" viewBox="0 0 148 210"' in svg_text
    svg_layered = await call(
        client, TOOL, **key, width_mm=148, **selected, format="svg", svg_grouping="by_color"
    )
    layered_text = Path(svg_layered.structuredContent["path"]).read_text(encoding="utf-8")
    assert 'inkscape:groupmode="layer"' in layered_text and "xmlns:inkscape=" in layered_text
    assert (await client.call_tool(
        TOOL, {**key, "width_mm": 148, **selected, "format": "json", "svg_grouping": "by_color"}
    )).isError
    assert (await client.call_tool(
        TOOL, {**key, "width_mm": 148, **selected, "format": "svg", "max_segment_mm": 0.8}
    )).isError
    svg_plan = (await call(client, "plan_cleanup", **key)).structuredContent
    assert any(e["id"] == svg_meta["export_id"] and e["format"] == "svg"
               and e["class"] == "delivered_report_only" for e in svg_plan["entries"])

    json_res = await call(
        client, TOOL, **key, width_mm=148, all_pages=True, format="json",
        max_segment_mm=0.8, include_file=True,
    )
    json_meta = json_res.structuredContent
    assert json_meta["format"] == "json" and json_meta["pages"] == len(sources)
    assert json_meta["air_travel_mm"] > 0 and json_meta["path"].endswith(".json")
    json_raw = Path(json_meta["path"]).read_bytes()
    json_data = json.loads(json_raw)
    assert json_data["format"] == "panache-plotter" and json_data["origin"] == "top_left"
    assert len(json_data["pages"]) == len(sources)
    sample_stroke = json_data["pages"][0]["blocks"][0]["strokes"][0]
    assert len(sample_stroke["pressure"]) == len(sample_stroke["pts"])
    assert len(json_data["pages"][0]["pens"]) >= 1
    assert sample_stroke["color"].startswith("#")
    for blk in json_data["pages"][2]["blocks"]:
        for st in blk["strokes"]:
            for a, b in zip(st["pts"], st["pts"][1:]):
                assert math.dist(a, b) <= 0.802
    assert len(json_data["pages"][0]["stats"]["ink_bbox_mm"]) == 4
    assert json_data["pages"][0]["stats"]["estimated_seconds"] > 0
    assert len(json_meta["ink_bbox_mm"]) == 4 and json_meta["estimated_seconds"] > 0
    json_plan = (await call(client, "plan_cleanup", **key)).structuredContent
    assert any(e["id"] == json_meta["export_id"] and e["format"] == "json"
               and e["class"] == "delivered_report_only" for e in json_plan["entries"])

    z_res = await call(client, TOOL, **key, width_mm=148, **selected, format="gcode", include_file=True)
    z_meta = z_res.structuredContent
    assert z_meta["format"] == "gcode" and z_meta["pages"] == 1 and z_meta["path"].endswith(".gcode")
    assert len(z_meta["ink_bbox_mm"]) == 4 and z_meta["estimated_seconds"] > 0
    z_raw = Path(z_meta["path"]).read_bytes()
    z_text = z_raw.decode("utf-8")
    assert "G0 Z3" in z_text and "G1 Z0" in z_text and "M2" in z_text
    assert "; Bounds: " in z_text and "; Est. time: " in z_text
    assert all(len(line) < 72 for line in z_text.splitlines())
    z_resources = [item.resource for item in z_res.content if item.type == "resource"]
    assert len(z_resources) == 1 and z_resources[0].mimeType == "text/plain; charset=utf-8"
    assert base64.b64decode(z_resources[0].blob, validate=True) == z_raw

    frame_res = await call(
        client, TOOL, **key, width_mm=148, **selected, format="gcode",
        gcode={"mode": "frame", "bed_mm": [160, 220]},
    )
    frame_text = Path(frame_res.structuredContent["path"]).read_text(encoding="utf-8")
    assert "; Pen-up dry-run framing rectangle" in frame_text and "G1 Z" not in frame_text
    assert (await client.call_tool(
        TOOL, {**key, "width_mm": 148, **selected, "format": "gcode",
               "gcode": {"offset_mm": [180, 0], "bed_mm": [160, 220]}},
    )).isError
    assert (await client.call_tool(
        TOOL, {**key, "width_mm": 148, "all_pages": True, "format": "hpgl"},
    )).isError
    assert (await client.call_tool(
        TOOL, {**key, "width_mm": 148, **selected, "format": "svg", "hpgl": {}},
    )).isError
    assert (await client.call_tool(
        TOOL, {**key, "width_mm": 148, **selected, "format": "hpgl", "hpgl": {"velocity_cm_s": 0}},
    )).isError
    assert (await client.call_tool(
        TOOL, {**key, "width_mm": 148, **selected, "format": "gcode", "gcode": {"dot_dwell_ms": 2001}},
    )).isError
    assert (await client.call_tool(
        TOOL, {**key, "width_mm": 148, **selected, "format": "gcode", "gcode": {"merge_gap_mm": 1.5}},
    )).isError
    assert (await client.call_tool(
        TOOL, {**key, "width_mm": 148, **selected, "format": "hpgl", "hpgl": {"merge_gap_mm": 1.5}},
    )).isError

    hpgl_res = await call(
        client, TOOL, **key, width_mm=148, **selected, format="hpgl",
        hpgl={"velocity_cm_s": 14, "bed_mm": [160, 220]}, include_file=True,
    )
    hpgl_meta = hpgl_res.structuredContent
    assert hpgl_meta["format"] == "hpgl" and hpgl_meta["pages"] == 1 and hpgl_meta["path"].endswith(".hpgl")
    hpgl_raw = Path(hpgl_meta["path"]).read_bytes()
    hpgl_text = hpgl_raw.decode("ascii")
    assert hpgl_text.startswith("IN;\nVS14;\nSP1;\n") and hpgl_text.endswith("PU0,0;\nSP0;\n")
    assert "-0" not in hpgl_text and all(len(line) < 72 and line.endswith(";") for line in hpgl_text.splitlines())
    hpgl_resources = [item.resource for item in hpgl_res.content if item.type == "resource"]
    assert len(hpgl_resources) == 1 and hpgl_resources[0].mimeType == "application/vnd.hp-hpgl; charset=utf-8"
    assert base64.b64decode(hpgl_resources[0].blob, validate=True) == hpgl_raw

    hpgl_merged = await call(
        client, TOOL, **key, width_mm=148, **selected, format="hpgl",
        hpgl={"velocity_cm_s": 14, "bed_mm": [160, 220], "merge_gap_mm": 0.25},
    )
    hpgl_merged_text = Path(hpgl_merged.structuredContent["path"]).read_text(encoding="ascii")
    assert hpgl_merged_text.count("PU") <= hpgl_text.count("PU")
    assert all(len(line) < 72 and line.endswith(";") for line in hpgl_merged_text.splitlines())

    servo_res = await call(
        client, TOOL, **key, width_mm=148, **selected, format="gcode",
        gcode={"lift": {"kind": "servo", "pen_up_pwm": 35, "pen_down_pwm": 95, "dwell_ms": 120}, "dot_dwell_ms": 80, "merge_gap_mm": 0.2},
    )
    servo_meta = servo_res.structuredContent
    servo_text = Path(servo_meta["path"]).read_text(encoding="utf-8")
    assert "M3 S35" in servo_text and "M3 S95" in servo_text and "G4 P0.12" in servo_text
    assert all(len(line) < 72 for line in servo_text.splitlines())
    gcode_plan = (await call(client, "plan_cleanup", **key)).structuredContent
    assert any(e["id"] == z_meta["export_id"] and e["format"] == "gcode"
               and e["class"] == "delivered_report_only" for e in gcode_plan["entries"])
    assert any(e["id"] == hpgl_meta["export_id"] and e["format"] == "hpgl"
               and e["class"] == "delivered_report_only" for e in gcode_plan["entries"])

    plain, [traced] = await export(client, key, [(2, 2)], **selected, mode="centerline",
                                   include_file=False)
    assert plain["native_strokes"] == 0 and traced != hybrid
    for level in ("light", "full"):
        extra, _ = await export(client, key, [(2, 2)], **selected, compensation=level, pen_mm=0.27)
        assert extra["native_strokes"] == table["native_strokes"]
        assert extra["strokes"] - table["strokes"] == extra["extra_strokes"] > 0
        assert extra["pen_down_mm"] > table["pen_down_mm"]
    press_ws, _ = await export(client, key, [(2, 2)], **selected, compensation="pressure", pen_mm=0.27)
    assert press_ws["extra_strokes"] == 0 and press_ws["native_strokes"] == table["native_strokes"]
    press_ws_doc = json.loads(Path(press_ws["path"]).read_text(encoding="utf-8"))
    press_ws_strokes = [s for o in press_ws_doc["doc"]["objects"] for s in o["strokes"]]
    assert any("widths" in s for s in press_ws_strokes)
    press_json = (await call(
        client, TOOL, **key, width_mm=148, **selected, format="json", compensation="pressure", pen_mm=0.27,
    )).structuredContent
    press_jdoc = json.loads(Path(press_json["path"]).read_text(encoding="utf-8"))
    assert press_jdoc["compensation"] == "pressure"
    p_strokes = [s for b in press_jdoc["pages"][0]["blocks"] for s in b["strokes"]]
    assert any(s["kind"] == "centerline" and len(s.get("widths_mm", [])) == len(s["pts"]) for s in p_strokes)
    assert all("widths_mm" not in s for s in p_strokes if s["kind"] != "centerline")
    assert manuscript(home) == original

    # A blank final section must not publish the preceding, otherwise valid pages.
    await call(client, "save_section", **key, expected_revision=4, markdown="空")
    glyph = (await call(client, "preview_handwriting", **key, section=3,
                        view="layout")).structuredContent["glyphs"][0]
    await call(client, "adjust_glyphs", **key, ids=[glyph["id"]], section=3, page=1,
               expected_revision=5, opacity=0)
    plan = (await call(client, "plan_cleanup", **key)).structuredContent
    failed = await client.call_tool(TOOL, {**key, "width_mm": 148, "all_pages": True})
    assert failed.isError and "writerstudio_blank" in failed.content[0].text
    assert (await call(client, "plan_cleanup", **key)).structuredContent == plan
    replay, _ = await export(client, key, sources, all_pages=True, revision=4)
    assert Path(whole["path"]).read_bytes() == Path(replay["path"]).read_bytes()

    # Calibration sheet export works offline across formats and enforces page=1.
    assert (await client.call_tool(
        TOOL, {**key, "width_mm": 148, "calibration": True, "all_pages": True},
    )).isError
    assert (await client.call_tool(
        TOOL, {**key, "width_mm": 148, "calibration": True, "page": 2},
    )).isError
    assert (await client.call_tool(
        TOOL, {**key, "width_mm": 148, "calibration_height_mm": 210},
    )).isError
    cal_json = (await call(
        client, TOOL, **key, width_mm=148, calibration=True, calibration_height_mm=210,
        format="json",
    )).structuredContent
    assert cal_json["calibration"] is True and cal_json["width_mm"] == 148 and cal_json["height_mm"] == 210
    assert cal_json["native_strokes"] == cal_json["strokes"] and cal_json["extra_strokes"] == 0
    cal_doc = json.loads(Path(cal_json["path"]).read_text(encoding="utf-8"))
    assert len(cal_doc["pages"][0]["blocks"]) == 4
    cal_g = (await call(
        client, TOOL, **key, width_mm=148, calibration=True, calibration_height_mm=210,
        format="gcode", gcode={"dot_dwell_ms": 80, "bed_mm": [160, 220]},
    )).structuredContent
    cal_g_text = Path(cal_g["path"]).read_text(encoding="utf-8")
    assert "G4 P0.08\n" in cal_g_text and all(len(l) < 72 for l in cal_g_text.splitlines())
    cal_h = (await call(
        client, TOOL, **key, width_mm=148, calibration=True, calibration_height_mm=210,
        format="hpgl", hpgl={"velocity_cm_s": 15, "bed_mm": [160, 220]},
    )).structuredContent
    cal_h_text = Path(cal_h["path"]).read_text(encoding="ascii")
    assert cal_h_text.startswith("IN;\nVS15;\nSP1;\n") and cal_h_text.endswith("PU0,0;\nSP0;\n")


async def check_limits(client):
    # Each line fills a small sheet. Each section fits, but 100 + 101 exceeds the draft limit.
    saved = (await call(client, "save_section", markdown="\n".join(["实验记录"] * 100),
                        style={"font": "李国夫手写体.ttf", "font_size": 36, "seed": 23})).structuredContent
    key = {"draft_id": saved["draft_id"]}
    await call(client, "tune_handwriting", **key, expected_revision=1,
               changes={"width": 286, "height": 100, "line_spacing": 58, "line_spacing_sigma": 0,
                        "left_margin": 10, "right_margin": 10, "top_margin": 10, "bottom_margin": 10})
    await call(client, "save_section", **key, expected_revision=2, markdown="\n".join(["甲"] * 101))
    args = dict(**key, width_mm=148, all_pages=True, include_file=True)
    large = await call(client, TOOL, **args, section=1, compensation="full")
    meta = large.structuredContent
    assert meta["pages"] == 100 and meta["file_transfer"]["status"] == "too_large"
    assert Path(meta["path"]).stat().st_size > 512 * 1024
    assert not any(item.type == "resource" for item in large.content)
    failed = await client.call_tool(TOOL, args)
    assert failed.isError and "page_limit" in failed.content[0].text
    plan = (await call(client, "plan_cleanup", **key)).structuredContent
    assert [entry["id"] for entry in plan["entries"]] == [meta["export_id"]]


async def check_svg_font(client, home):
    svg_font_path = home / "mini_hershey.svg"
    svg_font_path.write_text(
        """<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg">
  <defs>
    <font id="MiniEMS" horiz-adv-x="500">
      <font-face font-family="MiniEMS" units-per-em="1000" ascent="800" descent="-200"/>
      <glyph unicode=" " horiz-adv-x="280"/>
      <glyph unicode="A" horiz-adv-x="600" d="M 50 0 L 300 700 L 550 0 M 140 260 H 460"/>
      <glyph unicode="H" horiz-adv-x="600" d="M 100 0 V 700 M 500 0 V 700 M 100 350 H 500"/>
      <glyph unicode="O" horiz-adv-x="600" d="M 300 700 C 50 700 50 0 300 0 S 550 700 300 700 Z"/>
    </font>
  </defs>
</svg>
""",
        encoding="utf-8",
    )
    saved = (await call(client, "save_section", markdown="AHO",
                        style={"seed": 19, "font": "李国夫手写体.ttf", "font_size": 24})).structuredContent
    key = {"draft_id": saved["draft_id"]}
    await call(client, "tune_handwriting", **key, expected_revision=1,
               font_path=str(svg_font_path),
               changes={"width": 740, "height": 1050, "left_margin": 80,
                        "top_margin": 80, "line_spacing": 50,
                        "strikethrough_probability": 0})
    meta = (await call(client, TOOL, **key, width_mm=148, mode="hybrid")).structuredContent
    assert meta["strokes"] >= 6 and meta["native_strokes"] == meta["strokes"], meta


async def run(binary):
    root = Path(__file__).resolve().parents[3]
    os.environ["PANACHE_MARKDOWN_WORKER"] = str(root / "app/web/prepare-text-worker.js")
    os.environ["PANACHE_FONT_DIR"] = str(root / "assets/font_assets")
    with TemporaryDirectory() as home:
        async with isolated_session(binary, Path(home)) as (client, _):
            await check_draft(client, Path(home))
            await check_svg_font(client, Path(home))
            await check_limits(client)
            photo = await call(client, "save_section", markdown="纸面透视",
                               paper_path=str(Path(__file__).resolve().parent / "fixtures/ruled.png"),
                               paper_guides=[{"row": 0, "left": [75, 100], "right": [320, 84]},
                                             {"row": 6, "left": [30, 395], "right": [377, 374]}])
            failed = await client.call_tool(TOOL, {"draft_id": photo.structuredContent["draft_id"],
                                                   "width_mm": 148, "all_pages": True})
            assert failed.isError and "透视" in failed.content[0].text
            print("WriterStudio sections, pages, edits, replay, paths, limits and delivery OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    asyncio.run(run(parser.parse_args().binary.resolve(strict=True)))
