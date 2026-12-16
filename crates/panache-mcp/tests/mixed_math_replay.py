# /// script
# requires-python = ">=3.11"
# dependencies = ["mcp>=1.12,<2", "pillow"]
# ///
"""Reopen the same edited manuscript from the meter-only and combined engines."""

import argparse
import asyncio
import os
from pathlib import Path
from tempfile import TemporaryDirectory
from zipfile import ZipFile

from mcp_client import call, isolated_session
from smoke import png


NOTES = r"""理科笔记

化学平衡　$A \rightleftharpoons B \leftrightharpoons C$

数学符号　$\kappa \quad \varkappa \quad \nabla \quad \partial \quad \hbar$

\begin{circuitikz}
\draw (0,0) to[ammeter] (3,0) to[R,l=$R$] (6,0);
\draw (3,0) -- (3,-2) to[voltmeter] (6,-2) -- (6,0);
\end{circuitikz}

\begin{circuitikz}[flowchart]
\draw (0,0) node[ellipse]{开始};
\draw (4,0) node[rectangle]{计算};
\draw (8,0) node[ellipse]{结束};
\draw[->] (0,0) -- (4,0);
\draw[->] (4,0) -- (8,0);
\end{circuitikz}

\begin{circuitikz}
\draw[->] (-3,0) -- (3,0) node[right]{x};
\draw[->] (0,-2) -- (0,4) node[above]{y};
\draw[domain=-2:2] plot (\x,{\x^2-1});
\draw (2,3) node[right]{$y=x^2-1$};
\end{circuitikz}

完"""


async def snapshot(client, draft, revision, diagrams):
    key = dict(draft_id=draft, revision=revision)
    layout = (await call(client, "preview_handwriting", **key, view="layout",
                         drawings_only=True)).structuredContent
    assert layout["total"] == diagrams, layout
    assert all(item["kind"] == "native_diagram" for item in layout["glyphs"])
    preview = png(await call(client, "preview_handwriting", **key))
    export = await call(client, "export_handwriting", **key, format="zip")
    with ZipFile(export.structuredContent["path"]) as archive:
        assert archive.namelist() == ["0.png"]
        assert archive.read("0.png") == preview
    return preview, [g["id"] for g in layout["glyphs"]]


async def verify(binary, candidate, diagrams, mode, home, output):
    async with isolated_session(binary, home) as (client, _):
        saved = await call(client, "save_section", markdown=NOTES, style={
            "font": "李国夫手写体.ttf", "font_size": 32, "seed": 23,
            "math_writing_style": mode, "ink": "#18385c",
        })
        draft = saved.structuredContent["draft_id"]
        await call(client, "tune_handwriting", draft_id=draft, expected_revision=1,
                   changes={"width": 1100, "height": 1700, "line_spacing": 60,
                            "paper": "plain", "strikethrough_probability": 0})
        original, ids = await snapshot(client, draft, 2, diagrams)
        await call(client, "adjust_glyphs", draft_id=draft, page=1, section=1,
                   expected_revision=2, ids=[ids[-1]], dx=6)
        edited, moved_ids = await snapshot(client, draft, 3, diagrams)
        assert ids == moved_ids
        assert edited != original
    async with isolated_session(candidate, home) as (client, _):
        assert await snapshot(client, draft, 3, diagrams) == (edited, ids)
    if output:
        (output / f"mixed-{mode}-{diagrams}.png").write_bytes(edited)
    print(mode, diagrams, "diagrams, edited preview and ZIP unchanged on reopen", flush=True)


async def main(args):
    root = Path(__file__).resolve().parents[3]
    os.environ["PANACHE_FONT_DIR"] = str(root / "assets/font_assets")
    os.environ["PANACHE_MARKDOWN_WORKER"] = str(root / "app/web/prepare-text-worker.js")
    if args.output:
        args.output.mkdir(parents=True, exist_ok=True)
    for binary, count in [(args.baseline, 1), (args.candidate, 3)]:
        for mode in ("neat", "loose"):
            with TemporaryDirectory() as home:
                await verify(binary, args.candidate, count, mode, Path(home), args.output)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("baseline", "candidate"):
        parser.add_argument(name, type=lambda p: Path(p).resolve(strict=True))
    parser.add_argument("--output", type=Path)
    asyncio.run(main(parser.parse_args()))
