"""Cut actual strokes out of four recordings; keep each writer's relative sizes and order."""
import math, sys, xml.etree.ElementTree as E
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont
repo, inputs, modes, out = [Path(s).resolve() for s in sys.argv[1:]]
S=2
font_path=repo/'assets/font_assets/霞鹜文楷.ttf'
items=[
    ('∃','exists','38a8c19769531c0b',[[0,1],[10,11]]),
    ('Σ','sigma','e9c7fbe441eaeea4',[[0],[4],[8],[12]]),
    ('ξ','xi','01058e873802b3d2',[[0],[8],[15]]),
    ('根号','root','017c4e5970880570',[[2],[6]]),
]
def cuts(sample,groups):
    xml=E.parse(inputs/(sample+'.inkml'))
    assert any(a.get('type')=='inkCreationMethod' and a.text=='human' for a in xml.findall('{*}annotation'))
    source=[[tuple(map(float,p.split()))[:2] for p in tr.text.split(',')] for tr in xml.findall('{*}trace')]
    sets=[[source[i] for i in ids] for ids in groups]
    xs=[(min(x for tr in group for x,y in tr),max(x for tr in group for x,y in tr)) for group in sets]
    ys=[y for group in sets for tr in group for _,y in tr]
    s=min(45/(max(ys)-min(ys)),(197-18*(len(groups)-1))/sum(b-a for a,b in xs))*S
    im=Image.new('L',(420,108),0); draw=ImageDraw.Draw(im);left=8
    for group,(a,b) in zip(sets,xs):
        for tr in group:
            pts=[(left+(x-a)*s,5+(y-min(ys))*s) for x,y in tr]
            draw.line(pts,fill=255,width=4,joint='curve')
            for x,y in (pts[0],pts[-1]): draw.ellipse((x-2,y-2,x+2,y+2),fill=255)
        left+=(b-a)*s+18*S
    return im.crop(im.getbbox())
def compose():
    page=Image.new('RGB',(1030*S,449*S),'white');dr=ImageDraw.Draw(page)
    def label(x,y,t,p=17,color='#26444d'):
        dr.text((x*S,y*S),t,font=ImageFont.truetype(str(font_path),p*S),fill=color)
    label(18,9,'同一个符号，连续写几次',28)
    label(18,51,'真人栏每组取自一次完整书写，按原序并排。右侧两栏各在同一行写五次。',17)
    for x,t in [(70,'真人原迹 · 2–4 次'),(314,'工整 · 五次'),(657,'潦草 · 五次')]: label(x,90,t,19)
    for i,(title,key,id,strokes) in enumerate(items):
        y=124+i*68;dr.line((18*S,y*S,1010*S,y*S),fill='#c7d4d5',width=2)
        label(17,y+14,title,21)
        h=cuts(id,strokes);page.paste('#1b1b1b',(74*S,int((y+34)*S-h.height/2)),h)
        for x,m in [(314,'neat'),(657,'loose')]:
            a=Image.open(modes/f'{key}-five-{m}.png').getchannel('A')
            # Keep the two product columns at the same scale, including all spacing.
            f=1.17*S
            a=a.resize((round(a.width*f),round(a.height*f)),Image.Resampling.LANCZOS)
            page.paste('#1b1b1b',(x*S,int((y+34)*S-a.height/2)),a)
    label(18,403,'真人栏保留同条记录中的相对高低与大小，重新排了间距，按统一笔宽重绘。',15,'#556970')
    label(18,425,'真人轨迹 © Google LLC · MathWriting · CC BY-NC-SA 4.0　｜　Panache · 李国夫手写体 46 px · 种子 23',13,'#556970')
    page.resize((1030,449),Image.Resampling.LANCZOS).save(out)
compose()
