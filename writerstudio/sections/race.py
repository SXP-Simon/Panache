import sys,asyncio,json,os,tempfile,time
from pathlib import Path
from mcp_client import isolated_session,call,open_db
CHANGES={"width":286,"height":100,"left_margin":10,"right_margin":10,"top_margin":10,"bottom_margin":10,"line_spacing":58,"strikethrough_probability":0,"line_spacing_sigma":0}
STYLE={"font":"李国夫手写体.ttf","font_size":36,"seed":23}
async def run():
    os.environ["PANACHE_FONT_DIR"]=str(Path("assets/font_assets").resolve())
    os.environ["PANACHE_MARKDOWN_WORKER"]=str(Path("app/web/prepare-text-worker.js").resolve())
    with tempfile.TemporaryDirectory() as root:
        async with isolated_session(sys.argv[1], Path(root)) as (client,_):
            async def t(name,**kw):
                return (await call(client,name,**kw)).structuredContent
            saved=await t("save_section",markdown="\n".join(["实验记录"]*50),style=STYLE)
            key=dict(draft_id=saved["draft_id"])
            await t("tune_handwriting",**key,expected_revision=1,changes=CHANGES)
            await t("save_section",**key,expected_revision=2,markdown="乙")
            started=asyncio.Event()
            progress=[]
            async def report(p,total,message=None):
                progress.append(p)
                started.set()
            args=dict(**key,width_mm=148,all_pages=True,compensation="full")
            future=asyncio.create_task(client.call_tool("export_writerstudio",args,progress_callback=report))
            await asyncio.wait_for(started.wait(),timeout=45)
            changed=await t("save_section",**key,section=2,expected_revision=3,markdown="丙")
            print("concurrent edit revision",changed["revision"],"progress at commit",progress[-1],"still exporting",not future.done(),flush=True)
            assert not future.done()
            result=(await future).structuredContent
            reference=await t("export_writerstudio",**args,revision=3)
            current=await t("export_writerstudio",**key,section=2,width_mm=148,compensation="full")
            previous=Path(result["path"]).read_bytes()
            assert result["revision"]==3 and previous==Path(reference["path"]).read_bytes()
            assert current["revision"]==4
            assert json.loads(previous)["doc"]["pages"][-1]["objects"]!=json.loads(Path(current["path"]).read_bytes())["doc"]["objects"]
            print("snapshot replay matched",result["pages"],"pages, section 2 revision 4 differs",flush=True)
            text="\n".join(["电压表与电流表测量电路中的电阻值"]*100)
            saved=await t("save_section",markdown=text,style=STYLE)
            key=dict(draft_id=saved["draft_id"])
            await t("tune_handwriting",**key,expected_revision=1,changes=CHANGES | dict(width=740))
            await t("save_section",**key,expected_revision=2,markdown=text)
            for selection in [dict(section=1),dict(section=2),{}]:
                progress=[]
                result=await client.call_tool("export_writerstudio",dict(**key,width_mm=148,all_pages=True,pen_mm=0.17,compensation="full",**selection),progress_callback=report)
                print("limit",selection,"progress",len(progress),result.content[0].text if result.isError else (result.structuredContent["strokes"],Path(result.structuredContent["path"]).stat().st_size),flush=True)
                if selection:
                    assert not result.isError and result.structuredContent["pages"]==100
                else:
                    assert result.isError and "writerstudio_limit" in result.content[0].text
            plan=await t("plan_cleanup",**key)
            assert len(plan["entries"])==2 and plan["eligible_temp_bytes"]==0
            print("two valid sections, only separately requested files on disk",flush=True)
asyncio.run(run())
