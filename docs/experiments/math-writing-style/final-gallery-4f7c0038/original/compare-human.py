import asyncio, json, os, sys, xml.etree.ElementTree as E
from pathlib import Path
from tempfile import TemporaryDirectory
from PIL import Image, ImageDraw, ImageFont
repo, mcp, worker, directory=map(lambda s: Path(s).resolve(),sys.argv[1:5])
selection=sys.argv[5] if len(sys.argv)>5 else "cases"
sys.path.insert(0,str(repo/'crates/panache-mcp/tests'))
from math_writing_samples import export_image
from mcp_client import isolated_session, call
from PIL.Image import Resampling
samples=json.loads((directory/(selection+'.json')).read_text(encoding='utf-8-sig'))
paper='李国夫手写体.ttf'
def text_font(size):
    return ImageFont.truetype(str(repo/'assets/font_assets/霞鹜文楷.ttf'),size)
def human(path):
    root=E.parse(path)
    meta={a.get('type'):a.text for a in root.findall('{*}annotation')}
    assert meta['inkCreationMethod']=='human'
    strokes=[[tuple(map(float,p.split()))[:2] for p in t.text.split(',')] for t in root.findall('{*}trace')]
    x,y=zip(*[p for s in strokes for p in s]); x0,y0=min(x),min(y)
    # InkML stores trajectories only. Rasterize to an explicit display nib at the
    # intended viewing size so high-resolution tablets do not get hairline ink.
    fit=min(347/max(1,max(x)-x0),86/max(1,max(y)-y0))
    scale=fit*4; rad=4
    img=Image.new('L',(round((max(x)-x0)*scale)+14,round((max(y)-y0)*scale)+14),0)
    draw=ImageDraw.Draw(img)
    for stroke in strokes:
        points=[((a-x0)*scale+7,(b-y0)*scale+7) for a,b in stroke]
        if len(points)>1: draw.line(points,fill=255,width=round(2*rad),joint='curve')
        for a,b in (points[0],points[-1]): draw.ellipse((a-rad,b-rad,a+rad,b+rad),fill=255)
    return img.crop(img.getbbox()),meta
def format_board(entries,out):
    # Only uniform fitting of whole expressions. Preserve the relative size, spacing and vertical positions within each row.
    W=1152; H=140+len(entries)*165+65; page=Image.new('RGB',(W,H),'#ffffff'); dr=ImageDraw.Draw(page)
    def label(x,y,s,size=18,col='#25414a'): dr.text((x,y),s,font=text_font(size),fill=col)
    label(24,12,'同一条公式，三种笔迹',33)
    label(25,60,'每行照录同一份真人原式。整式等比显示，保留各自的字形、相对大小和字距。',20)
    starts=[26,411,787]; widths=[352,347,344]
    for x,s in zip(starts,['真人原始轨迹','Panache · 工整','Panache · 潦草']): label(x,108,s,21)
    for i,(case,meta,masks) in enumerate(entries):
        y=145+i*165
        dr.line((21,y,W-23,y), fill='#bccdcf',width=1)
        label(26,y+4,case['name'],16,'#48656a')
        for x,w,mask in zip(starts,widths,masks):
            sc=min(w/mask.width,86/mask.height)
            im=mask.resize((max(1,round(sc*mask.width)),max(1,round(sc*mask.height))),Resampling.LANCZOS)
            page.paste('#191d1e',(x,y+40+(86-im.height)//2),im)
        label(27,y+130,f"MathWriting · {meta['splitTagOriginal']}/{meta['sampleId']}",14,'#66767a')
    label(24,H-58,'真人轨迹 © Google LLC，CC BY-NC-SA 4.0。无原始压力数据，统一笔宽重绘。',16,'#526970')
    label(24,H-32,'Panache 使用李国夫手写体，46 px，种子 23，默认扰动。',15,'#526970')
    page.save(out)
async def main():
    os.environ['PANACHE_FONT_DIR']=str(repo/'assets/font_assets');os.environ['PANACHE_MARKDOWN_WORKER']=str(worker)
    entries=[]
    with TemporaryDirectory() as home:
        async with isolated_session(mcp,Path(home)) as (client,_):
            for case in samples:
                path=directory/'inks'/(case['id']+'.inkml')
                mask,meta=human(path)
                masks=[mask]; mask.save(directory/(case['id']+'-human.png'))
                for mode in ('neat','loose'):
                    saved=await call(client,'save_section',markdown='$'+meta['normalizedLabel']+'$',style={
                        'font':paper,'font_size':46,'seed':23,'math_writing_style':mode,'transparent_background':True})
                    draft=saved.structuredContent['draft_id']
                    tuned=await call(client,'tune_handwriting',draft_id=draft,expected_revision=1,changes={
                        'width':1450,'height':600,'left_margin':46,'right_margin':32,'top_margin':35,'bottom_margin':30,'line_spacing':95,'paper':'plain'})
                    im=await export_image(client,draft,tuned.structuredContent['revision'])
                    ink=im.getchannel('A');ink=ink.crop(ink.getbbox());ink.save(directory/(case['id']+'-'+mode+'.png'))
                    masks.append(ink)
                entries.append((case,meta,masks))
    format_board(entries,directory/('human-same-equations.png' if selection=='cases' else selection+'.png'))
if __name__=='__main__':asyncio.run(main())
