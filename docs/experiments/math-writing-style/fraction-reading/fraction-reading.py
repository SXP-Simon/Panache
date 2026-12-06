"""Render real ZIP ink. Arguments: repo, old MCP, old worker, new MCP, new worker, output."""
import asyncio
import os
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

from PIL import Image, ImageDraw, ImageFont

repo, old, old_worker, new, new_worker, out = [Path(a).resolve() for a in sys.argv[1:]]
sys.path.insert(0, str(repo / "crates/panache-mcp/tests"))
from math_writing_samples import render
from mcp_client import isolated_session

cases = [
    ("普通分数", r"$\frac{1}{2}$"),
    ("分母是一整个分数", r"$a/\frac{b}{c}$"),
    ("分子是一整个分数", r"$\frac{a}{b}/c$"),
    ("相邻的乘数", r"$a/b\frac{c}{d}$"),
    ("分母里有根式和分数", r"$\frac{dx}{\sqrt{1-\frac{1}{2}\sin^2{x}}}$"),
    ("明确写出的行内除号", "x / y"),
    ("连续书写与上下标", r"$\theta_0+\theta_1=2\pi+\pi$"),
]

async def collect(binary, worker, size, face, mode):
    os.environ["PANACHE_MARKDOWN_WORKER"] = str(worker)
    with TemporaryDirectory() as tmp:
        async with isolated_session(binary, Path(tmp)) as (client, _):
            result = []
            for _, source in cases:
                image = await render(client, source, face, size, mode)
                mask = image.getchannel("A")
                result.append(mask.crop(mask.getbbox()))
            return result

def sheet(before, after, size, face, blind, focus=False):
    textfont = str(repo / "assets/font_assets/霞鹜文楷.ttf")
    font = lambda size: ImageFont.truetype(textfont, size)
    col = max(315, max(m.width for m in before + after) + 65)
    order = [3, 6, 2, 4, 5, 0, 1] if blind else range(len(cases))
    if focus:
        order = [1, 2]
    heights = [max(a.height, b.height) + 49 for a,b in zip(before, after)]
    sheet = Image.new("RGB", (col if blind else col*2, 89+sum(heights[i] for i in order)), "white")
    draw = ImageDraw.Draw(sheet)
    draw.text((15, 6), "公式抄读" if blind else ("谁除以谁？" if focus else "上下分式与行内除号"), fill="#15343d", font=font(26))
    draw.text((16, 45), "按序抄下整式，标出每一层的分子与分母。" if blind else
              f"{Path(face).stem} · {size} px · 左为上版，右为本版。", fill="#425c62", font=font(16))
    y=83
    for n,i in enumerate(order,1):
        draw.line((12,y,sheet.width-12,y), fill="#b9cbce")
        for j,mask in enumerate([after[i]] if blind else [before[i],after[i]]):
            x=j*col+16
            draw.text((x, y+4), str(n) if blind else ({1:"a ÷ (b/c)", 2:"(a/b) ÷ c"}[i] if focus else cases[i][0]), fill="#425c62", font=font(14))
            sheet.paste("#202020",(x+8,y+30),mask)
        y += heights[i]
    return sheet

async def main():
    out.mkdir(exist_ok=True, parents=True)
    os.environ["PANACHE_FONT_DIR"] = str(repo / "assets/font_assets")
    for size,face in [(44,"李国夫手写体.ttf"),(22,"青叶手写体.ttf")]:
        previous = await collect(old,old_worker,size,face,"loose")
        current = await collect(new,new_worker,size,face,"loose")
        for blind in [False,True]:
            sheet(previous,current,size,face,blind).save(out / f"fractions-{size}-{'read' if blind else 'compare'}.png")
        sheet(previous,current,size,face,False,focus=True).save(out / f"hierarchy-{size}.png")
        # The deliberately spaced slash in ordinary text must survive byte-for-byte.
        assert previous[5].size == current[5].size and previous[5].tobytes() == current[5].tobytes()
        # Render a second mode to check that source grouping is shared with neat.
        neat_old = await collect(old,old_worker,size,face,"neat")
        neat_new = await collect(new,new_worker,size,face,"neat")
        changed = [a.size != b.size or a.tobytes() != b.tobytes() for a,b in zip(neat_old,neat_new)]
        assert changed == [False, True, True, True, False, False, False], (size, changed)
        print(size,"neat changed only for the three malformed source groupings; literal loose slash identical",flush=True)
asyncio.run(main())
