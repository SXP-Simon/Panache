import asyncio, sys, os
from pathlib import Path
from PIL import ImageOps
from tempfile import TemporaryDirectory
repo, binary, worker, out=map(lambda s:Path(s).resolve(),sys.argv[1:])
sys.path.insert(0,str(repo/'crates/panache-mcp/tests'))
from mcp_client import isolated_session,call
from math_writing_samples import export_image
async def main():
    os.environ['PANACHE_FONT_DIR']=str(repo/'assets/font_assets')
    os.environ['PANACHE_MARKDOWN_WORKER']=str(worker)
    note=r"""圆周运动

角位移　$\theta(t)=\theta_0+\omega t$

周期　$T=\frac{2\pi}{\omega}$，频率　$f=\frac{1}{T}$

速率　$v=\sqrt{v_x^2+v_y^2}$"""
    with TemporaryDirectory() as tmp:
        async with isolated_session(binary,Path(tmp)) as (client,_):
            saved=await call(client,'save_section',markdown=note,style={'font':'李国夫手写体.ttf','font_size':40,'seed':23,'math_writing_style':'loose','transparent_background':True})
            draft=saved.structuredContent['draft_id']
            tuned=await call(client,'tune_handwriting',draft_id=draft,expected_revision=1,changes={'width':800,'height':780,'left_margin':32,'right_margin':28,'top_margin':28,'bottom_margin':28,'line_spacing':80,'paper':'plain'})
            ink=await export_image(client,draft,tuned.structuredContent['revision'])
            mask=ink.getchannel('A')
            cropped=ink.crop(mask.getbbox())
            from PIL import Image
            sheet=Image.new('RGB',(cropped.width+40,cropped.height+40),'white')
            sheet.paste(cropped,(20,20),cropped);sheet.save(out/'class-note.png')
asyncio.run(main())
