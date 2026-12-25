# /// script
# requires-python = ">=3.11"
# dependencies = ["mcp>=1.12,<2", "Pillow"]
# ///
"""Build the Worker, then run this regression against a real MCP server over stdio."""

import argparse
import asyncio
import base64
from contextlib import asynccontextmanager
import hashlib
from io import BytesIO
import json
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory
import zipfile

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
from PIL import Image, ImageChops

from mcp_client import call, open_db

ROOT = Path(__file__).resolve().parents[3]
CHEMISTRY = r"\ce{2H2 + O2 ->[\Delta] 2H2O}"
SIGNAL = r"\sigarrow{G}"
BUILTIN = "panache.mhchem-arrows"
CUSTOM = "community.control-theory"
DEFAULT_SOURCE = (
    f"Standard $\\frac{{1}}{{2}}$\n\nReaction ${CHEMISTRY}$\n\n"
    f"Literal `{CHEMISTRY}`\n\n**Markdown** only"
)
CUSTOM_SOURCE = (
    f"Signal $U {SIGNAL} Y$\n\nLiteral `{SIGNAL}`\n\n"
    + r"Course macro $\tf{1}{2}$" + "\n\nOriginal paragraph"
)
STYLE = {"font": "霞鹜文楷.ttf", "font_size": 40, "seed": 23}


def literal(value):
    return f"\u2063\u2060{value}\u2063\u2064"


@asynccontextmanager
async def session(args, home, *, catalog=None, baseline=False, worker=None):
    selected_worker = args.baseline_worker if baseline else (worker or args.worker)
    env = dict.fromkeys(("HOME", "USERPROFILE", "APPDATA", "LOCALAPPDATA", "XDG_DATA_HOME"), str(home))
    env.update(
        PANACHE_MCP_HOME=str(home),
        PANACHE_USER_FONT_DIR=str(home / "fonts"),
        PANACHE_FONT_DIR=str(args.fonts),
        PANACHE_MARKDOWN_WORKER=str(selected_worker),
    )
    if catalog is not None:
        env["PANACHE_MCP_TEX_PACKAGE_FILE"] = str(catalog)
    params = StdioServerParameters(command=str(args.baseline if baseline else args.binary), cwd=str(home), env=env)
    async with stdio_client(params) as streams, ClientSession(*streams) as client:
        yield client, await client.initialize()


def revision(receipt):
    return {field: receipt[field] for field in ("draft_id", "revision")}


def prepared(home, key, section=1):
    with open_db(home) as db:
        return db.execute(
            "SELECT prepared FROM sections WHERE draft=? AND revision=? AND number=?",
            (key["draft_id"], key["revision"], section),
        ).fetchone()[0]


def counts(home):
    with open_db(home) as db:
        return tuple(db.execute(f"SELECT count(*) FROM {table}").fetchone()[0]
                     for table in ("drafts", "sections", "draft_tex_packages"))


def snapshot_bytes(home, key):
    with open_db(home) as db:
        return db.execute(
            "SELECT octet_length(packages) FROM draft_tex_packages WHERE draft=?",
            (key["draft_id"],),
        ).fetchone()[0]


async def fail(client, name, contains, **args):
    result = await client.call_tool(name, args)
    assert result.isError and contains in result.content[0].text, result.content


async def save(client, source, **extra):
    return await call(client, "save_section", markdown=source, style=STYLE, **extra)


async def source_is(client, key, source, **extra):
    read = (await call(client, "read_section", **key, view="source", **extra)).structuredContent
    assert read["markdown"] == source, read


async def preview(client, key):
    result = await call(client, "preview_handwriting", **key, view="image")
    return base64.b64decode(next(block.data for block in result.content if block.type == "image"))


async def export(client, key, name, root, out):
    png = await preview(client, key)
    archive = (await call(client, "export_handwriting", **key, format="zip")).structuredContent
    assert archive["revision"] == key["revision"] and archive["pages"] == 1
    with zipfile.ZipFile(archive["path"]) as z:
        assert z.read("0.png") == png
    pdf = (await call(client, "export_handwriting", **key, format="pdf")).structuredContent
    assert pdf["revision"] == key["revision"] and pdf["pages"] == 1
    prefix = root / name
    subprocess.run(["pdfimages", "-png", pdf["path"], str(prefix)], check=True)
    with Image.open(BytesIO(png)) as expected, Image.open(f"{prefix}-000.png") as actual:
        assert expected.size == actual.size
        assert ImageChops.difference(expected.convert("RGB"), actual.convert("RGB")).getbbox() is None
    if out:
        (out / f"{name}.png").write_bytes(png)
        shutil.copyfile(pdf["path"], out / f"{name}.pdf")
    return png


