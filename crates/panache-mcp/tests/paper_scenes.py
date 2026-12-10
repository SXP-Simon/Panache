# /// script
# dependencies = ["mcp>=1.12,<2", "Pillow"]
# ///
"""Exercise paper-scene routing over stdio and audit first-export PNGs on known paper.

Use --baseline only with a server that predates paper_scene. JSON output reports tool
recommendations separately from actual calls; a hint is not a client invocation.
on_ruling_pixels counts newly visible ink touching the original drawn strokes;
contact_pixels counts ink within one vertical pixel of the ideal line center.
"""

import argparse
import asyncio
import hashlib
import io
import json
from pathlib import Path
from tempfile import TemporaryDirectory
from zipfile import ZipFile

from PIL import Image, ImageChops, ImageDraw, ImageFilter

from coursework_form import ink_mask
from mcp_client import call, isolated_session, open_db
from ruled_row_alignment import line_y
from rsi_opt_in import session

ROWS = ["春风入窗", "夏雨初晴", "秋叶满庭", "冬雪映月"]
PHOTO_HINTS = {"photo_ink_preview_arguments", "paper_focus_check", "ruled_layout_guidance"}
INSPECTION_GUIDANCE = "photo_inspection_guidance"


def assert_photo_inspection(response):
    guidance = response.structuredContent[INSPECTION_GUIDANCE]
    assert all(part in guidance for part in ("无法查看", "可用测量", "请用户", "可读性"))
    assert any(item.type == "text" and guidance in item.text for item in response.content)
    assert any(item.type == "image" for item in response.content)


def paper_fixture(kind, path):
    """Return the photographed pixels and independently drawn baseline endpoints."""
    width, height = (442, 380) if kind == "tinted" else (520, 460)
    paper = Image.new("RGB", (width, height), "#edf4fc" if kind == "tinted" else "#faf8f1")
    draw = ImageDraw.Draw(paper)
    if kind in {"photo", "shadow"}:
        # Uneven illumination is independent of whether rulings converge.
        for x in range(width):
            level = 182 + x * 68 // width
            draw.line((x, 0, x, height), fill=(level, level - 3, level - 11))
    lines = []
    if kind != "blank":
        for row in range(10):
            if kind == "photo":
                y = 48 + 25 * row + row * (row + 1) // 2
                left, right = (62 - 4 * row, y), (432 + 5 * row, y - 12 - row)
            elif kind == "tinted":
                y = 27 + row * 32
                left, right = (12, y), (width - 12, y)
            else:
                y = 48 + row * 36
                left, right = (24, y), (width - 24, y)
            draw.line((left, right), fill="#87939c", width=2)
            lines.append((left, right))
        if kind in {"photo", "soft"}:
            # Defocus one side while retaining sharp samples elsewhere.
            blurred = paper.filter(ImageFilter.GaussianBlur(radius=2))
            paper.paste(blurred.crop((320, 0, width, height)), (320, 0))
    paper.save(path)
    return paper, lines


def measure(paper, result, lines):
    assert result.size == paper.size
    mask = ink_mask(paper, result)
    box = mask.getbbox()
    assert box, "The exported page must contain visible writing"
    total = mask.histogram()[255]
    metrics = {"ink_pixels": total, "png_pixel_sha256": hashlib.sha256(result.tobytes()).hexdigest()}
    if lines:
        pixels = mask.load()
        contact = 0
        occupancy = {}
        for x in range(box[0], box[2]):
            heights = [line_y(line, x) for line in lines]
            for y in range(box[1], box[3]):
                if pixels[x, y]:
                    contact += any(abs(y - baseline) <= 1 for baseline in heights)
                    cell = sum(y > baseline for baseline in heights)
                    occupancy[cell] = occupancy.get(cell, 0) + 1
        # Exact two-pixel printed strokes before any photographic blur.
        ruling_mask = Image.new("L", paper.size)
        draw = ImageDraw.Draw(ruling_mask)
        for line in lines:
            draw.line(line, fill=255, width=2)
        overlap = ImageChops.darker(mask, ruling_mask).histogram()[255]
        metrics.update(contact_pixels=contact, on_ruling_pixels=overlap, ink_by_cell=occupancy)
    return metrics


