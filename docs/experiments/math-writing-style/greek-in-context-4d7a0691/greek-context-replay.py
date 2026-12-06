from contextlib import closing
from io import BytesIO
from pathlib import Path
from tempfile import TemporaryDirectory
from zipfile import ZipFile
import asyncio
import sqlite3
import sys
from PIL import Image
from mcp_client import isolated_session, call

async def raster(client,draft,revision):
    export=(await call(client,"export_handwriting",draft_id=draft,revision=revision,
                       format="zip")).structuredContent
    with ZipFile(export["path"]) as archive:
        return Image.open(BytesIO(archive.read("0.png"))).convert("RGBA").tobytes()

async def check(old,new):
    with TemporaryDirectory() as temp:
        a=Path(temp)/"previous"
        b=Path(temp)/"current"
        a.mkdir()
        b.mkdir()
        async with isolated_session(old,a) as (client,_):
            saved=(await call(client,"save_section",markdown=r"ξ ζ ν，$\frac{1}{\xi}$，$x_\zeta$。",
                              style={"font":"青叶手写体.ttf","font_size":22,"seed":71,
                                     "math_writing_style":"loose"})).structuredContent
            draft=saved["draft_id"]
            page={"draft_id":draft,"page":1,"section":1}
            layout=(await call(client,"preview_handwriting",**page,view="layout")).structuredContent
            glyph=layout["glyphs"][0]
            assert glyph["id"]==0,glyph
            await call(client,"adjust_glyphs",**page,expected_revision=1,ids=[glyph["id"]],dx=4,dy=-1)
            expected=await raster(client,draft,2)
            assert expected!=await raster(client,draft,1)
        with closing(sqlite3.connect(a/"drafts.sqlite3")) as source, closing(sqlite3.connect(b/"drafts.sqlite3")) as dest:
            source.backup(dest)
        async with isolated_session(new,b) as (client,_):
            assert await raster(client,draft,2)==expected
            print("Previous loose Greek fine edit replays pixel-identically.")
asyncio.run(check(*map(Path,sys.argv[1:])))
