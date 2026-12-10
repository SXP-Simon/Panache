# /// script
# requires-python = ">=3.11"
# dependencies = ["mcp>=1.12,<2"]
# ///
"""Check the RSI opt-in with native stdio, including request rejection before writes."""

import argparse
import asyncio
import json
import os
from contextlib import asynccontextmanager
from pathlib import Path
from tempfile import TemporaryDirectory

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client

from mcp_client import call, open_db

NAMES = {
    "start_rsi_task", "read_rsi_task", "advance_rsi_task",
    "read_rsi_policy", "publish_rsi_policy", "validate_rsi_policy",
}
ARGS = {"rsi_task_id", "rsi_decision_id"}
DEFAULT_TOOLS = 21
STYLE = {"seed": 42}


@asynccontextmanager
async def session(binary, home, value=None, *, preserve=False):
    env = {**os.environ, "PANACHE_MCP_HOME": str(home)}
    env.pop("PANACHE_MCP_RSI", None)
    if value is not None:
        env["PANACHE_MCP_RSI"] = value
    env["PANACHE_MCP_PRESERVE_REVIEWS"] = "1" if preserve else "0"
    async with (
        stdio_client(StdioServerParameters(command=str(binary), env=env)) as streams,
        ClientSession(*streams) as client,
    ):
        info = await client.initialize()
        yield client, info


def snapshot(home):
    with open_db(home) as db:
        return [list(db.execute(f"SELECT * FROM {table} ORDER BY rowid"))
                for table in ("drafts", "review_observations", "rsi_tasks", "rsi_previews", "export_files", "rsi_exports")]


async def catalog(client, info, *, enabled):
    tools = (await client.list_tools()).tools
    assert len(tools) == DEFAULT_TOOLS + (len(NAMES) if enabled else 0)
    assert {t.name for t in tools} & NAMES == (NAMES if enabled else set())
    assert ("start_rsi_task" in info.instructions) == enabled
    assert any(ARGS & t.inputSchema.get("properties", {}).keys() for t in tools) == enabled
    export = next(t for t in tools if t.name == "export_handwriting")
    assert ("rsi_task_id" in export.inputSchema["properties"]) == enabled
    size = len(json.dumps([t.model_dump(by_alias=True, exclude_none=True) for t in tools],
                          separators=(",", ":"), ensure_ascii=False).encode())
    return size


