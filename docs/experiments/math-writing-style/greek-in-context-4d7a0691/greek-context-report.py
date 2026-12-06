from pathlib import Path
from io import BytesIO
from zipfile import ZipFile
from PIL import Image,ImageDraw,ImageFont
import hashlib,json,sys
old,new,repo = map(Path, sys.argv[1:])
fonts=lambda s: ImageFont.truetype(str(repo/"assets/font_assets/霞鹜文楷.ttf"),s)
names=['ξ','ζ','ν']
slugs=['xi','zeta','nu']
previous=json.loads((old/'manifest.json').read_text("utf8"))
current=json.loads((new/'manifest.json').read_text("utf8"))
report={}
with ZipFile(old/'original-pages.zip') as a, ZipFile(new/'original-pages.zip') as b:
    for conf in ("li38","li22","qing22"):
        info=current["groups"][conf]
        records=[]
        for name,slug in zip(names,slugs):
            for mode in ('neat','loose'):
                pa=previous['groups'][conf]['cases'][slug][mode]
                pb=info['cases'][slug][mode]
                first_raw=a.read(pa['page']); second_raw=b.read(pb['page'])
                assert hashlib.sha256(first_raw).hexdigest()==pa['sha256']
                assert hashlib.sha256(second_raw).hexdigest()==pb['sha256']
                assert pa['prepared']==pb['prepared']
                if mode=='neat':
                    assert first_raw==second_raw,(conf,slug)
                else:
                    records.append((name,[Image.open(BytesIO(data)).getchannel('A') for data in (first_raw,second_raw)]))
        report[conf] = {"neat_unchanged":3}
        board=Image.new('RGB',(1000,421),'white')
        g=ImageDraw.Draw(board)
        g.text((17,10),"修正前后 · 只看潦草裸字五连写",font=fonts(29),fill="#203d4a")
        zoom=2 if info['size']==22 else 1
        title=f"{info['font'][:-4]} · {info['size']} px · 种子 {info['seed']} · "+('原始像素' if zoom==1 else '按原像素放大 2×')
        g.text((17,48),title,font=fonts(17),fill="#43626b")
        for x,title in zip((101,544),("修改前","修改后")):
            g.text((x,78),title,font=fonts(22),fill="#254e62")
        for i,(name,pages) in enumerate(records):
            y=112+i*99
            g.line((15,y,984,y),fill="#bccbd1")
            g.text((20,y+16),name,font=fonts(25),fill="#203d4a")
            for x,page in zip((101,544),pages):
                # The first row contains only the bare letters. The second row
                # begins after one page line interval.
                row=page.crop((0,90,page.width,177))
                row=row.crop(row.getbbox())
                if zoom>1:
                    row=row.resize((row.width*zoom,row.height*zoom),Image.Resampling.NEAREST)
                board.paste("#232629",(x,y+19),row)
        board.save(new/f"before-after-{conf}.png",optimize=True)
print(report)
