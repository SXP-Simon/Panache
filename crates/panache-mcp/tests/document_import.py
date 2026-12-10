# /// script
# requires-python = ">=3.11"
# dependencies = ["mcp>=1.12,<2", "Pillow"]
# ///
"""Import real PDF/Word files through MCP stdio, then preview and export them."""

import argparse
import asyncio
import base64
import io
import os
import re
import random
import shutil
from pathlib import Path
from tempfile import TemporaryDirectory
from zipfile import ZipFile

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
from PIL import Image

from mcp_client import call, open_db
from document_edit import verify_title_edit


FIXTURES = Path(__file__).resolve().parents[2] / "handwriting-core/tests/fixtures/documents"
STYLE = {"homework": True, "seed": 20261210, "font_size": 28}


def snapshot(home):
    with open_db(home) as db:
        return list(db.iterdump())


async def source(client, draft_id):
    chunks, offset = [], 0
    while offset is not None:
        result = (await call(client, "read_section", draft_id=draft_id, section=1,
                             revision=1, view="source", offset=offset, limit=4000)).structuredContent
        chunks.append(result["markdown"])
        offset = result["next_offset"]
    return "".join(chunks)


def in_order(text, expected):
    offset = 0
    for part in expected:
        found = text.find(part, offset)
        assert found >= 0, f"Missing or out of order: {part!r}"
        offset = found + len(part)


async def import_file(client, path, *, warnings=(), **extra):
    saved = (await call(client, "import_document", document_path=str(path),
                        style=STYLE, **extra)).structuredContent
    assert saved["status"] == "imported", saved
    assert saved["warnings"] == list(warnings), saved
    assert saved["revision"] == 1 and saved["section"] == 1 and saved["sections"] == 1
    return saved


async def confirmation(client, home, path, warning):
    original = snapshot(home)
    # Omitting the flag and explicitly declining partial extraction are both read-only.
    for extra in ({}, {"allow_partial": False}):
        result = await call(client, "import_document", document_path=str(path), **extra)
        data = result.structuredContent
        assert data["status"] == "confirmation_required", data
        assert data["warnings"] == [warning], data
        assert "draft_id" not in data
        assert snapshot(home) == original, "Confirmation created or changed a draft"


async def rendered(client, draft_id):
    preview = await call(client, "preview_handwriting", draft_id=draft_id, page=1)
    png = base64.b64decode(next(block.data for block in preview.content if block.type == "image"),
                          validate=True)
    with Image.open(io.BytesIO(png)) as image:
        assert image.format == "PNG" and min(image.size) > 100
        assert sum(image.convert("L").histogram()[:100]) > 200, "Preview has no visible ink"
    exported = (await call(client, "export_handwriting", draft_id=draft_id,
                           format="pdf")).structuredContent
    assert 1 <= exported["pages"] < 8
    assert Path(exported["path"]).read_bytes().startswith(b"%PDF-")
    return png