async def selection_delivery(binary, home, key, tid, review):
    def pdf_bytes(receipt):
        return Path(receipt.structuredContent["path"]).read_bytes()

    async with session(binary, home, "1") as (client, _):
        original = pdf_bytes(await call(client, "export_handwriting", **key))
        decision = (await call(client, "advance_rsi_task", **tid, expected_step=0, revision=1,
                               action="revise", tool="save_section", reason="Try a new line.",
                               instruction="Change the heading.", review_ids=[review])).structuredContent
        await call(client, "save_section", draft_id=key["draft_id"], section=1, expected_revision=1,
                   markdown="这是第二个版本。", rsi_decision_id=decision["decisions"][-1]["decision_id"])
        selected = (await call(client, "advance_rsi_task", **tid, expected_step=1, revision=1,
                               action="select", reason="Keep the reviewed heading.", review_ids=[review])).structuredContent
        export_args = {**key, "rsi_task_id": tid["task_id"]}
        assert selected["export_arguments"] == export_args

    async with session(binary, home, "1", preserve=True) as (client, _):
        reopened = (await call(client, "read_rsi_task", **tid)).structuredContent
        assert reopened["selected_revision"] == 1 and reopened["export_arguments"] == export_args
        assert reopened["deliveries"] == []
        other = (await call(client, "save_section", markdown="另一份稿件。")).structuredContent["draft_id"]
        tasks = []
        for label in ("active", "stopped"):
            task = (await call(client, "start_rsi_task", **key, objective=label,
                               policy_id="pilot-v1", decision_provider="native fixture")).structuredContent
            tasks.append(task["task_id"])
        await call(client, "advance_rsi_task", task_id=tasks[-1], expected_step=0, revision=1,
                   action="stop", reason="No selection.")
        before = snapshot(home)
        files = sorted((home / "exports").iterdir())
        rejected = [
            ({"revision": 2}, "selected revision 1"),
            ({"draft_id": other}, "different draft"),
            ({"rsi_task_id": "unknown"}, "Unknown RSI task"),
            *[({"rsi_task_id": task_id}, "no selected revision") for task_id in tasks],
        ]
        for changes, expected in rejected:
            result = await client.call_tool("export_handwriting", export_args | changes)
            assert result.isError and expected in result.content[0].text, result.content
        assert snapshot(home) == before and sorted((home / "exports").iterdir()) == files

        selected_id = tid["task_id"]
        deliveries = []
        for args in (export_args, {"draft_id": key["draft_id"], "rsi_task_id": selected_id}):
            result = await call(client, "export_handwriting", **args)
            assert result.structuredContent["revision"] == 1
            assert result.structuredContent["rsi_task_id"] == selected_id and selected_id in result.content[0].text
            assert pdf_bytes(result) == original
            deliveries.append({"export_id": result.structuredContent["export_id"], "revision": 1,
                               "format": "pdf", "pixel_matched": True})
        ordinary = await call(client, "export_handwriting", **(key | {"revision": 2}))
        assert ordinary.structuredContent["revision"] == 2 and "rsi_task_id" not in ordinary.structuredContent
        assert pdf_bytes(ordinary) != original
        assert (await call(client, "read_rsi_task", **tid)).structuredContent["deliveries"] == deliveries

    async with session(binary, home, "1") as (client, _):
        assert (await call(client, "read_rsi_task", **tid)).structuredContent["deliveries"] == deliveries
        # A task-bound layout receipt permits selection, but is not a full-page pixel check.
        await call(client, "save_section", draft_id=other, section=1, expected_revision=1,
                   markdown="用于训练的第二版。")
        second = {"draft_id": other, "revision": 2}
        task = (await call(client, "start_rsi_task", **second, objective="Check layout only",
                           policy_id="pilot-v1", decision_provider="native fixture")).structuredContent
        task_id = task["task_id"]
        layout = (await call(client, "preview_handwriting", **second, view="layout",
                             rsi_task_id=task_id)).structuredContent
        await call(client, "advance_rsi_task", task_id=task_id, expected_step=0, revision=2,
                   action="select", reason="Keep this layout.", review_ids=[layout["evidence_id"]])
        zipped = (await call(client, "export_handwriting", **second, rsi_task_id=task_id,
                             format="zip")).structuredContent
        assert (await call(client, "read_rsi_task", task_id=task_id)).structuredContent["deliveries"] == [
            {"export_id": zipped["export_id"], "revision": 2, "format": "zip", "pixel_matched": False}
        ]
        rules = (await call(client, "read_rsi_policy", policy_id="pilot-v1")).structuredContent["rules"]
        await call(client, "publish_rsi_policy", policy_id="pilot-v2", parent_policy_id="pilot-v1",
                   source_task_ids=[task_id], rules=rules | {"max_steps": 7})
        copy = (await call(client, "save_section", markdown="两列都是时间。", title="Candidate copy",
                           style=STYLE)).structuredContent
        clean = {"draft_id": copy["draft_id"], "revision": 1}
        candidate = (await call(client, "start_rsi_task", **clean, objective="Check a clean copy",
                                policy_id="pilot-v2", decision_provider="native fixture")).structuredContent
        assert clean["draft_id"] != key["draft_id"]
        assert candidate["case_fingerprint"] == reopened["case_fingerprint"] != task["case_fingerprint"]
        evidence = (await call(client, "preview_handwriting", **clean, view="layout",
                               rsi_task_id=candidate["task_id"])).structuredContent
        await call(client, "advance_rsi_task", task_id=candidate["task_id"], revision=1, expected_step=0,
                   action="stop", reason="Layout alone is insufficient.", review_ids=[evidence["evidence_id"]])
        report = (await call(client, "validate_rsi_policy", policy_id="pilot-v2",
                             task_ids=[candidate["task_id"]], baseline_task_ids=[selected_id],
                             conclusion="Candidate did not deliver.")).structuredContent
        pair = report["paired_comparison"]
        assert pair["pairing_key"] == "case_fingerprint" and pair["paired_case_count"] == 1
        assert pair["isolated_draft_pairs"] == 1 and pair["shared_draft_pairs"] == 0
        assert pair["delta"] == {
            "selected": -1, "delivered": -1, "pixel_matched_deliveries": -1,
            "first_pixel_matched_deliveries": -1, "published_exports": -2,
            "tasks_with_multiple_published_exports": -1,
            "mean_steps": -1, "non_monotonic_selections": -1,
        }
        policies = (await call(client, "read_rsi_policy")).structuredContent["policy_summaries"]
        assert policies[0]["latest_summary"] == {
            "tasks": 1, "delivered": 0, "pixel_matched_deliveries": 0,
            "mean_steps": 1, "has_paired_comparison": True,
        }
        assert "latest_observed" not in policies[0] and policies[1]["latest_summary"] is None
    return len(rejected), pair["isolated_draft_pairs"], candidate["case_fingerprint"]


