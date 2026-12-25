import sys,asyncio,json,os,tempfile
from pathlib import Path
from mcp_client import isolated_session,call,open_db
ROOT=Path(tempfile.mkdtemp(prefix="plotter-sample-"))
print("Outputs", ROOT)
MATH="""伏安法测电阻
电压表并联。
电流表串联。
调节变阻器。
稳定后读数。
记录电压 U，
电流 I。
断开开关。

| U | I |
| --- | --- |
| 2.0 | 0.2 |

R = 10 Ω"""
STYLE={"font":"李国夫手写体.ttf","font_size":64,"seed":23,"hand_drawn_tables":True}
CHANGES={"width":740,"height":1050,"left_margin":90,"top_margin":90,"line_spacing":110,"paper":"ruled","strikethrough_probability":0}
async def run():
    os.environ["PANACHE_FONT_DIR"]=str(Path("assets/font_assets").resolve())
    os.environ["PANACHE_MARKDOWN_WORKER"]=str(Path("app/web/prepare-text-worker.js").resolve())
    with tempfile.TemporaryDirectory() as root:
        async with isolated_session(sys.argv[1], Path(root)) as (client,_):
            async def t(name,**kw):
                return (await call(client,name,**kw)).structuredContent
            saved=await t("save_section",markdown="甲",style=STYLE)
            key=dict(draft_id=saved["draft_id"])
            await t("tune_handwriting",**key,expected_revision=1,changes=CHANGES)
            g=(await t("preview_handwriting",**key,view="layout"))["glyphs"][0]
            await t("adjust_glyphs",**key,ids=[g["id"]],section=1,page=1,expected_revision=2,dx=50,dy=20)
            await t("save_section",**key,expected_revision=3,markdown=MATH)
            with open_db(Path(root)) as db:
                print(db.execute("SELECT number, prepared FROM sections").fetchall())
            for label,args in [("book",{"all_pages":True}),("chapter",{"all_pages":True,"section":2}),("second",{"section":2,"page":2}),("light",{"section":2,"page":2,"pen_mm":0.27,"compensation":"light"}),("full",{"section":2,"page":2,"pen_mm":0.27,"compensation":"full"}),("center",{"section":2,"page":2,"mode":"centerline"}),("full-draft",{"all_pages":True,"pen_mm":0.27,"compensation":"full"})]:
                meta=await t("export_writerstudio",**key,width_mm=148,**args,include_file=True)
                data=Path(meta.pop("path")).read_bytes()
                meta.pop("draft_id");meta.pop("export_id")
                print(label,len(data),meta,json.loads(data)["metadata"],flush=True)
                (ROOT/f"{label}.wsproj").write_bytes(data)
                (ROOT/f"{label}.json").write_text(json.dumps(meta,ensure_ascii=False,indent=2))
            await t("save_section",**key,expected_revision=4,markdown="空")
            g=(await t("preview_handwriting",**key,view="layout",section=3))["glyphs"][0]
            await t("adjust_glyphs",**key,ids=[g["id"]],section=3,page=1,expected_revision=5,opacity=0)
            blank=await client.call_tool("export_writerstudio",dict(**key,width_mm=148,all_pages=True))
            print("BLANK",blank.isError,blank.content[0].text if blank.isError else "not blank")
            for invalid in ({"mode":"fake"},{"pen_mm":0},{"compensation":"fake"},{"rsi_task_id":"fake"},{"all_pages":True,"page":1}):
                b=await client.call_tool("export_writerstudio",dict(**key,width_mm=148,**invalid))
                print("bad",invalid,b.isError,b.content[0].text)
asyncio.run(run())
