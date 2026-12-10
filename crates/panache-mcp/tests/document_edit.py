# /// script
# requires-python = ">=3.11"
# dependencies = ["mcp>=1.12,<2"]
# ///
"""Imported engine source survives edits, restart and historical reads over MCP stdio."""

import argparse
import asyncio
import base64
import copy
from pathlib import Path
from tempfile import TemporaryDirectory
import xml.etree.ElementTree as ET
from zipfile import ZipFile

from mcp_client import call, isolated_session, open_db


FIXTURE = Path(__file__).resolve().parents[2] / "handwriting-core/tests/fixtures/documents/stem/stem-homework.docx"
WORD = "{http://schemas.openxmlformats.org/wordprocessingml/2006/main}"


def document(path, paragraphs, *, stem=False):
    with ZipFile(FIXTURE) as original, ZipFile(path, "w") as package:
        root = ET.fromstring(original.read("word/document.xml"))
        body = root.find(WORD + "body")
        if not stem:
            picture = next(p for p in body.iter(WORD + "p") if p.find(".//" + WORD + "drawing") is not None)
            picture = copy.deepcopy(picture)
            body.clear()
            body.append(picture)
        for index, value in enumerate(paragraphs):
            paragraph = ET.Element(WORD + "p")
            ET.SubElement(ET.SubElement(paragraph, WORD + "r"), WORD + "t").text = value
            body.insert(index, paragraph)
        for item in original.infolist():
            package.writestr(item, ET.tostring(root, encoding="utf-8") if item.filename == "word/document.xml"
                             else original.read(item))


async def source(client, draft, revision, section=1):
    chunks, offset = [], 0
    while offset is not None:
        result = (await call(client, "read_section", draft_id=draft, section=section,
                             revision=revision, view="source", offset=offset, limit=4000)).structuredContent
        chunks.append(result["markdown"])
        offset = result["next_offset"]
    return "".join(chunks), result["source_format"]


def stored(home, draft, revision, section=1):
    with open_db(home) as db:
        return db.execute("SELECT source,prepared FROM sections WHERE draft=? AND number=? AND revision=?",
                          (draft, section, revision)).fetchone()


async def preview(client, draft, revision):
    response = await call(client, "preview_handwriting", draft_id=draft, revision=revision,
                          section=1, page=1, view="image")
    return base64.b64decode(next(block.data for block in response.content if block.type == "image"), validate=True)


async def verify_title_edit(client, home):
    """Small corruption regression also included in the CI-covered import smoke test."""
    rich_path = home / "literal-stem.docx"
    document(rich_path, ["Title", "> 0", "The prices are $5 and $10.", "* and ** are wildcards."], stem=True)
    imported = (await call(client, "import_document", document_path=str(rich_path),
                           style={"seed": 37})).structuredContent
    draft = imported["draft_id"]
    assert imported["source_format"] == "engine"
    original, format_name = await source(client, draft, 1)
    assert format_name == "engine" and stored(home, draft, 1) == (original, original)
    assert all(value in original for value in ["> 0", "$5 and $10", "* and **", "data:image/", "(F)/(m)"])
    rich_path.unlink()
    revised = original.replace("Title", "Revised title", 1)
    saved = (await call(client, "save_section", draft_id=draft, section=1,
                        expected_revision=1, markdown=revised)).structuredContent
    assert saved["source_format"] == "engine" and saved["revision"] == 2
    assert stored(home, draft, 2) == (revised, revised), "Unedited source or image payload changed"
    assert await source(client, draft, 1) == (original, "engine")
    assert await source(client, draft, 2) == (revised, "engine")
    return draft, original, revised


async def regression(binary):
    with TemporaryDirectory(prefix="panache-document-edit-") as temporary:
        home = Path(temporary).resolve()
        plain_path = home / "plain-image.docx"
        document(plain_path, ["Alpha", "", "Beta", ""])
        async with isolated_session(binary, home) as (client, _):
            draft, original, revised = await verify_title_edit(client, home)
            original_png = await preview(client, draft, 1)
            revised_png = await preview(client, draft, 2)
            assert original_png != revised_png
            # Complex imported sections still reject the restricted plain-line shortcut atomically.
            with open_db(home) as db:
                before = list(db.iterdump())
            rejected = await client.call_tool("replace_section_text", {"draft_id": draft, "section": 1,
                "expected_revision": 2, "old_text": "Revised title", "new_text": "Another title"})
            assert rejected.isError
            with open_db(home) as db:
                assert list(db.iterdump()) == before
            # Appending to an imported draft retains the normal Markdown contract.
            appended = (await call(client, "save_section", draft_id=draft, expected_revision=2,
                                   markdown="# Added\n\n**Bold**")).structuredContent
            assert appended["source_format"] == "markdown" and appended["section"] == 2
            raw, prepared = stored(home, draft, 3, 2)
            assert raw != prepared and "Added" in prepared and "#" not in prepared and "**" not in prepared
            plain = (await call(client, "import_document", document_path=str(plain_path))).structuredContent["draft_id"]
            plain_source, _ = await source(client, plain, 1)
            assert plain_source.startswith("Alpha\n\nBeta\n\n") and "\n![" in plain_source
            replaced = (await call(client, "replace_section_text", draft_id=plain, section=1,
                                   expected_revision=1, old_text="Alpha", new_text="Gamma")).structuredContent
            assert replaced["source_format"] == "engine"
            expected_plain = plain_source.replace("Alpha", "Gamma", 1)
            assert stored(home, plain, 2) == (expected_plain, expected_plain)
            # Markdown in a new draft still passes through preparation on every edit.
            markdown = (await call(client, "save_section", markdown="# Original\n\n**Text**")).structuredContent
            markdown_id = markdown["draft_id"]
            await call(client, "save_section", draft_id=markdown_id, section=1, expected_revision=1,
                       markdown="# Changed\n\n**Text**")
            raw, prepared = stored(home, markdown_id, 2)
            assert raw != prepared and "Changed" in prepared and "#" not in prepared and "**" not in prepared

        async with isolated_session(binary, home) as (client, _):
            assert await source(client, draft, 1) == (original, "engine")
            assert await source(client, draft, 2) == (revised, "engine")
            assert await source(client, draft, 3) == (revised, "engine")
            assert (await source(client, draft, 3, 2))[1] == "markdown"
            assert await preview(client, draft, 1) == original_png
            assert await preview(client, draft, 2) == revised_png
            final = revised.replace("Revised title", "Final title", 1)
            await call(client, "save_section", draft_id=draft, section=1, expected_revision=3, markdown=final)
            assert stored(home, draft, 4) == (final, final)
            assert await source(client, draft, 1) == (original, "engine")
            assert await source(client, plain, 2) == (expected_plain, "engine")
            await call(client, "replace_section_text", draft_id=plain, section=1, expected_revision=2,
                       old_text="Gamma", new_text="Delta")
            final_plain = plain_source.replace("Alpha", "Delta", 1)
            assert stored(home, plain, 3) == (final_plain, final_plain)
            assert await source(client, plain, 1) == (plain_source, "engine")
    print("Document edits: native source, assets, Markdown, replacement limits, restart and historical previews passed.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    args = parser.parse_args()
    asyncio.run(regression(args.binary.resolve()))
