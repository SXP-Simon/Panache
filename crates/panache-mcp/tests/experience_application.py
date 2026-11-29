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
from zipfile import ZipFile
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
        reports = {export: (draft, revision, published, [], ignored)
                   for export, draft, revision, published, ignored in db.execute(
                       "SELECT export_id,draft,revision,published,ignored_count "
                       "FROM experience_application_reports JOIN export_files ON export_id=id")}
        for export, rule in db.execute(
            "SELECT export_id,rule_id FROM experience_applications ORDER BY seq"
        ):
            reports[export][3].append(rule)
        return reports


async def audit(client, rule_id, **cursor):
    return await result(client, "read_homework_experience", rule_id=rule_id, **cursor)


async def verify_legacy_migration(binary, previous, home):
    home.mkdir()
    async with isolated_session(previous, home) as (client, _):
        active, _, _, _ = await seed(client)
        draft = await result(client, "save_section", markdown="迁移前创建的稿件。")
        key = {"draft_id": draft["draft_id"], "revision": draft["revision"]}
        empty = await result(client, "export_handwriting", **key, applied_experience_ids=[])
        first = await result(client, "export_handwriting", **key,
                             applied_experience_ids=[active, active, UNKNOWN])
        latest = await result(client, "export_handwriting", **key, applied_experience_ids=[active])
        assert "applications" not in await audit(client, active)
    for _ in range(2):
        async with isolated_session(binary, home) as (client, _):
            apps = (await audit(client, active))["applications"]
            assert apps["reported_exports"] == 2
            assert [r["export_id"] for r in apps["items"]] == [latest["export_id"], first["export_id"]]
            assert report_rows(home) == {
                empty["export_id"]: (*key.values(), 1, [], 0),
                first["export_id"]: (*key.values(), 1, [active], 2),
                latest["export_id"]: (*key.values(), 1, [active], 0),
            }
    return len(report_rows(home))


async def run(binary, root, baseline=None, previous=None):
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
        def pages(path):
            with ZipFile(path) as z:
                return [z.read(n) for n in z.namelist() if n.endswith(".png")]
        assert pages(zipped["path"]) == pages(zipped_report["path"])
        assert len(pages(zipped["path"])) == 1
    async with isolated_session(binary, home) as (client, _):
        listings = (await client.list_tools()).tools
        assert {x.name for x in listings} >= {
            "read_homework_experience", "search_homework_experience", "export_handwriting",
        }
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
        assert "applications" not in lookup["rules"][0]
        first_read = await audit(client, active)
        apps = first_read["applications"]
        assert apps["basis"] == "host_report" and apps["reported_exports"] == 3
        assert apps["next_after"] is None
        press_order = [filtered, old_revision, zipped_report]
        assert [item["export_id"] for item in apps["items"]] == [
            receipt["export_id"] for receipt in reversed(press_order)
        ]
        assert all((r["draft_id"], r["revision"]) == tuple(key.values()) for r in apps["items"])
        for rule_id in (retired, pending, rejected):
            assert (await audit(client, rule_id))["applications"] == {
                "basis": "host_report", "reported_exports": 0, "items": [], "next_after": None,
            }

        for _ in range(20):
            press_order.append(await result(client, "export_handwriting", **key,
                                           applied_experience_ids=[active, active]))
        first_page = (await audit(client, active))["applications"]
        assert first_page["reported_exports"] == 23 and len(first_page["items"]) == 20
        assert first_page["next_after"] == first_page["items"][-1]["seq"]

        # A new export before requesting page 2 must not shift the older page.
        new = await result(client, "export_handwriting", **key, applied_experience_ids=[active])
        second = await audit(client, active, applications_after=first_page["next_after"])
        second_page = second["applications"]
        assert second["cases"] == first_read["cases"]
        assert second_page["reported_exports"] == 24 and second_page["next_after"] is None
        assert [item["export_id"] for page in (first_page, second_page) for item in page["items"]] == [
            receipt["export_id"] for receipt in reversed(press_order)
        ]
        assert (await audit(client, active))["applications"]["items"][0]["export_id"] == new["export_id"]
        cases_only = await audit(client, active, after=first_read["cases"][-1]["seq"])
        assert cases_only["cases"] == [] and cases_only["applications"]["reported_exports"] == 24
        await result(client, "retire_homework_experience", rule_id=active, reason="历史声明仍可查。")
        assert (await audit(client, active))["applications"]["reported_exports"] == 24
        assert (await result(client, "search_homework_experience", tags=["homework"]))["rules"] == []
    if baseline is not None:
        legacy = clone_home(home, "baseline")
        async with isolated_session(baseline, legacy) as (client, _):
            old = await result(client, "export_handwriting", **key)
            assert Path(old["path"]).read_bytes() == pdf and "experience_application" not in old
            response = await client.call_tool("export_handwriting", {**key, "applied_experience_ids": [active]})
            assert response.isError
    migrated = 0 if previous is None else await verify_legacy_migration(binary, previous, root / "previous")
    print(json.dumps({"confirmed_reports": len(rows), "paged_adoptions": 23, "after_new_export": 24,
                      "migrated_reports": migrated, "pdf_sha256": hashlib.sha256(pdf).hexdigest(),
                      "png_sha256": hashlib.sha256(pages(zipped["path"])[0]).hexdigest(),
                      "legacy_comparison": baseline is not None}))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--baseline", type=Path)
    parser.add_argument("--previous", type=Path, help="Previous draft build with JSON report storage")
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        asyncio.run(run(args.binary.resolve(), Path(tmp), args.baseline and args.baseline.resolve(),
                        args.previous and args.previous.resolve()))
