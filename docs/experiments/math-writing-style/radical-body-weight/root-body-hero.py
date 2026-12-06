"""Render the original problem beside five consecutive square roots from the same MCP."""
from pathlib import Path
import sys
from PIL import Image, ImageDraw, ImageFont
repo,old,new,out=map(Path,sys.argv[1:])
f=repo/'assets/font_assets/霞鹜文楷.ttf'
paper=Image.new('RGB',(1050,518),'white')
draw=ImageDraw.Draw(paper)
def label(x,y,value,size=18,color='#26404a'):
    draw.text((x,y),value,font=ImageFont.truetype(str(f),size),fill=color)
def put(file,x,cy,scale):
    im=Image.open(file).getchannel('A')
    im=im.resize((round(im.width*scale),round(im.height*scale)),Image.Resampling.LANCZOS)
    paper.paste('#1c1c1c',(x,round(cy-im.height/2)),im)
label(19,11,'同一支笔写原题，再连写五个根号',28)
label(21,52,'李国夫手写体 · 46 px · 种子 23 · 整稿笔画粗细 0 px',18)
label(177,87,'原题中的长根式',18)
label(520,87,'同一行的五个短根式',18)
for n,(title,tip,folder,mode) in enumerate([('上版工整','',old,'neat'),('本版工整','完整下行钩',new,'neat'),('本版潦草','短脚直接上提',new,'loose')]):
    y=114+130*n
    draw.line((18,y,1030,y),fill='#c4cfd1')
    label(21,y+39,title,22)
    label(23,y+77,tip,16,'#48666d')
    put(folder/f'radical-{mode}.png',177,y+67,1.48)
    put(folder/f'root-five-{mode}.png',520,y+67,1.72)
paper.save(out,optimize=True)