async def verify(client, home):
    tools = {tool.name: tool for tool in (await client.list_tools()).tools}
    schema = tools["import_document"].inputSchema
    assert "document_path" in schema["required"]
    assert {"document_path", "title", "style", "allow_partial"} <= schema["properties"].keys()
    await verify_title_edit(client, home)

    # A copied file with a non-ASCII, spaced path exercises desktop path handling.
    local_word = home / "数学 作业.DOCX"
    shutil.copyfile(FIXTURES / "stem/stem-homework.docx", local_word)
    word = await import_file(client, local_word, title="导入的数学作业")
    word_source = await source(client, word["draft_id"])
    in_order(word_source, ["数学与物理作业", "分式化简", "矩阵运算", "运动学", "作业结束"])
    for number, heading in [(1, "分式化简"), (2, "矩阵运算"), (3, "运动学")]:
        assert re.search(rf"(?m)^{number}\.\s*{heading}", word_source)
    assert "data:image/" in word_source and "质量 m" in word_source and "外力 F" in word_source
    with open_db(home) as db:
        prepared = db.execute("SELECT prepared FROM sections WHERE draft=? AND revision=1 AND number=1",
                              (word["draft_id"],)).fetchone()[0]
    assert prepared == word_source, "Native imported formulas were reinterpreted as Markdown"
    assert "((a)/(b))/(c)" in word_source and "(F)/(m)" in word_source
    # Persistence must not depend on the original document remaining available.
    local_word.unlink()
    assert await source(client, word["draft_id"]) == word_source
    word_png = await rendered(client, word["draft_id"])
    summary = (await call(client, "read_section", draft_id=word["draft_id"],
                          view="summary")).structuredContent
    listed = (await call(client, "list_drafts")).structuredContent["drafts"]
    assert next(row for row in listed if row["draft_id"] == word["draft_id"])["title"] == "导入的数学作业"
    assert summary["style"]["homework"] is True and summary["style"]["seed"] == STYLE["seed"]
    # Exported PNG bytes and the visible first preview must come from the same draft.
    archive = (await call(client, "export_handwriting", draft_id=word["draft_id"],
                          format="zip")).structuredContent
    with ZipFile(archive["path"]) as package:
        assert package.read("0.png") == word_png

    lab_path = FIXTURES / "stem/stem-lab-notes.pdf"
    await confirmation(client, home, lab_path, "pdf_partial_text")
    lab = await import_file(client, lab_path, warnings=["pdf_partial_text"], allow_partial=True)
    lab_source = await source(client, lab["draft_id"])
    in_order(lab_source, ["弹簧振子实验笔记", "一、实验目的", "二、操作步骤", "三、测量记录",
                          "四、误差分析", "结论", "实验笔记结束"])
    assert all(part in lab_source for part in ("0.10", "6.30", "10.91", "降低手动计时"))
    await rendered(client, lab["draft_id"])

    for path, warning, expected in [
        (FIXTURES / "pdf-mixed-scanned-pages.pdf", "pdf_partial_text",
         "TEXT PAGE 1: required first paragraph.\n\nTEXT PAGE 3: required final paragraph."),
        (FIXTURES / "stem/unsupported-word-image.docx", "unsupported_word_image", "kept body"),
    ]:
        await confirmation(client, home, path, warning)
        saved = await import_file(client, path, warnings=[warning], allow_partial=True)
        assert await source(client, saved["draft_id"]) == expected

    # A normal embedded photograph may exceed the plain-text character limit.
    # Use deterministic incompressible pixels and retain the actual DOCX relationships.
    photo = Image.frombytes("RGB", (192, 192), random.Random(17).randbytes(192 * 192 * 3))
    buffer = io.BytesIO()
    photo.save(buffer, format="PNG")
    encoded = base64.b64encode(buffer.getvalue()).decode("ascii")
    assert len(encoded) > 100_000
    large_word = home / "large-inline-image.docx"
    replaced = 0
    with ZipFile(FIXTURES / "stem/stem-homework.docx") as original_package, ZipFile(large_word, "w") as package:
        for item in original_package.infolist():
            if item.filename.startswith("word/media/") and item.filename.endswith(".png"):
                package.writestr(item, buffer.getvalue())
                replaced += 1
            else:
                package.writestr(item, original_package.read(item))
    assert replaced > 0
    large = await import_file(client, large_word)
    with open_db(home) as db:
        stored_source, prepared = db.execute(
            "SELECT source,prepared FROM sections WHERE draft=? AND revision=1 AND number=1",
            (large["draft_id"],),
        ).fetchone()
    assert encoded in stored_source and encoded in prepared
    excerpt = (await call(client, "read_section", draft_id=large["draft_id"],
                          view="excerpt", limit=4000)).structuredContent["markdown"]
    assert "作业结束" in excerpt and "(attachment)" in excerpt and "base64," not in excerpt
    assert await source(client, large["draft_id"]) == stored_source
    revised = stored_source.replace("数学与物理作业", "修订后的数学与物理作业", 1)
    assert revised != stored_source and encoded in revised
    edited = (await call(client, "save_section", draft_id=large["draft_id"], expected_revision=1,
                         section=1, markdown=revised)).structuredContent
    assert edited["revision"] == 2 and edited["source_format"] == "engine"
    with open_db(home) as db:
        current = db.execute(
            "SELECT source,prepared FROM sections WHERE draft=? AND revision=2 AND number=1",
            (large["draft_id"],),
        ).fetchone()
    assert current == (revised, revised)

    appended = (await call(client, "save_section", draft_id=large["draft_id"], expected_revision=2,
                           markdown="导入后的补充说明。")).structuredContent
    assert appended["revision"] == 3 and appended["sections"] == 2
    # Count current text, excluding image payloads and replaced historical sections.
    for revision, text in [(3, "甲" * 55_000), (4, "乙" * 55_000)]:
        changed = (await call(client, "save_section", draft_id=large["draft_id"],
                              expected_revision=revision, section=2, markdown=text)).structuredContent
        assert changed["revision"] == revision + 1 and changed["sections"] == 2
    before_limit = snapshot(home)
    over_limit = await client.call_tool("save_section", {
        "draft_id": large["draft_id"], "expected_revision": 5, "markdown": "丙" * 50_000,
    })
    assert over_limit.isError, "Combined visible text exceeded the draft limit"
    assert snapshot(home) == before_limit, "Rejected append changed the imported draft"
    over_limit = await client.call_tool("save_section", {
        "draft_id": large["draft_id"], "section": 1, "expected_revision": 5,
        "markdown": revised.replace("修订后的数学与物理作业", "甲" * 100_001, 1),
    })
    assert over_limit.isError and "text_limit" in over_limit.content[0].text
    assert snapshot(home) == before_limit, "Rejected engine-source edit changed the draft"
    over_limit = await client.call_tool("save_section", {"markdown": "甲" * 100_001})
    assert over_limit.isError, "New Markdown source still uses the input character limit"
    assert snapshot(home) == before_limit, "Rejected Markdown created a draft"

    directory = home / "directory.docx"
    directory.mkdir()
    invalid = [
        ("relative.docx", "invalid_document_path"),
        ("https://example.invalid/homework.pdf", "invalid_document_path"),
        (str(home / "missing.docx"), "invalid_document_path"),
        (str(directory), "invalid_document_path"),
    ]
    for filename, contents, code in [
        ("old.doc", b"legacy word", "unsupported_document"),
        ("picture.png", b"not a document", "unsupported_document"),
        ("broken.docx", b"not a zip archive", "invalid_document"),
        ("broken.pdf", b"not a PDF", "invalid_document"),
    ]:
        path = home / filename
        path.write_bytes(contents)
        invalid.append((str(path), code))
    empty_word = home / "empty.docx"
    with ZipFile(empty_word, "w") as package:
        package.writestr("word/document.xml", '<w:document xmlns:w="http://schemas.openxmlformats.org/'
                         'wordprocessingml/2006/main"><w:body><w:p/></w:body></w:document>')
    invalid.append((str(empty_word), "no_document_text"))
    scanned_pdf = home / "scanned-only.pdf"
    photo.save(scanned_pdf, format="PDF")
    invalid.append((str(scanned_pdf), "no_document_text"))
    oversized = home / "oversized.pdf"
    with oversized.open("wb") as stream:
        stream.truncate(32 * 1024 * 1024 + 1)
    invalid.append((str(oversized), "upload_limit"))
    original = snapshot(home)
    for path, code in invalid:
        result = await client.call_tool("import_document", {"document_path": path, "allow_partial": True})
        assert result.isError, (path, result)
        assert result.structuredContent["code"] == code, (path, result.structuredContent)
        assert snapshot(home) == original, f"Rejected import changed stored drafts: {path}"
    print("PDF/Word MCP: real STEM import, source persistence, PNG/PDF/ZIP, partial confirmation and rejection atomicity passed.")


async def run(binary, arguments):
    with TemporaryDirectory(prefix="panache-document-import-") as temporary:
        home = Path(temporary).resolve()
        params = StdioServerParameters(
            command=str(binary.resolve()), args=arguments, cwd=str(home),
            env={**os.environ, "PANACHE_MCP_HOME": str(home),
                 "PANACHE_USER_FONT_DIR": str(home / "fonts")},
        )
        async with stdio_client(params) as streams, ClientSession(*streams) as client:
            await client.initialize()
            await verify(client, home)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--server-arg", action="append", default=[])
    args = parser.parse_args()
    asyncio.run(run(args.binary, args.server_arg))
