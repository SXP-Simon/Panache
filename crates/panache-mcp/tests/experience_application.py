# /// script
# requires-python = ">=3.11"
# dependencies = ["mcp>=1.12,<2"]
# ///
"""Exercise optional experience declarations through actual MCP file delivery."""

import argparse
import asyncio
import hashlib
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from experience_visibility import delivered, result
from mcp_client import clone_home, isolated_session, open_db

UNKNOWN = "00000000-0000-4000-8000-000000000000"


async def seed(client):
    source, _, _ = await delivered(client, "来源", "三组共 12 颗种子，每组 12 / 3 = 4。")
    common = {
        "tags": ["homework"],
        "scope": "求每组平均数，核对除数和单位。",
        "reason": "只看答案不能知道用了哪个除数。",
        "reviews": source["reviews"],
    }
    ids = (await result(
        client, "record_homework_experience", **{k: v for k, v in source.items() if k != "reviews"},
        rules=[{**common, "action": action} for action in (
            "读回分式里的除数。", "读回分式里的单位。", "检查表格题的单位。", "检查流程图节点。",
        )],
    ))["rules"]
    active, withdrawn, pending, rejected = (r["rule_id"] for r in ids)
    positive, _, earlier = await delivered(
        client, "正例", "八颗种子分两组，8 / 2 = 4。", before="八颗种子分两组，8 / 4 = 2。",
    )
    boundary, _, _ = await delivered(client, "边界例", "三组共有九颗种子，9 / 3 = 3。")
    for rule in (active, withdrawn):
        await result(client, "validate_homework_experience", rule_id=rule, kind="positive",
                     passed=True, reason="按原题核对修订后的算式。", **{
                         **positive, "reviews": positive["reviews"] + [earlier],
                     })
        await result(client, "validate_homework_experience", rule_id=rule, kind="boundary",
                     passed=True, reason="原来正确的等式不变。", **boundary)
    await result(client, "retire_homework_experience", rule_id=withdrawn, reason="测试退役。")
    await result(client, "validate_homework_experience", rule_id=rejected, kind="boundary",
                 passed=False, reason="仅用于控制组。", **boundary)
    return active, withdrawn, pending, rejected


def report_rows(home):
    with open_db(home) as db:
        return dict((id, (draft, revision, published, json.loads(ids), ignored))
                    for id, draft, revision, published, ids, ignored in db.execute(
                        "SELECT export_id,draft,revision,published,rule_ids,ignored_count "
                        "FROM experience_application_reports JOIN export_files ON export_id=id"))


async def run(binary, root, baseline=None):
    home = root / "main"
    home.mkdir()
    async with isolated_session(binary, home) as (client, _):
        active, retired, pending, rejected = await seed(client)
        draft = await result(client, "save_section", markdown="十二颗种子平均分四组。12 / 4 = 3。",
                             style={"homework": True, "seed": 141})
        key = {"draft_id": draft["draft_id"], "revision": draft["revision"]}
        old = await result(client, "export_handwriting", **key)
        assert "experience_application" not in old and not report_rows(home)
        empty = await result(client, "export_handwriting", **key, applied_experience_ids=[])
        filtered = await result(client, "export_handwriting", **key,
                                applied_experience_ids=[active, active, retired, pending, rejected, UNKNOWN])
        assert empty["experience_application"] == {
            "basis": "host_report", "recorded": True, "applied_experience_ids": [], "ignored_count": 0,
        }
        assert filtered["experience_application"] == {
            "basis": "host_report", "recorded": True, "applied_experience_ids": [active], "ignored_count": 5,
        }
        for args in ([retired, pending, rejected, UNKNOWN], [active] * 17):
            bad = await result(client, "export_handwriting", **key, applied_experience_ids=args)
            assert not bad["experience_application"]["recorded"]
            assert bad["experience_application"]["ignored_count"] == len(args)
        pdf = Path(old["path"]).read_bytes()
        assert all(Path(r["path"]).read_bytes() == pdf for r in (empty, filtered, bad))
        wrong = await client.call_tool("export_handwriting", {**key, "revision": 999,
                                                               "applied_experience_ids": [active]})
        assert wrong.isError
        changed = await result(client, "save_section", draft_id=key["draft_id"], section=1,
                               expected_revision=key["revision"], markdown="十三颗种子。")
        assert changed["revision"] == 2
        old_revision = await result(client, "export_handwriting", **key, applied_experience_ids=[active])
        assert Path(old_revision["path"]).read_bytes() == pdf
        no_report = await result(client, "export_handwriting", draft_id=key["draft_id"], revision=2)
        assert Path(no_report["path"]).read_bytes() != pdf
        zipped = await result(client, "export_handwriting", **key, format="zip")
        zipped_report = await result(client, "export_handwriting", **key, format="zip",
                                     applied_experience_ids=[active])
        from zipfile import ZipFile
        def pages(path):
            with ZipFile(path) as z:
                return [z.read(n) for n in z.namelist() if n.endswith(".png")]
        assert pages(zipped["path"]) == pages(zipped_report["path"])
        assert len(pages(zipped["path"])) == 1
    async with isolated_session(binary, home) as (client, _):
        listings = (await client.list_tools()).tools
        assert {x.name for x in listings} >= {"search_homework_experience", "export_handwriting"}
        assert len(listings) == 19
        new_schema = next(x.inputSchema for x in listings if x.name == "export_handwriting")
        assert "applied_experience_ids" in new_schema["properties"]
        assert "applied_experience_ids" not in new_schema.get("required", [])
        rows = report_rows(home)
        pairs = [(empty, [], 0), (filtered, [active], 5), (old_revision, [active], 0),
                 (zipped_report, [active], 0)]
        assert rows == {receipt["export_id"]: (key["draft_id"], key["revision"], 1, ids, ignored)
                        for receipt, ids, ignored in pairs}
        lookup = await result(client, "search_homework_experience", tags=["homework"])
        assert [r["rule_id"] for r in lookup["rules"]] == [active]
    if baseline is not None:
        legacy = clone_home(home, "baseline")
        async with isolated_session(baseline, legacy) as (client, _):
            old = await result(client, "export_handwriting", **key)
            assert Path(old["path"]).read_bytes() == pdf and "experience_application" not in old
            response = await client.call_tool("export_handwriting", {**key, "applied_experience_ids": [active]})
            assert response.isError
    print(json.dumps({"confirmed_reports": len(rows), "pdf_sha256": hashlib.sha256(pdf).hexdigest(),
                      "png_sha256": hashlib.sha256(pages(zipped["path"])[0]).hexdigest(),
                      "legacy_comparison": baseline is not None}))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--baseline", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        asyncio.run(run(args.binary.resolve(), Path(tmp), args.baseline and args.baseline.resolve()))
