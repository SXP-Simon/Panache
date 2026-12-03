# /// script
# requires-python = ">=3.11"
# dependencies = ["mcp>=1.12,<2", "Pillow"]
# ///
"""Run the prepared-literal regression and old adjusted-draft replay over stdio."""

import argparse
import asyncio
import base64
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
from zipfile import ZipFile

from PIL import Image

from mcp_client import call, clone_home, isolated_session, open_db

CIRCUIT = (
    r"\begin{circuitikz}\draw (0,0) to[C,l=$\qty{100}{\micro\farad}$] (4,0);\end{circuitikz}"
)
ROOT = r"\frac{\sqrt{\sqrt{5}}+1}{2}"
HEADER = f"# RC\n\n**正文** ${ROOT}$\n\n代码 `{ROOT}`，双反引号 ``a ` {ROOT}``。"
FOOTER = "\n\n**保留**末尾位置。"
CODE = f"```tex\n{CIRCUIT}\n*p = a < b;\n---\nret = x;\n```"
STYLE = {"font": "霞鹜文楷.ttf", "font_size": 26, "seed": 8675309}
OPEN, CLOSE = "\u2063\u2060", "\u2063\u2064"


def sha(data):
    return sha256(data).hexdigest()


def rgb(png):
    return Image.open(BytesIO(png)).convert("RGB").tobytes()


def stored_section(home, key):
    with open_db(home) as db:
        return db.execute(
            "SELECT source, prepared FROM sections WHERE draft=? AND number=1 ORDER BY revision DESC LIMIT 1",
            (key["draft_id"],),
        ).fetchone()


def stored_edits(home, key):
    with open_db(home) as db:
        return json.loads(db.execute(
            "SELECT edits FROM glyph_edits WHERE draft=? ORDER BY revision DESC LIMIT 1",
            (key["draft_id"],),
        ).fetchone()[0])


async def save(client, source):
    result = (await call(client, "save_section", markdown=source, style=STYLE)).structuredContent
    return {name: result[name] for name in ("draft_id", "revision")}


async def source_check(client, key, source):
    read = (await call(client, "read_section", **key, view="source")).structuredContent
    assert read["markdown"] == source


async def export_pngs(client, key):
    receipt = (await call(client, "export_handwriting", **key, format="zip")).structuredContent
    with ZipFile(receipt["path"]) as archive:
        return [archive.read(name) for name in archive.namelist() if name.endswith(".png")]


async def layouts(client, key, n, drawings_only=False):
    pages = []
    for page in range(1, n+1):
        items, offset = [], 0
        while offset is not None:
            packet = (await call(client, "preview_handwriting", **key, view="layout", page=page,
                                 offset=offset, limit=32, drawings_only=drawings_only)).structuredContent
            items.extend(packet["glyphs"])
            offset = packet["next_offset"]
        pages.append(items)
    return pages


async def snapshot(client, key, home):
    stored = stored_section(home, key)
    pngs = await export_pngs(client, key)
    membership = []
    for page in range(1, len(pngs) + 1):
        await call(client, "preview_handwriting", **key, view="review", page=page)
        with open_db(home) as db:
            digest, = db.execute(
                "SELECT content_sha256 FROM review_observations WHERE draft=? AND revision=? AND page=? "
                "ORDER BY rowid DESC LIMIT 1", (key["draft_id"], key["revision"], page),
            ).fetchone()
        assert len(digest) == 64
        membership.append(digest)
    return {
        "prepared_sha256": sha(stored[1].encode()),
        "png_sha256": [sha(png) for png in pngs],
        "rgb_sha256": [sha(rgb(png)) for png in pngs],
        "layout": await layouts(client, key, len(pngs)),
        "ids_and_source_ranges_sha256": membership,
    }


async def place(client, key, glyph, page, target):
    result = (await call(client, "adjust_glyphs", draft_id=key["draft_id"],
                         expected_revision=key["revision"], section=1, page=page,
                         ids=[glyph], place_center=target)).structuredContent
    return {**key, "revision": result["revision"]}


