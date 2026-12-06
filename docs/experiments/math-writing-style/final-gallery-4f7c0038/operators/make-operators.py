"""Run python make-operators.py <Panache repo> <release MCP> <output>; uses the sibling complex gallery exporter."""
import asyncio,json,os,sys
from pathlib import Path
from tempfile import TemporaryDirectory
from PIL import ImageFont

sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"complex"))
from make_complex import BASE_CONTROL,FONT,SIZE,SEED,draw_board,export_one
ROWS=[
    ("quantifiers","存在、否定存在与全称",r"\exists x\in A,\quad \nexists y\in B,\quad \forall z\in C"),
    ("sigma","大写 Σ、小写 σ、词尾 ς 与带上下限的求和",r"\Sigma,\quad\sigma,\quad\varsigma,\quad\sum_{i=1}^{n}x_i"),
    ("relations","集合的归属、包含和交集",r"A\subseteq B\Rightarrow A\cap B=A,\quad x\notin A"),
    ("equivalence","两个方向的蕴含与等价",r"P\Rightarrow Q,\quad P\Leftarrow Q,\quad P\Leftrightarrow Q"),
    ("compare","不等号的附横和否定斜笔",r"a\leq b,\quad b\geq a,\quad a\neq b"),
    ("arithmetic","加减、正负、乘与除",r"(a+b)(a-b)=a^2-b^2,\quad\pm,\quad\times,\quad\div"),
]
async def main():
    repo,binary,out=map(lambda s:Path(s).resolve(),sys.argv[1:])
    sys.path.insert(0,str(repo/"crates/panache-mcp/tests"))
    from mcp_client import isolated_session
    os.environ["PANACHE_FONT_DIR"]=str(repo/"assets/font_assets")
    os.environ["PANACHE_MARKDOWN_WORKER"]=str(repo/"app/web/prepare-text-worker.js")
    pages=out/"exports";pages.mkdir(parents=True,exist_ok=True)
    data={"font":FONT,"size":SIZE,"seed":SEED,"controls":BASE_CONTROL,"cases":{}}
    with TemporaryDirectory() as tmp:
        home=Path(tmp)
        async with isolated_session(binary,home) as (client,_):
            for key,caption,tex in ROWS:
                rec={"markdown":"$"+tex+"$","caption":caption}
                for mode in ("neat","loose"):
                    rec[mode]=await export_one(client,home,pages,key,rec["markdown"],mode)
                assert rec["neat"]["prepared"]==rec["loose"]["prepared"]
                data["cases"][key]=rec
    draw_board(out/"operators.png",pages,ROWS,"量词、关系符与运算符",lambda n:ImageFont.truetype(str(repo/"assets/font_assets/霞鹜文楷.ttf"),n))
    (out/"manifest.json").write_text(json.dumps(data,ensure_ascii=False,indent=2)+"\n",encoding="utf8")
asyncio.run(main())
