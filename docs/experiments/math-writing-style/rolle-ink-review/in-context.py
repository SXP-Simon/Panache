from pathlib import Path
import sys
from PIL import Image, ImageDraw, ImageFont
repo, references, modes, output=map(Path,sys.argv[1:])
def font(n): return ImageFont.truetype(str(repo/'assets/font_assets/霞鹜文楷.ttf'),n)
def read(p):
    im=Image.open(p)
    return im if im.mode=='L' else im.getchannel('A')
paper=Image.new('RGB',(1110,720),'white');draw=ImageDraw.Draw(paper)
def label(x,y,t,n=16,c='#25414b'):draw.text((x,y),t,font=font(n),fill=c)
def put(ink,x,y,scale):
    im=ink.resize((max(1,round(ink.width*scale)),max(1,round(ink.height*scale))),Image.Resampling.LANCZOS)
    paper.paste('#171c1e',(x,y),im)
def ref(id,x,y,maxw,maxh):
    ink=read(references/(id+'-human.png'));put(ink,x,y,min(maxw/ink.width,maxh/ink.height))
label(20,9,'回到题目里看笔迹',31)
label(22,54,'左栏取自真人记录的相近算式。中、右两栏重排题图，用相同字体、字号、种子和默认扰动。',18)
for x,t in [(22,'真人原迹 · 同类算式'),(349,'Panache · 工整'),(733,'Panache · 潦草')]:label(x,100,t,21)
rows=[
    (137,213,'题图一　区间里的 ∃ 和 ξ','rolle'),
    (363,134,'题图二　分母内的根号','radical'),
    (512,133,'题图二的延伸　把根内的量记作大写 Σ(x)','sigma'),
]
for y,h,n,slug in rows:
    draw.line((19,y,1091,y),fill='#b6c8cb');label(22,y+4,n,16,'#45646b')
    masks=[read(modes/f'{slug}-{m}.png') for m in ['neat','loose']]
    sc=min(352/max(im.width for im in masks),(h-53)/max(im.height for im in masks),1.30)
    for x,im in zip([349,733],masks):
        put(im,x,round(y+36+(h-45-im.height*sc)/2),sc)
    if slug=='rolle':
        label(24,y+38,'记录一 · 集合关系中的 ∃c',13)
        ref('35717b5b3fa2011e',24,y+63,294,47)
        label(24,y+120,'记录二 · 同一行的三个 ξ',13)
        ref('01058e873802b3d2',24,y+144,294,53)
    elif slug=='radical':
        ref('1e5e33fe83cccf09',24,y+44,293,84)
    else:ref('e9c7fbe441eaeea4',24,y+47,293,70)
draw.line((19,654,1091,654),fill='#b6c8cb')
label(22,667,'题图一依可见区间重排。Σ(x) 是为对照大写字母而补的记号。真人轨迹按整式等比缩放、统一笔宽重绘。',15,'#516a71')
label(22,691,'真人轨迹 © Google LLC · MathWriting · CC BY-NC-SA 4.0　｜　Panache · 李国夫手写体 46 px · 种子 23',14,'#516a71')
paper.save(output)
