"""Exercise private pack import, draft snapshots and reset via stdio."""

import asyncio
import json
import sys
from pathlib import Path
from tempfile import TemporaryDirectory
from zipfile import ZipFile

from mcp_client import call, isolated_session


async def run(binary, home):
    example = Path(__file__).resolve().parents[3] / "examples/handwriting/demo.panache-hand.json"
    path = home / example.name
    path.write_bytes(example.read_bytes())
    async with isolated_session(binary, home) as (client, _):
        result = await call(client, "save_section", markdown="田田明明，人人写的字。",
                            style={"seed": 23, "font": "李国夫手写体.ttf"})
        draft = dict(draft_id=result.structuredContent["draft_id"])

        async def page(revision):
            export = await call(client, "export_handwriting", **draft, revision=revision, format="zip")
            with ZipFile(export.structuredContent["path"]) as pages:
                return pages.read("0.png")

        before = await page(1)
        bad = json.loads(path.read_bytes())
        bad["glyphs"]["的"][0][0][0][0] = 1001
        rejected = await client.call_tool("tune_handwriting", dict(
            **draft, expected_revision=1, changes={"hand_samples": bad}))
        assert rejected.isError
        result = await call(client, "tune_handwriting", **draft, expected_revision=1,
                            hand_samples_path=str(path))
        counts = {"characters": 4, "forms": 14}
        assert result.structuredContent["controls"]["hand_samples"] == counts
        assert "glyphs" not in str(result)
        path.unlink()
        after = await page(2)
        assert before != after
    async with isolated_session(binary, home) as (client, _):
        result = await call(client, "describe_controls", **draft, group="typography")
        assert result.structuredContent["values"]["hand_samples"] == counts
        assert "glyphs" not in str(result.structuredContent["values"])
        assert after == await page(2)
        await call(client, "tune_handwriting", **draft, expected_revision=2,
                   changes={"hand_samples": None})
        assert before == await page(3)


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        asyncio.run(run(Path(sys.argv[1]).resolve(), Path(tmp)))
    print("Hand samples passed")
