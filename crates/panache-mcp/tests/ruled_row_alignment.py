"""Compare MCP's ruled-row review with visible pixels on a perspective worksheet."""

import argparse
import asyncio
from pathlib import Path
from statistics import median
from tempfile import TemporaryDirectory

from PIL import Image, ImageDraw

from coursework_form import finished_image, ink_mask
from mcp_client import call, isolated_session


def worksheet(path):
    paper = Image.new("RGB", (520, 460), "#faf7ef")
    draw = ImageDraw.Draw(paper)
    lines = []
    for row in range(10):
        y = 48 + 25 * row + row * (row + 1) // 2
        left = [62 - 4 * row, y]
        right = [432 + 5 * row, y - 12 - row]
        draw.line((tuple(left), tuple(right)), fill="#90949a", width=2)
        lines.append((left, right))
    paper.save(path)
    return paper, lines


def line_y(line, x):
    (lx, ly), (rx, ry) = line
    return ly + (x - lx) * (ry - ly) / (rx - lx)


def row_pixels(mask, lines):
    # The oracle uses only the known printed lines and the source/PNG difference.
    # Attribute pixels to a cell using its local boundaries at that x.
    rows = [[] for _ in lines[1:]]
    for y in range(mask.height):
        for x in range(mask.width):
            if not mask.getpixel((x, y)):
                continue
            for row, (upper, lower) in enumerate(zip(lines, lines[1:])):
                top = y - line_y(upper, x)
                bottom = line_y(lower, x) - y
                if min(top, bottom) >= 0:
                    rows[row].append((x, y))
                    break
            else:
                raise AssertionError(f"Ink outside all writable cells at {(x, y)}")
    return rows


async def verify(client, directory):
    path = directory / "row-alignment.png"
    paper, lines = worksheet(path)
    guides = [
        {"row": row, "left": left, "right": right}
        for row, (left, right) in enumerate(lines[1:])
    ]
    text = ["春风", "夏雨", "秋叶", "冬雪"]
    saved = await call(
        client, "save_section", markdown="\n\n".join(text), paper_path=str(path),
        paper_guides=guides,
        style={"font": "李国夫手写体.ttf", "font_size": 19, "seed": 35, "homework": True},
    )
    key = {"draft_id": saved.structuredContent["draft_id"], "section": 1, "page": 1}

    async def render(revision):
        result = await call(client, "preview_handwriting", **key, revision=revision)
        return ink_mask(paper, finished_image(result)), result.structuredContent["ruled_row_check"]

    before, initial = await render(1)
    assert initial["occupied_cells"] == len(text)
    rows = row_pixels(before, lines)
    assert [i for i, pixels in enumerate(rows) if pixels] == list(range(len(text)))
    for index, pixels in enumerate(rows[:len(text)]):
        clearance = min(
            min(y - line_y(lines[index], x), line_y(lines[index + 1], x) - y)
            for x, y in pixels
        )
        assert clearance > 0.5, (index, clearance)
        inset = min(p[0] for p in pixels) - guides[index]["left"][0]
        assert -3 <= inset < 12, (index, inset)

    # Displace exactly one line until visible ink straddles a ruling, with an
    # intentional left inset. Leave the other rows and the reference guides fixed.
    layout = (await call(
        client, "preview_handwriting", **key, revision=1, view="layout", limit=32,
    )).structuredContent
    ids = [g["id"] for g in layout["glyphs"] if g.get("text") in set(text[1])]
    assert len(ids) == 2
    selected = rows[1]
    # The shift should leave some ink above and some below the same sloping line.
    dy = round(median(line_y(lines[2], x + 44) - y for x, y in selected))
    await call(client, "adjust_glyphs", **key, expected_revision=1, ids=ids, dx=44, dy=dy)
    after, check = await render(2)
    contact = [
        (x, y) for x in range(90, 180) for y in range(75, 125)
        if after.getpixel((x, y)) and abs(line_y(lines[2], x) - y) <= 1
    ]
    assert contact, "Adjusted strokes must independently reproduce visible contact"
    assert check["possible_contact_cells"] >= 1
    stored = (await call(client, "read_section", **key, revision=2, view="review")).structuredContent
    assert stored["review_id"] is None
    crop = await call(client, "preview_handwriting", **check["preview_arguments"])
    assert sum(block.type == "image" for block in crop.content) == 2
    review = (await call(client, "preview_handwriting", **key, revision=2, view="review")).structuredContent
    records = review["evidence"]["ruled_rows"]["rows"]
    assert records == check["rows"]
    shifted = next(r for r in records if r["row"] == 1)
    assert shifted["min_lower_clearance_px"] <= 1, shifted
    assert shifted["start_offset_px"] >= 35, shifted
    assert "ruled_row_check" in review
    export = (await call(client, "export_handwriting", draft_id=key["draft_id"], revision=2, format="zip")).structuredContent
    flagged, = export["review"]["pages_with_ruled_row_flags"]
    assert flagged["review_id"] == review["review_id"] and flagged["flagged_cells"] >= 1


async def main(binary):
    with TemporaryDirectory() as temp:
        async with isolated_session(binary, Path(temp)) as (client, _):
            await verify(client, Path(temp))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    asyncio.run(main(parser.parse_args().binary.resolve()))