async def run(binary, home):
    async with session(binary, home, "1") as (client, info):
        on = await catalog(client, info, enabled=True)
        draft = (await call(client, "save_section", markdown="两列都是时间。", style=STYLE)).structuredContent
        key = {"draft_id": draft["draft_id"], "revision": 1}
        task = (await call(client, "start_rsi_task", **key, objective="Check a saved page",
                           policy_id="pilot-v1", decision_provider="native fixture")).structuredContent
        tid = {"task_id": task["task_id"]}
    before = snapshot(home)
    rejected = 0
    for value in (None, "0", "true"):
        async with session(binary, home, value) as (client, info):
            off = await catalog(client, info, enabled=False)
            for name in sorted(NAMES):
                error = await client.call_tool(name, {})
                assert error.isError and "PANACHE_MCP_RSI=1" in error.content[0].text
                rejected += 1
            for name in ("save_section", "adjust_glyphs", "tune_handwriting", "replace_section_text",
                         "preview_handwriting", "export_handwriting"):
                arg = "rsi_task_id" if name in ("preview_handwriting", "export_handwriting") else "rsi_decision_id"
                for bad in ("explicit-id", None):
                    error = await client.call_tool(name, {**key, arg: bad})
                    assert error.isError and "PANACHE_MCP_RSI=1" in error.content[0].text
                    rejected += 1
        assert snapshot(home) == before
    async with session(binary, home) as (client, _):
        review = (await call(client, "preview_handwriting", **key, view="review")).structuredContent
        assert review["revision"] == 1 and review["review_id"]
        await call(client, "search_homework_experience", query="两列都是时间")
    async with session(binary, home, "1", preserve=True) as (client, _):
        unchanged = (await call(client, "read_rsi_task", **tid)).structuredContent
        assert unchanged["task_id"] == task["task_id"] and unchanged["case_fingerprint"] == task["case_fingerprint"]
        response = await client.call_tool("preview_handwriting", {
            **key, "view": "image", "rsi_task_id": task["task_id"],
        })
        assert response.isError and "保留原有检查记录" in response.content[0].text
    rejected_deliveries, isolated_pairs, fingerprint = await selection_delivery(binary, home, key, tid, review["review_id"])
    print(json.dumps({"default_tools": DEFAULT_TOOLS, "enabled_tools": DEFAULT_TOOLS + len(NAMES),
                      "catalog_utf8": [off, on],
                      "raw_requests_rejected": rejected, "reopened_task": True,
                      "invalid_deliveries_rejected": rejected_deliveries, "bound_pdfs_equal": 2,
                      "isolated_draft_pairs": isolated_pairs, "case_fingerprint": fingerprint}))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory() as home:
        asyncio.run(run(args.binary.resolve(), Path(home)))
