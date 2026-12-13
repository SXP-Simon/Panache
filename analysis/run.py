import asyncio, json, time, sys
from pathlib import Path
from tempfile import TemporaryDirectory
from zipfile import ZipFile
from mcp_client import isolated_session, call
from smoke import png
out=Path(__file__).resolve().parent
doc={"markdown":"自然观察笔记　春分\n清晨走过河边的小路，昨晚还紧闭的花苞，今天已经露出了一点淡粉色。树梢落着两只麻雀。风一吹，小小的影子就在水面上晃动。\n\n我在桥头选了一棵老柳树，描下嫩芽的轮廓，记下太阳爬过屋顶的时刻。明天再看，新叶能长多高？","style":{"font":"神韵英子楷书.ttf","font_size":38,"homework":True,"seed":47,"ink":"#293654"}}
(out/"input.json").write_text(json.dumps(doc,ensure_ascii=False,indent=2),encoding="utf8")
async def run():
    with TemporaryDirectory() as home:
        async with isolated_session(Path(sys.argv[1]).resolve(),Path(home)) as (client,_):
            stats={}
            for name,mode in [("sheet.png","sheet"),("photo.jpg","sheet"),("sheet.png","guided")]:
                t=time.perf_counter()
                response=await call(client,"measure_handwriting",path=str(out/name),mode=mode,target_size=38)
                key="guided" if mode=="guided" else Path(name).stem
                data=response.structuredContent
                stats[key]={"elapsed_ms":round(1000*(time.perf_counter()-t),1),"input_bytes":(out/name).stat().st_size,"top":data["changes"]["font"]}
                print(name,mode,stats[key],data["measurements"],flush=True)
                (out/(key+"-mcp.json")).write_text(json.dumps(data,ensure_ascii=False,indent=2),encoding="utf8")
                if name=="photo.jpg":
                    assert data["measurements"]["rectified"]
                    selected=data["candidates"]
            doc_info=(await call(client,"save_section",**doc)).structuredContent
            key={"draft_id":doc_info["draft_id"]}
            for i in range(4):
                if i:
                    result=(await call(client,"tune_handwriting",**key,expected_revision=i,changes=selected[i-1]["changes"])).structuredContent
                    assert result["revision"]==i+1
                t=time.perf_counter()
                data=png(await call(client,"preview_handwriting",**key,revision=i+1))
                name=["before","after","second","third"][i]
                (out/(name+".png")).write_bytes(data)
                stats[name]={"elapsed_ms":round(1000*(time.perf_counter()-t),1),"png_bytes":len(data)}
                z=(await call(client,"export_handwriting",**key,revision=i+1,format="zip")).structuredContent
                with ZipFile(z["path"]) as archive:
                    assert archive.read("0.png")==data
                    stats[name]["pages"]=len(archive.namelist())
                print(name,stats[name],flush=True)
            (out/"metrics.json").write_text(json.dumps(stats,ensure_ascii=False,indent=2),encoding="utf8")
asyncio.run(run())