async def run_case(client, home, name, kind, scene, expected, baseline):
    path = home / f"{name}.png"
    paper, lines = paper_fixture(kind, path)
    kwargs = {}
    if scene and not baseline:
        kwargs["paper_scene"] = scene
    if name == "photo-guided":
        kwargs["paper_guides"] = [
            {"row": row, "left": a, "right": b} for row, (a, b) in enumerate(lines[1:])
        ]
    calls = []
    review_images = 0

    async def invoke(tool, **arguments):
        calls.append(tool)
        return await call(client, tool, **arguments)

    style = {"homework": True, "seed": 35}
    if name == "tinted-default-style":
        style["seed"] = 79
    elif name != "tablet-default-style":
        style.update(font="李国夫手写体.ttf", font_size=19)
    saved = (await invoke(
        "save_section", markdown="\n\n".join(ROWS), paper_path=str(path),
        style=style, **kwargs,
    )).structuredContent
    key = {"draft_id": saved["draft_id"], "revision": 1}
    hints = sorted(PHOTO_HINTS.intersection(saved))
    observed = saved["paper"].get("scene")
    if not baseline:
        assert observed == expected, (name, observed, expected, saved["paper"])
        auto_source = "measured_flat_paper" if expected == "clean_notes" else "conservative_fallback"
        assert saved["paper"]["scene_source"] == ("requested" if scene else auto_source), name
        if expected == "photographed":
            assert "photo_ink_preview_arguments" in hints and "paper_focus_check" in hints, (name, hints)
            if saved["paper"]["alignment"] == "unverified":
                assert saved["placement_guidance"], name
        else:
            assert not hints, (name, hints)
        if expected == "artwork":
            assert saved["paper"]["alignment"] == "original_canvas", saved["paper"]

    # Follow the server's one actionable initial photo hint, when present.
    preview_args = saved.get("photo_ink_preview_arguments")
    photo_review = None
    if preview_args:
        response = await invoke("preview_handwriting", **preview_args)
        photo_review = response.structuredContent
        review_images = sum(item.type == "image" for item in response.content)
        if not baseline:
            assert_photo_inspection(response)
    delivery = await invoke("export_handwriting", format="zip", **key)
    exported = delivery.structuredContent
    if not baseline and expected in {"artwork", "clean_notes"}:
        assert "experience_reflection" not in exported
        assert not any("局部墨迹可见性尚未核验" in block.text for block in delivery.content if block.type == "text")
    assert exported["pages"] == 1 and exported["revision"] == 1
    with ZipFile(exported["path"]) as archive:
        assert archive.namelist() == ["0.png"]
        with Image.open(io.BytesIO(archive.read("0.png"))) as decoded:
            page = decoded.convert("RGB")
    if photo_review and preview_args["view"] == "review":
        assert exported["review"]["zip_pixels"]["pages_matching_latest_review"] == 1, name
    metrics = measure(paper, page, lines)
    if name == "photo-guided":
        assert metrics["contact_pixels"] == 0, metrics
        assert set(metrics["ink_by_cell"]) == set(range(1, len(ROWS) + 1)), metrics
    if not baseline and expected == "clean_notes":
        assert metrics["on_ruling_pixels"] == 0, metrics
    if not baseline and expected in {"clean_notes", "photographed"} and kind in {"flat", "soft", "shadow", "tinted"}:
        assert metrics["on_ruling_pixels"] < metrics["ink_pixels"] * 0.01, metrics
        occupied = sorted(metrics["ink_by_cell"])
        assert occupied == list(range(occupied[0], occupied[0] + len(ROWS))), metrics
    if not baseline:
        # An audit-only lookup after delivery tests persistence without inflating
        # the measured path to the first export.
        summary = (await call(client, "read_section", view="summary", **key)).structuredContent
        assert summary["paper"]["scene"] == observed, name
        if name in {"tablet-declared", "tablet-as-art"}:
            look = await call(client, "preview_handwriting", view="image", **key)
            assert {"ruled_row_check", INSPECTION_GUIDANCE}.isdisjoint(look.structuredContent)
            assert sum(item.type == "image" for item in look.content) == 1
        if name == "tablet-declared":
            check = await call(client, "preview_handwriting", view="review", **key)
            assert check.structuredContent["review_id"]
            assert "ruled_row_check" in check.structuredContent
            assert INSPECTION_GUIDANCE not in check.structuredContent
        if name in {"tablet-declared", "tablet-as-art", "blank-uncertain"}:
            tuned = (await call(
                client, "tune_handwriting", draft_id=key["draft_id"], expected_revision=1,
                changes={"font_size": 20},
            )).structuredContent
            assert tuned["fine_layout"] == "inspect_again"
            assert "ruled_layout_guidance" not in tuned
    return {"case": name, "scene": observed, "alignment": saved["paper"]["alignment"],
            "review_images": review_images,
            "save_photo_hints": hints, "calls": calls, **metrics}


