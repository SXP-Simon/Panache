"""Check the local sheet reader against a page with known proportions."""

import asyncio
import sys
from pathlib import Path
from tempfile import TemporaryDirectory
from zipfile import ZipFile

from mcp_client import call, isolated_session


async def run(binary, home):
    async with isolated_session(binary, home) as (client, _):
        font = "李国夫手写体.ttf"
        result = await call(client, "save_section", markdown="\n".join(["明月山河天地"] * 4),
                            style=dict(font=font, font_size=70, seed=47, ink="#283745"))
        draft = dict(draft_id=result.structuredContent["draft_id"])
        await call(client, "tune_handwriting", **draft, expected_revision=1, changes=dict(
            width=600, height=452, top_margin=0, bottom_margin=0, left_margin=15, right_margin=0,
            line_spacing=101, word_spacing=30, word_spacing_sigma=0, font_size_sigma=1,
            line_spacing_sigma=2, perturb_theta_sigma=0.04, perturb_x_sigma=1, perturb_y_sigma=1,
            paper="plain"))
        result = await call(client, "export_handwriting", **draft, revision=2, format="zip")
        path = home / "sheet.png"
        with ZipFile(result.structuredContent["path"]) as archive:
            path.write_bytes(archive.read("0.png"))
        for options in [dict(path="sheet.png"), dict(path=str(path), target_size=0),
                        dict(path=str(path), mode="unknown")]:
            assert (await client.call_tool("measure_handwriting", options)).isError
        result = await call(client, "measure_handwriting", path=str(path), target_size=48)
        profile = result.structuredContent
        assert str(path) not in str(profile)
        assert profile["mode"] == "sheet"
        assert profile["measurements"]["samples"] == 24
        assert len(profile["candidates"]) == 3
        assert profile["candidates"][0]["changes"] == profile["changes"]
        assert profile["changes"]["font"] == font
        assert abs(profile["measurements"]["pitch_y_px"] - 101) < 3
        assert profile["changes"]["word_spacing"] <= 6.8
        for mode in ("guided", "notes"):
            analysis = (await call(client, "measure_handwriting", path=str(path), mode=mode)).structuredContent
            assert analysis["mode"] == mode and analysis["measurements"]["rows"] == 4
            assert str(path) not in str(analysis)
        path.unlink()
        for revision, candidate in enumerate(profile["candidates"], 2):
            assert candidate["changes"]["font"] == candidate["font"]
            updated = await call(client, "tune_handwriting", **draft, expected_revision=revision,
                                 changes=candidate["changes"])
            assert updated.structuredContent["revision"] == revision + 1


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        asyncio.run(run(Path(sys.argv[1]).resolve(), Path(tmp)))
    print("Handwriting profile passed")
