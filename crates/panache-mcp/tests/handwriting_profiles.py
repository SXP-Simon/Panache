"""Exercise named profiles over stdio, including restart and private sample exchange."""
import asyncio
import json
import sys
from pathlib import Path
from tempfile import TemporaryDirectory
from zipfile import ZipFile

from mcp_client import call, isolated_session


async def manage(client, action, **fields):
    result = await call(client, "handwriting_profiles", operation=dict(action=action, **fields))
    assert "glyphs" not in str(result)
    return result.structuredContent


async def reject(client, action, **fields):
    assert (await client.call_tool("handwriting_profiles", {
        "operation": dict(action=action, **fields)
    })).isError


async def page(client, key, revision):
    result = await call(client, "export_handwriting", **key, revision=revision, format="zip")
    with ZipFile(result.structuredContent["path"]) as z:
        assert z.namelist() == ["0.png"]
        return z.read("0.png")


async def run(binary, home, gallery):
    sample = Path(__file__).resolve().parents[3] / "examples/handwriting/demo.panache-hand.json"
    path = home / "日常.panache-profile.json"
    source = dict(markdown="明月照在田野上，路旁的人慢慢走。\n我把夜里的光写进了今天的日记。\n同一页纸上，每个人都有自己的笔迹。",
                  style=dict(font="李国夫手写体.ttf", font_size=42, seed=34))
    paper = dict(width=1030, height=315, line_spacing=88, top_margin=8,
                 bottom_margin=10, left_margin=36, right_margin=32, paper="plain")
    settings = dict(ink="#1b4165", font_size=47, word_spacing=4.2, ink_thickness=0.3,
                    perturb_theta_sigma=0.024, writing_rhythm=54, optical_spacing=48,
                    math_pen_dynamics=True, hand_samples=json.loads(sample.read_bytes()))
    async with isolated_session(binary, home) as (client, _):
        saved = await call(client, "save_section", **source)
        key = dict(draft_id=saved.structuredContent["draft_id"])
        await call(client, "tune_handwriting", **key, expected_revision=1, changes=paper)
        before = await page(client, key, 2)
        for invalid in [{}, {"seed": 9}, {"writing_rhythm": 101}, {"optical_spacing": 2.5},
                        {"math_pen_dynamics": 1}, {"width": 10}, {"ink_thickness": 1.22},
                        {"font": "upload:x"}, {"hand_samples": {"version": 1}}]:
            await reject(client, "create", name="拒绝", changes=invalid)
        item = await manage(client, "create", name="日常", changes=settings)
        ref = item["profile"]
        assert item["changes"]["hand_samples"]["characters"] == 4
        await reject(client, "create", name="日常", changes=settings)
        await reject(client, "export", profile=ref, path="x.panache-profile.json")
        await manage(client, "export", profile=ref, path=str(path))
        await reject(client, "export", profile=ref, path=str(path))
        assert json.loads(path.read_bytes()) == dict(version=1, name="日常", changes=settings)
    async with isolated_session(binary, home) as (client, _):
        listing = await manage(client, "list")
        assert listing["profiles"] == [dict(profile=ref, name="日常")]
        assert item == await manage(client, "get", id=ref["id"])
        edit = await manage(client, "update", profile=ref, name="晚课", changes={"word_spacing": 5})
        current = edit["profile"]
        assert current["revision"] == 2
        await reject(client, "delete", profile=ref)
        await reject(client, "update", profile=ref, name="过期")
        assert (await client.call_tool("tune_handwriting", dict(
            **key, expected_revision=2, profile=ref))).isError
        applied = await call(client, "tune_handwriting", **key, expected_revision=2,
                             profile=current, changes={"word_spacing": 4.2})
        assert "glyphs" not in str(applied)
        assert applied.structuredContent["controls"]["word_spacing"] == 4.2
        for control in ("writing_rhythm", "optical_spacing", "math_pen_dynamics"):
            assert applied.structuredContent["controls"][control] == settings[control]
        after = await page(client, key, 3)
        assert before != after
        await manage(client, "delete", profile=current)
        imported = (await manage(client, "import", path=str(path)))["profile"]
        path.unlink()
        assert imported["id"] != ref["id"]
        result = await call(client, "tune_handwriting", **key, expected_revision=3, profile=imported)
        assert result.structuredContent["changed"] is False
        bare = await manage(client, "update", profile=imported, changes={"hand_samples": None})
        result = await call(client, "tune_handwriting", **key, expected_revision=3,
                            profile=bare["profile"])
        assert "hand_samples" not in result.structuredContent["controls"]
        without = await page(client, key, 4)
        assert without != after and after == await page(client, key, 3)
        if gallery:
            gallery.mkdir(parents=True, exist_ok=True)
            for label, data in (("before", before), ("after", after), ("parameters", without)):
                (gallery / (label + ".png")).write_bytes(data)
            (gallery / "input.json").write_text(json.dumps(dict(
                save_section=source, paper=paper, profile=dict(version=1, name="日常", changes=settings)
            ), ensure_ascii=False, indent=2), encoding="utf8")


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        asyncio.run(run(Path(sys.argv[1]).resolve(), Path(tmp),
                        Path(sys.argv[2]) if len(sys.argv) > 2 else None))
    print("Named handwriting profiles passed")
