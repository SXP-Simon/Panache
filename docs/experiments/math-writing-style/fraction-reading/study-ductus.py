from pathlib import Path
import sys, re, ast
from PIL import Image, ImageDraw, ImageFont
repo,out=map(Path,sys.argv[1:]);out.mkdir(parents=True,exist_ok=True)
src=(repo/'crates/handwriting-core/src/render/glyph/pen/greek/quick.rs').read_text(encoding='utf8')
factor=2
im=Image.new('RGB',(690*factor,338*factor),'white');draw=ImageDraw.Draw(im)
def caption(x,y,txt,size=15,fill='#395059'):
    draw.text((x*factor,y*factor),txt,font=ImageFont.truetype(str(repo/'assets/font_assets/霞鹜文楷.ttf'),size*factor),fill=fill)
caption(16,7,'π 和 θ 怎样下笔',25)
caption(16,43,'按引擎路径分色。蓝色为第一笔，橙色为第二笔，绿色为第三笔。',16)
for i,(letter,joined,notice) in enumerate([('π',True,'顶横折入右腿，再补左腿'),('π',False,'先写两腿，最后补顶横'),('θ',True,'从右腰起绕一圈，接着穿回中横'),('θ',False,'先绕椭圆，提笔写中横')]):
    start=src.index("'"+letter+"'"+(' if joined' if joined else '')+' =>')
    paths=src[start:src.index(']),',start)]
    strokes=[ast.literal_eval('['+w+']') for w in re.findall(r'&\[\s*(\([^\]]+)\]',paths)]
    row=72+i*65
    draw.line((16*factor,row*factor,672*factor,row*factor),fill='#c7d1d3')
    caption(17,row+14,f'{letter} · {len(strokes)} 笔',19);caption(346,row+15,notice)
    for j in range(len(strokes)):
        for k,stroke in enumerate(strokes[:j+1]):
            prev=stroke[0]; points=[prev]
            for c,b in zip(stroke[1::2],stroke[2::2]):
                for step in range(1,9):
                    t=step/8;u=1-t
                    points.append(tuple(u*u*prev[n]+2*u*t*c[n]+t*t*b[n] for n in (0,1)))
                prev=b
            scale=.45
            p=[((111+j*76+x*scale)*factor,(row+52+y*scale)*factor) for x,y in points]
            draw.line(p,fill=['#27577b','#a64921','#23815e'][k],width=4,joint='curve')
im.resize((690,338),Image.Resampling.LANCZOS).save(out/'ductus.png')