async def verify_new(client, home, source, directory, tag, current):
    key = await save(client, source)
    await source_check(client, key, source)
    raw, prepared = stored_section(home, key)
    assert raw == source
    pngs = await export_pngs(client, key)
    drawings = await layouts(client, key, len(pngs), drawings_only=True)
    n = sum(g["kind"] == "native_diagram" for page in drawings for g in page)
    if current:
        assert n == 1 and len(pngs) == 1, (n, len(pngs), prepared)
        assert prepared.count(OPEN) == prepared.count(CLOSE) == 3
        assert f"{OPEN}{ROOT}{CLOSE}" in prepared
        assert f"{OPEN}a ` {ROOT}{CLOSE}" in prepared
        assert f"{OPEN}{CIRCUIT}\n*p = a < b;\n---\nret = x;{CLOSE}" in prepared
        assert "(√(√(5))+1)/(2)" in prepared
        preview = await call(client, "preview_handwriting", **key, view="image", fresh=True)
        img = base64.b64decode(next(item.data for item in preview.content if item.type == "image"))
        assert rgb(img) == rgb(pngs[0])
        pdf = (await call(client, "export_handwriting", **key, format="pdf")).structuredContent
        prefix = directory / f"{tag}-pdf-image"
        subprocess.run(["pdfimages", "-png", pdf["path"], str(prefix)], check=True)
        assert rgb(Path(f"{prefix}-000.png").read_bytes()) == rgb(img)
        (directory / f"{tag}.pdf").write_bytes(Path(pdf["path"]).read_bytes())
    else:
        # The desired assertion above demonstrably fails at the original PR head.
        assert n == 2 and OPEN not in prepared and len(pngs) >= 2, (n, len(pngs), prepared)
    (directory / f"{tag}.txt").write_text(prepared)
    for i, png in enumerate(pngs, 1):
        (directory / f"{tag}-{i}.png").write_bytes(png)
    return key, dict(native_diagrams=n, pages=len(pngs), prepared_sha256=sha(prepared.encode()),
                     rgb_sha256=[sha(rgb(png)) for png in pngs])


async def run(args, temporary):
    old_home = temporary / "old"
    old_home.mkdir()
    os.environ["PANACHE_FONT_DIR"] = str(args.fonts.resolve())
    os.environ["PANACHE_MARKDOWN_WORKER"] = str(args.baseline_worker.resolve())
    samples = [f"{HEADER}\n\n{a}\n\n{b}{FOOTER}" for a,b in [(CIRCUIT,CODE),(CODE,CIRCUIT)]]
    report = {"baseline": [], "fixed": []}
    async with isolated_session(args.baseline.resolve(), old_home) as (client, _):
        for n, source in enumerate(samples, 1):
            old, info = await verify_new(client, old_home, source, args.output, f"baseline-{n}", False)
            report["baseline"].append(info)
        old_pages = await export_pngs(client, old)
        targets = []
        for page, center in [(1, [88,99]), (len(old_pages), [310,356])]:
            layout = (await call(client, "preview_handwriting", **old, view="layout",
                                 page=page, limit=1)).structuredContent
            targets.append((page, layout["glyphs"][0]["id"], center))
        for page, glyph, center in targets:
            old = await place(client, old, glyph, page, center)
        evidence = await snapshot(client, old, old_home)
        assert evidence["png_sha256"] != [sha(png) for png in old_pages]
        for page, glyph, expected_center in targets:
            item = next(g for g in evidence["layout"][page-1] if g["id"] == glyph)
            center = [sum(p[i] for p in item["current_photo_quad"]) / 4 for i in range(2)]
            assert all(abs(a-b) <= 1 for a,b in zip(center,expected_center)), (center,expected_center)
        edits = stored_edits(old_home, old)
        assert len(edits["glyphs"]) == 2
        raw_prepared = stored_section(old_home, old)
        assert edits["key"] == sha(b"panache-fine-9\0" + raw_prepared[1].encode() + bytes(3))

        plain_source = "姓名\n保留普通字词"
        plain = await save(client, plain_source)
        plain_evidence = await snapshot(client, plain, old_home)
        assert any("text" in g for p in plain_evidence["layout"] for g in p), plain_evidence

    new_home = clone_home(old_home, "updated")
    os.environ["PANACHE_MARKDOWN_WORKER"] = str(args.worker.resolve())
    async with isolated_session(args.current.resolve(), new_home) as (client, _):
        await source_check(client, old, samples[-1])
        assert stored_section(new_home, old) == raw_prepared
        assert stored_edits(new_home, old) == edits
        assert await snapshot(client, old, new_home) == evidence
        assert await snapshot(client, plain, new_home) == plain_evidence
        for n, source in enumerate(samples, 1):
            _, info = await verify_new(client, new_home, source, args.output, f"fixed-{n}", True)
            report["fixed"].append(info)
    report["replay"] = dict(targets=targets, edits=edits, evidence=evidence,
                            plain_layout=plain_evidence["layout"])
    (args.output / "report.json").write_text(json.dumps(report, ensure_ascii=False, indent=2))
    print(json.dumps({key:report[key] for key in ("baseline","fixed")}, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for parameter in ("baseline", "baseline_worker", "current", "worker", "fonts", "output"):
        parser.add_argument(parameter, type=Path)
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory() as root:
        asyncio.run(run(args, Path(root)))
