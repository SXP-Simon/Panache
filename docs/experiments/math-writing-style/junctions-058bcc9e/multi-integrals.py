"""Export loose integral families through the release MCP, preserving native scale."""
import argparse, asyncio, importlib.util, os, sys
from pathlib import Path
from tempfile import TemporaryDirectory
from PIL import Image, ImageDraw, ImageFont
import json
async def main(args):
    spec=importlib.util.spec_from_file_location("complex",args.helper)
    helper=importlib.util.module_from_spec(spec)
    spec.loader.exec_module(helper)
    sys.path.insert(0,str(args.repo/"crates/panache-mcp/tests"))
    from mcp_client import isolated_session
    os.environ.update(PANACHE_MARKDOWN_WORKER=str(args.repo/"app/web/prepare-text-worker.js"),
                      PANACHE_FONT_DIR=str(args.repo/"assets/font_assets"))
    rows=[]
    output=Path(__file__).parent/'multi-integrals'
    output.mkdir(exist_ok=True)
    tex=r"$\int\quad\iint\quad\iiint\quad\oint$"
    with TemporaryDirectory() as tmp:
        home=Path(tmp)
        async with isolated_session(args.binary,home) as (client,_):
            for font,tag in [('志莽行书.ttf','zhimang'),('霞鹜文楷.ttf','wenkai')]:
                helper.FONT,helper.SIZE,helper.SEED=font,72,23
                row=await helper.export_one(client,home,output,tag,tex,'loose')
                rows.append((font,row,tag))
    canvas=Image.new('RGB',(720,345),'white')
    draw=ImageDraw.Draw(canvas)
    label=ImageFont.truetype(str(args.repo/'assets/font_assets/霞鹜文楷.ttf'),20)
    draw.text((18,10),'72 px 多重积分 · 单积分、二重、三重与闭路',font=label,fill='#193542')
    for i,(font,row,tag) in enumerate(rows):
        ink=Image.open(output/(tag+'-loose.png')).convert('RGBA')
        ink=ink.crop(ink.getchannel('A').getbbox())
        draw.text((18,55+142*i),font.removesuffix('.ttf'),font=label,fill='#193542')
        canvas.paste(ink,(25,90+142*i),ink)
    canvas.save(output/'integrals.png')
    (output/'manifest.json').write_text(json.dumps({'markdown':tex,'size':72,'seed':23,'rows':rows},ensure_ascii=False,indent=2),encoding='utf8')
if __name__=='__main__':
    p=argparse.ArgumentParser()
    for key in ['repo','helper','binary']:p.add_argument('--'+key,type=lambda x: Path(x).resolve(),required=True)
    asyncio.run(main(p.parse_args()))