async def continued_photo(binary, home, preserve):
    path = home / "faint-ruled.png"
    paper, lines = paper_fixture("flat", path)
    paper.point(lambda channel: 235 + channel * 20 // 255).save(path)
    guides = [
        {"row": row, "left": left, "right": right}
        for row, (left, right) in enumerate(lines[1:])
    ]
    view = "image" if preserve else "review"
    async with session(binary, home, preserve=preserve) as (client, _):
        saved = (await call(
            client, "save_section", markdown=ROWS[0], paper_path=str(path),
            paper_scene="photographed", paper_guides=guides,
            style={"font": "李国夫手写体.ttf", "font_size": 19, "seed": 35, "homework": True},
        )).structuredContent
        assert saved["paper"]["ruled"]
        if focus := saved.get("paper_focus_check"):
            assert focus["status"] == "insufficient_edge_support", focus
        assert saved["photo_ink_preview_arguments"]["view"] == view
        assert "ruled_row_check" in saved["ruled_layout_guidance"]

        draft_id = saved["draft_id"]
        continued = (await call(
            client, "save_section", draft_id=draft_id, expected_revision=1, markdown=ROWS[1],
        )).structuredContent
        assert "paper_focus_check" not in continued
        assert "ruled_row_check" in continued.get("ruled_layout_guidance", ""), continued
        args = {"draft_id": draft_id, "revision": 2, "section": 2, "page": 1, "view": view}
        assert continued["photo_ink_preview_arguments"] == args
        async def check_page(revision):
            response = await call(client, "preview_handwriting", **{**args, "revision": revision})
            assert_photo_inspection(response)
            assert response.structuredContent["revision"] == revision
            assert "ruled_row_check" in response.structuredContent
            assert ("review_id" in response.structuredContent) == (not preserve)

        async def tune(expected_revision, **options):
            return await call(
                client, "tune_handwriting", draft_id=draft_id, expected_revision=expected_revision,
                **options,
            )

        def assert_recheck(response, revision, calibration=False):
            receipt = response.structuredContent
            assert receipt["revision"] == revision
            assert receipt["fine_layout"] == "inspect_again"
            assert receipt["fine_layout_guidance"]["arguments"] == {
                "draft_id": draft_id, "revision": revision, "view": "layout",
            }
            guidance = receipt["ruled_layout_guidance"]
            assert f"revision {revision}" in guidance and f"view={view}" in guidance
            assert "affected page" in guidance and "ruled_row_check" in guidance
            assert ("calibration change" in guidance) == calibration
            assert any(item.type == "text" and guidance in item.text for item in response.content)

        await check_page(2)
        reflow = await tune(2, changes={"font_size": 20})
        assert_recheck(reflow, 3)
        assert reflow.structuredContent["paper"] is None
        await check_page(3)

        region = [[0, 0], [240, 0], [240, 200], [0, 200]]
        crop_args = {**args, "revision": 3, "region": region}
        local = await call(client, "preview_handwriting", **{**crop_args, "view": "review"})
        assert_photo_inspection(local)
        assert local.structuredContent["after"]["region"]["ink_pixels"] > 0
        finished = await call(
            client, "preview_handwriting", **{**crop_args, "view": "image"}, export_blur_px=0.6,
        )
        assert_photo_inspection(finished)

        equal = (await tune(3, changes={"font_size": 20})).structuredContent
        assert (equal["revision"], equal["changed"], equal["fine_layout"]) == (3, False, "preserved")
        assert {"fine_layout_guidance", "ruled_layout_guidance"}.isdisjoint(equal)
        ink = (await tune(3, changes={"ink_opacity": 92})).structuredContent
        assert (ink["revision"], ink["changed"], ink["fine_layout"]) == (4, True, "preserved")
        assert {"fine_layout_guidance", "ruled_layout_guidance"}.isdisjoint(ink)
        font = Path(__file__).resolve().parents[3] / "assets/font_assets/霞鹜文楷.ttf"
        assert_recheck(await tune(4, font_path=str(font)), 5)
        assert_recheck(await tune(5, paper_guides=[]), 6, calibration=True)

        if not preserve:
            plain = (await call(client, "save_section", markdown=ROWS[0])).structuredContent
            look = await call(
                client, "preview_handwriting", draft_id=plain["draft_id"], revision=1, view="image",
            )
            assert INSPECTION_GUIDANCE not in look.structuredContent

        with open_db(home) as db:
            count = db.execute("SELECT count(*) FROM review_observations").fetchone()[0]
        assert count == 2 * int(not preserve)
        print(json.dumps({"case": "continued-photo", "mode": view, "checks": count}))


async def main(binary, baseline, selected):
    # The explicit complex intent on a perfectly straight sheet tests intent
    # precedence independently of the heuristic and the guided photo scenario.
    cases = [
        ("tablet-default-style", "flat", None, "clean_notes"),
        ("tinted-default-style", "tinted", None, "clean_notes"),
        ("tablet-auto", "flat", None, "clean_notes"),
        ("tablet-declared", "flat", "clean_notes", "clean_notes"),
        ("tablet-as-photo", "flat", "photographed", "photographed"),
        ("tablet-as-art", "flat", "artwork", "artwork"),
        ("flat-shadow", "shadow", None, "photographed"),
        ("flat-soft-edge", "soft", None, "photographed"),
        ("photo-auto", "photo", None, "photographed"),
        ("photo-guided", "photo", "photographed", "photographed"),
        ("blank-uncertain", "blank", None, "photographed"),
    ]
    if not baseline and selected in {None, "continued-photo"}:
        with TemporaryDirectory() as directory:
            for preserve in (False, True):
                home = Path(directory) / ("preserved" if preserve else "ordinary")
                home.mkdir()
                await continued_photo(binary, home, preserve)
        if selected:
            return

    if selected:
        cases = [case for case in cases if case[0] == selected]
        if not cases:
            raise ValueError(f"Unknown case: {selected}")
    with TemporaryDirectory() as directory:
        home = Path(directory)
        async with isolated_session(binary, home) as (client, _):
            for args in cases:
                report = await run_case(client, home, *args, baseline)
                print(json.dumps(report, ensure_ascii=False), flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--baseline", action="store_true")
    parser.add_argument("--case", help="run one named fixture")
    options = parser.parse_args()
    asyncio.run(main(options.binary.resolve(), options.baseline, options.case))
