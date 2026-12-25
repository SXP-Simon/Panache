import sys,asyncio,json,os,tempfile
from pathlib import Path
from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
from mcp_client import isolated_session,call,open_db
async def run():
    os.environ["PANACHE_FONT_DIR"]=str(Path("assets/font_assets").resolve())
    os.environ["PANACHE_MARKDOWN_WORKER"]=str(Path("app/web/prepare-text-worker.js").resolve())
    with tempfile.TemporaryDirectory() as root:
        home=Path(root)
        async with isolated_session(sys.argv[1],home) as (client,_):
            saved=(await call(client,"save_section",markdown="\n".join(["实验记录"]*70),style={"seed":23,"font":"李国夫手写体.ttf","font_size":36})).structuredContent
            key=dict(draft_id=saved["draft_id"])
            await call(client,"tune_handwriting",**key,expected_revision=1,changes={"width":286,"height":100,"left_margin":10,"right_margin":10,"top_margin":10,"bottom_margin":10,"line_spacing":58,"strikethrough_probability":0,"line_spacing_sigma":0})
            size=(await call(client,"storage_usage",**key)).structuredContent["home_file_bytes"]
        env={k:os.environ[k] for k in ("PANACHE_FONT_DIR","PANACHE_MARKDOWN_WORKER")}
        env.update(PANACHE_MCP_HOME=root,HOME=root,PANACHE_MCP_MAX_HOME_BYTES=str(size+300000),PANACHE_MCP_RSI="1")
        params=StdioServerParameters(command=sys.argv[1],cwd=root,env=env)
        async with stdio_client(params) as streams,ClientSession(*streams) as client:
            await client.initialize()
            args=dict(**key,width_mm=148,all_pages=True,compensation="full",include_file=True)
            rsi=await client.call_tool("export_writerstudio",dict(**args,rsi_task_id="unused"))
            assert rsi.isError and "unknown field" in rsi.content[0].text,rsi
            print("RSI-on rejected rsi_task_id before export")
            result=await client.call_tool("export_writerstudio",args)
            assert result.isError and "storage_failed" in result.content[0].text,result.content[0].text[:140]
            print(result.content[0].text)
            plan=(await call(client,"plan_cleanup",**key)).structuredContent
            assert plan["entries"]==[]
            assert list((home/"exports").iterdir())==[]
            with open_db(home) as db:
                assert db.execute("select count(*) from export_files").fetchone()==(0,)
            print("rollback verified on disk and in SQLite")
            ok=await call(client,"export_writerstudio",**key,width_mm=148,page=4)
            assert ok.structuredContent["page"]==4
            print("single page retry under budget OK")
asyncio.run(run())