def macro_package(package_id, command, template):
    return {
        "id": package_id,
        "name": package_id,
        "macros": [{"command": command, "args": 0, "template": template}],
    }


async def verify(args, root):
    home = root / "home"
    home.mkdir()
    catalog = root / "course.json"
    control = json.loads((ROOT / "examples/tex-packages/control-theory.panache-tex.json").read_text())
    override = macro_package("community.override", "sigarrow", "Q")
    override["macros"][0].update(args=1, template="Q(#1)")
    catalog.write_text(json.dumps({"packages": [control, override]}))
    reports = {}

    if args.baseline:
        async with session(args, home, baseline=True) as (client, info):
            legacy = revision((await save(client, DEFAULT_SOURCE)).structuredContent)
            await source_is(client, legacy, DEFAULT_SOURCE)
            legacy_text = prepared(home, legacy)
            assert f"${CHEMISTRY}$" in legacy_text and "⟦ arrow:" not in legacy_text
            legacy_png = await export(client, legacy, "legacy-before-upgrade", root, args.out)
            reports["baseline_server"] = info.serverInfo.name

    async with session(args, home, catalog=catalog) as (client, info):
        tools = {t.name: t for t in (await client.list_tools()).tools}
        assert "list_tex_packages" in info.instructions and "[]" in info.instructions
        assert "list_tex_packages" in tools
        schema = tools["save_section"].inputSchema["properties"]["tex_packages"]
        assert "Creation only" in schema["description"] and "32" in json.dumps(schema)
        listing = await call(client, "list_tex_packages")
        builtin_ids = [item["id"] for item in listing.structuredContent["builtins"] if item["default_enabled"]]
        assert len(builtin_ids) == 10 and listing.structuredContent["custom_ids"] == []
        assert len(listing.content[0].text.encode()) < 1600
        assert all(item["summary"] and "example" not in item for item in listing.structuredContent["builtins"])
        assert "standard_examples" not in listing.structuredContent
        for query, name in [(r"\begin{tikzcd}", "tikzcd"), ("推理树", "inferrule"),
                            ("三线表", "tabular"), ("qty", "qty"), ("crefrange", "crefrange")]:
            match = (await call(client, "list_tex_packages", query=query)).structuredContent
            example, = match["standard_examples"]
            assert example["name"] == name and "note" not in match
            result = await save(client, example["markdown"])
            assert result.structuredContent["revision"] == 1
        filtered = await call(client, "list_tex_packages", query="cearrow")
        chemistry, = filtered.structuredContent["builtins"]
        assert chemistry["id"] == BUILTIN and chemistry["default_enabled"]
        assert chemistry["command"] == r"\cearrow" and chemistry["example"] == r"\cearrow{->}{T}{p}"
        ce, = (await call(client, "list_tex_packages", query="ce")).structuredContent["builtins"]
        assert ce["id"] == BUILTIN and ce["command"] == r"\ce"
        laplace, = (await call(client, "list_tex_packages", query="Laplace transform")).structuredContent["builtins"]
        assert laplace["id"] == "panache.ee-signals" and laplace["example"] == r"f(t) \lpair F(s)"
        probability, = (await call(client, "list_tex_packages", query="概率 期望")).structuredContent["builtins"]
        assert probability["id"] == "panache.probability"
        assert "Standard TeX" in (await call(client, "list_tex_packages", query="frac")).structuredContent["note"]
        custom_list = await call(client, "list_tex_packages", query=SIGNAL.split("{")[0], include_custom=True)
        assert custom_list.structuredContent["builtins"] == []
        assert custom_list.structuredContent["custom_ids"] == [CUSTOM, "community.override"]
        assert all(item["syntax"] == r"\sigarrow{arg1}" for item in custom_list.structuredContent["custom_commands"])
        reports["discovery"] = {
            "tool_count": len(tools),
            "instructions_bytes": len(info.instructions.encode()),
            "default_catalog_bytes": len(listing.content[0].text.encode()),
            "save_selection_schema": schema,
            "default_catalog": listing.structuredContent,
            "custom_search": custom_list.structuredContent,
        }

        result = await save(client, DEFAULT_SOURCE)
        default = revision(result.structuredContent)
        assert result.structuredContent["tex_package_ids"] == builtin_ids
        assert "10 个 TeX 扩展包" in result.content[0].text and "formula_review" in result.structuredContent
        await source_is(client, default, DEFAULT_SOURCE)
        default_text = prepared(home, default)
        assert "Standard ½" in default_text and "Markdown only" in default_text
        assert "⟦ arrow: -> ; above=Δ ⟧" in default_text and f"Literal {literal(CHEMISTRY)}" in default_text
        default_png = await export(client, default, "default-builtins", root, args.out)

        result = await save(client, DEFAULT_SOURCE, tex_packages=[])
        empty = revision(result.structuredContent)
        assert result.structuredContent["tex_package_ids"] == []
        empty_text = prepared(home, empty)
        assert f"${CHEMISTRY}$" in empty_text and "Standard ½" in empty_text
        assert default_png != await preview(client, empty)
        if args.baseline:
            assert legacy_text == empty_text and legacy_png == await preview(client, empty)
        plain = "**Plain** Markdown"
        normal = revision((await save(client, plain)).structuredContent)
        opted_out = revision((await save(client, plain, tex_packages=[])).structuredContent)
        await source_is(client, normal, plain)
        assert prepared(home, normal) == prepared(home, opted_out) == "Plain Markdown"

        result = await save(client, CUSTOM_SOURCE, tex_packages=[BUILTIN, {"custom": CUSTOM}])
        custom = revision(result.structuredContent)
        assert result.structuredContent["tex_package_ids"] == [BUILTIN, CUSTOM]
        await source_is(client, custom, CUSTOM_SOURCE)
        custom_text = prepared(home, custom)
        assert "⟦ arrow: -> ; above=G ⟧" in custom_text
        assert f"Literal {literal(SIGNAL)}" in custom_text and "Course macro ½" in custom_text
        custom_png = await export(client, custom, "custom-v1", root, args.out)
        unselected = revision((await save(client, CUSTOM_SOURCE)).structuredContent)
        assert f"$U {SIGNAL} Y$" in prepared(home, unselected)

        ordering = [{"custom": CUSTOM}, {"custom": "community.override"}]
        for choices, expected in [(ordering, "Q(G)"), (ordering[::-1], "⟦ arrow: -> ; above=G ⟧")]:
            result = await save(client, CUSTOM_SOURCE, tex_packages=choices)
            assert result.structuredContent["tex_package_warning_count"] == 1
            assert "command_conflict" in result.content[0].text
            assert expected in prepared(home, revision(result.structuredContent))

        before = counts(home)
        for choices, error in [
            (["not.a.package"], "Unknown TeX package ID"),
            ([{"custom": "not.a.package"}], "Unknown TeX package ID"),
            ([BUILTIN, BUILTIN], "Duplicate TeX package ID"),
            ([BUILTIN] * 33, "at most 32"),
        ]:
            await fail(client, "save_section", error, markdown="Sample", tex_packages=choices)
        await fail(client, "save_section", "only on creation", draft_id=custom["draft_id"],
                   expected_revision=1, section=1, markdown=CUSTOM_SOURCE, tex_packages=[])
        await fail(client, "replace_section_text", "read_section(view=source)", draft_id=custom["draft_id"],
                   expected_revision=1, section=1, old_text="Original paragraph", new_text="Revised paragraph")
        assert counts(home) == before
        reports.update(
            default_prepared=default_text, disabled_prepared=empty_text, custom_prepared=custom_text,
            default_png_sha256=hashlib.sha256(default_png).hexdigest(),
            custom_png_sha256=hashlib.sha256(custom_png).hexdigest(),
            default_snapshot_bytes=snapshot_bytes(home, default),
            custom_snapshot_bytes=snapshot_bytes(home, custom),
        )

    for drawing in control["drawings"]:
        if drawing["command"] == r"\sigarrow":
            drawing["arrowKind"] = "<-"
    catalog.write_text(json.dumps(control))
    async with session(args, home, catalog=catalog) as (client, _):
        updated_catalog = revision((await save(client, CUSTOM_SOURCE, tex_packages=[{"custom": CUSTOM}])).structuredContent)
        assert "⟦ arrow: <- ; above=G ⟧" in prepared(home, updated_catalog)
        update = (await call(client, "save_section", draft_id=custom["draft_id"], expected_revision=1,
                             section=1, markdown=CUSTOM_SOURCE + "\n\nSecond version")).structuredContent
        assert update["tex_package_ids"] == [BUILTIN, CUSTOM]
        assert prepared(home, revision(update)).startswith(custom_text + "\n")
        await fail(client, "save_section", "Draft is at revision 2", draft_id=custom["draft_id"],
                   expected_revision=1, section=1, markdown=CUSTOM_SOURCE)

    catalog.unlink()
    async with session(args, home, catalog=catalog) as (client, _):
        summary = (await call(client, "read_section", **custom, view="summary")).structuredContent
        assert summary["tex_package_ids"] == [BUILTIN, CUSTOM]
        await source_is(client, custom, CUSTOM_SOURCE)
        historical = await export(client, custom, "custom-history-v1", root, args.out)
        assert historical == custom_png
        await call(client, "save_section", draft_id=custom["draft_id"], expected_revision=2,
                   section=2, markdown="Plain paragraph")
        replaced = (await call(client, "replace_section_text", draft_id=custom["draft_id"], expected_revision=3,
                               section=2, old_text="Plain paragraph", new_text="Revised paragraph")).structuredContent
        await source_is(client, revision(replaced), "Revised paragraph", section=2)
        assert prepared(home, revision(replaced), section=2) == "Revised paragraph"
        continued = (await call(client, "save_section", draft_id=custom["draft_id"], expected_revision=4,
                                section=3, markdown=CUSTOM_SOURCE)).structuredContent
        assert prepared(home, revision(continued), section=3) == custom_text
        await fail(client, "list_tex_packages", "regular JSON file", include_custom=True)
        assert (await call(client, "list_tex_packages")).structuredContent["custom_ids"] == []
        await save(client, DEFAULT_SOURCE, tex_packages=[BUILTIN])
        if args.baseline:
            legacy_update = (await call(client, "save_section", draft_id=legacy["draft_id"],
                                        expected_revision=1, section=1, markdown=DEFAULT_SOURCE)).structuredContent
            assert legacy_update["tex_package_ids"] == []
            assert prepared(home, revision(legacy_update)) == legacy_text.replace(
                f"Literal {CHEMISTRY}", f"Literal {literal(CHEMISTRY)}"
            )
            assert legacy_png == await export(client, legacy, "legacy-after-upgrade", root, args.out)
            assert legacy_png == await preview(client, revision(legacy_update))

    async with session(args, home, catalog=catalog) as (client, _):
        before = counts(home)
        too_many_rules = macro_package(CUSTOM, "rule", "x")
        too_many_rules["macros"] *= 513
        for invalid, error in [
            ("{", "invalid_json"),
            (json.dumps([control, control]), "Duplicate custom TeX package ID"),
            (json.dumps({**control, "id": BUILTIN}), "Built-in TeX package ID is reserved"),
            (json.dumps(macro_package(CUSTOM, "bad", "#1")), "invalid_placeholder"),
            (json.dumps([{"id": f"test.p{i}", "name": str(i)} for i in range(33)]), "catalog_limit"),
            (json.dumps(too_many_rules), "catalog_limit"),
            (" " * (256 * 1024 + 1), "exceeds 256 KiB"),
        ]:
            catalog.write_text(invalid)
            await fail(client, "save_section", error, markdown="Sample", tex_packages=[{"custom": CUSTOM}])
        catalog.write_text(json.dumps([
            macro_package("course.a", "first", r"\second"),
            macro_package("course.b", "second", r"\first"),
        ]))
        await fail(client, "save_section", "macro_cycle", markdown="Sample",
                   tex_packages=[{"custom": "course.a"}, {"custom": "course.b"}])
        assert counts(home) == before

    if args.baseline_worker:
        async with session(args, home, worker=args.baseline_worker) as (client, _):
            before = counts(home)
            await fail(client, "save_section", "matching Markdown worker", markdown="Sample")
            await fail(client, "save_section", "matching Markdown worker", draft_id=custom["draft_id"],
                       expected_revision=5, section=1, markdown=CUSTOM_SOURCE)
            assert counts(home) == before

    reports["checks"] = [
        "real initialize and tools/list; explicit custom discovery",
        "exact source; plain Markdown and fraction controls; literal TeX",
        "ordered conflicts; invalid selections and catalogs leave counts unchanged",
        "reload modified or removed catalog; same draft continues pinned",
        "plain replacement preserves draft settings; mixed source shortcut refuses",
        "preview equals ZIP and PDF page pixels; fixed custom revision matches after reconnect",
    ]
    if args.baseline:
        reports["checks"].extend([
            "real baseline database upgrades; legacy save and fixed export are unchanged",
            "mismatched legacy Worker refuses a new default draft or a pinned edit without writing",
        ])
    print(json.dumps(reports, ensure_ascii=False, indent=2))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--worker", type=Path, default=ROOT / "app/web/prepare-text-worker.js")
    parser.add_argument("--fonts", type=Path, default=ROOT / "assets/font_assets")
    parser.add_argument("--baseline", type=Path)
    parser.add_argument("--baseline-worker", type=Path)
    parser.add_argument("--out", type=Path, help="keep verified PNG and PDF samples")
    args = parser.parse_args()
    if bool(args.baseline) != bool(args.baseline_worker):
        parser.error("--baseline and --baseline-worker must be passed together")
    for field in ("binary", "worker", "fonts", "baseline", "baseline_worker"):
        if path := getattr(args, field):
            setattr(args, field, path.resolve(strict=True))
    if args.out:
        args.out.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(prefix="panache-tex-stdio-") as temp:
        asyncio.run(verify(args, Path(temp)))


if __name__ == "__main__":
    main()
