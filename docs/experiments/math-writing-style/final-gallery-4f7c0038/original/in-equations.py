"""Export five instances of the same source in one real MCP draft, with the default pen variation."""
import argparse, asyncio, hashlib, json, os, sys
from pathlib import Path
from tempfile import TemporaryDirectory
from PIL import Image, ImageDraw, ImageFont

repo, binary, worker, data = [Path(p).resolve() for p in sys.argv[1:5]]
sys.path.insert(0,str(repo/'crates/panache-mcp/tests'))
from mcp_client import isolated_session, call
from math_writing_samples import export_image

cases = [
    ('rolle-five',r"\exists\xi\in(a,c),\ f'(\xi)",'题一可见片段　区间内的 ∃ξ 与导数中的 ξ'),
    ('sigma-in-root-five',r"\frac{dx}{\sqrt{\Sigma(x)}}",'题二延伸　让大写 Σ 出现在同一分母的根号内'),
    ('fraction-five',r"\frac{dx}{\sqrt{1-\frac{1}{2}\sin^2{x}}}",'题二原式　分数线、根顶与内层分式'),
]
def text(d,x,y,s,n=17,c='#29434d'):
    d.text((x,y),s,font=ImageFont.truetype(str(repo/'assets/font_assets/霞鹜文楷.ttf'),n),fill=c)
async def main():
    os.environ['PANACHE_FONT_DIR']=str(repo/'assets/font_assets')
    os.environ['PANACHE_MARKDOWN_WORKER']=str(worker)
    record={}
    for px,seed,face in [(46,23,'李国夫手写体'),(22,71,'青叶手写体')]:
        masks={}
        with TemporaryDirectory() as home:
            async with isolated_session(binary,Path(home)) as (client,_):
                for slug,tex,_ in cases:
                    source='$'+r'\quad '.join([tex]*5)+'$'
                    for mode in ['neat','loose']:
                        style={'font':face+'.ttf','font_size':px,'seed':seed,'math_writing_style':mode,'transparent_background':True}
                        paper={'width':2200,'height':650,'top_margin':35,'bottom_margin':30,'left_margin':46,'right_margin':32,'line_spacing':95,'paper':'plain'}
                        draft=(await call(client,'save_section',markdown=source,style=style)).structuredContent['draft_id']
                        revision=(await call(client,'tune_handwriting',draft_id=draft,expected_revision=1,changes=paper)).structuredContent['revision']
                        page=await export_image(client,draft,revision); bounding=page.getchannel('A').getbbox()
                        image=page.crop(bounding)
                        # A five-item source must stay on a single line. A second baseline would be >95px lower.
                        assert image.height<95 and image.width>px*6 and bounding[1]>0
                        target=data/str(px)/(slug+'-context-'+mode+'.png')
                        image.save(target); masks[slug,mode]=image.getchannel('A')
                        record[str(target.relative_to(data)).replace('\\','/')]={'source':source,'paper':paper,'style':style,'bbox':bounding,'sha256':hashlib.sha256(target.read_bytes()).hexdigest()}
        out=Image.new('RGB',(1120,1200),'white');d=ImageDraw.Draw(out)
        text(d,20,8,'四个符号放回算式，连续写五遍',29)
        text(d,20,53,f'{face} · {px} px · 种子 {seed} · 同一行的连续落笔 · 默认笔迹扰动',17)
        y=89
        for slug,tex,label in cases:
            d.line((18,y,1100,y),fill='#bdcbcf');text(d,20,y+7,label,17);y+=41
            scale=min(1.,(1100-100)/max(masks[slug,m].width for m in ['neat','loose']))
            for mode,title in [('neat','工整'),('loose','潦草')]:
                mask=masks[slug,mode]
                if scale!=1:mask=mask.resize((round(mask.width*scale),round(mask.height*scale)),Image.Resampling.LANCZOS)
                h=max(mask.height,25);text(d,22,y+(h-24)//2,title,18)
                out.paste('#202124',(99,y+(h-mask.height)//2),mask)
                y+=h+16
            y+=4
        d.line((18,y,1100,y),fill='#bdcbcf')
        text(d,20,y+10,'Σ(x) 是为检视大写字母引入的记号，等于第二题根内的表达式。各组两种模式以相同比例显示。',15)
        out.crop((0,0,1120,y+46)).save(data/f'in-equations-{px}.png',optimize=True)
    (data/'in-equations.json').write_text(json.dumps(record,ensure_ascii=False,indent=2)+'\n',encoding='utf8')
asyncio.run(main())
