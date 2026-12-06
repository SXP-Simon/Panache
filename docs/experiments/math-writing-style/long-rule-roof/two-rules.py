"""Show two scales of the same original-equation exports."""
from pathlib import Path
from PIL import Image,ImageFont,ImageDraw
import sys
repo,baseline,current,out=map(Path,sys.argv[1:])
fontfile=repo/'assets/font_assets/霞鹜文楷.ttf'
def label(d,x,y,s,n=17):
    d.text((x,y),s,font=ImageFont.truetype(str(fontfile),n),fill='#26414c')
def ink(page,im,x,y,scale):
    im=im.resize((round(im.width*scale),round(im.height*scale)),Image.Resampling.LANCZOS)
    page.paste('#17191a',(x,y),im)
def part(im,n):
    from itertools import groupby
    xs=[x for x in range(im.width) if im.crop((x,0,x+1,im.height)).getextrema()[1]>8]
    groups=[list(g) for _,g in groupby(enumerate(xs),key=lambda t:t[1]-t[0])]
    x=groups[n];p=im.crop((x[0][1],0,x[-1][1]+1,im.height))
    return p.crop(p.getbbox())
def paint():
    a=Image.new('RGB',(1090,696),'white');d=ImageDraw.Draw(a)
    label(d,20,8,'同一个分式，分数线独立起笔，根顶从斜臂接出',28)
    label(d,21,54,'李国夫手写体 · 46 px · 默认笔画粗细与扰动 · 上下两版使用相同种子',17)
    label(d,143,89,'连续写五次 · 种子 23',18)
    for i,(src,title) in enumerate([(baseline,'修改前'),(current,'修改后')]):
        y=120+i*111;d.line((18,y,1070,y),fill='#becbcf')
        label(d,21,y+37,title,21)
        ink(a,Image.open(src/'46-23-loose.png'),143,y+8,1.04)
    y=347;d.line((18,y,1070,y),fill='#becbcf')
    label(d,20,y+9,'放大看每次起收笔',21)
    label(d,143,y+48,'种子 23 · 第五笔',17);label(d,654,y+48,'种子 7 · 第二笔',17)
    for i,(src,title) in enumerate([(baseline,'修改前'),(current,'修改后')]):
        yy=y+80+i*130
        label(d,20,yy+35,title,19)
        for seed,n,x in [(23,4,143),(7,1,654)]:
            ink(a,part(Image.open(src/f'46-{seed}-loose.png'),n),x,yy,1.48)
    a.save(out/'both-lines.png',optimize=True)
    b=Image.new('RGB',(1090,420),'white');d=ImageDraw.Draw(b)
    for i,(src,seed,n) in enumerate([(current,23,4),(baseline,23,4),(baseline,7,1),(current,7,1)]):
        x=35+(i%2)*534;y=15+(i//2)*198
        label(d,x,y,chr(65+i),24);ink(b,part(Image.open(src/f'46-{seed}-loose.png'),n),x+60,y+5,2.1)
    b.save(out/'read-unlabelled.png',optimize=True)
paint()
