"""Generate timings.png directly from the retained readback medians."""
from csv import DictReader
from PIL import Image, ImageDraw, ImageFont

ink, mid, green, gray = '#16344a', '#486476', '#087762', '#7794ab'
im = Image.new('RGB', (1400, 880), '#f7f5ef')
d = ImageDraw.Draw(im)
def text(x,y,s,size=23,color=ink,anchor='lm'):
    d.text((x,y),s,font=ImageFont.truetype('NotoSansCJK-Regular.ttc',size,index=2),
           fill=color,anchor=anchor)

rows = {}
with open('results/summary.csv', encoding='utf8') as f:
    for r in DictReader(f):
        rows[r['sheet'],r['view'],r['zoom']] = r
text(61,64,'放大检查时，预览少画多少？',41)
text(61,124,'每组 24 次离屏绘制并读回，取中位数。横条越短，等待越少。',23,mid)
for x,title,c in [(890,'整层绘制',gray),(1110,'每 32 笔绘制',green)]:
    d.rounded_rectangle((x,58,x+29,75),radius=5,fill=c)
    text(x+41,66,title,23,ink)
text(892,122,'Flutter 3.47.5  ·  Linux  ·  单位 ms',22,mid)
for i,(sheet,view,zoom,title) in enumerate([
    ('a4','ink','1','密集 A4     整页'),
    ('a4','ink','4','密集 A4     4×'),
    ('a4','colors','12','密集 A4     12×   分色'),
    ('limit','ink','1','满载横条   整页'),
    ('limit','ink','41','满载横条   41×'),
    ('limit','colors','41','满载横条   41×   分色')]):
    y=225+i*92
    r=rows[sheet,view,zoom]
    text(62,y,title,22)
    d.line((317,y+44,1335,y+44),fill='#dce0db',width=1)
    for dy,style,color in [(-16,'plain_ms',gray),(16,'32_ms',green)]:
        ms=float(r[style])
        end=332+int(ms*8.15)
        d.rounded_rectangle((332,y+dy-9,end,y+dy+9),radius=4,fill=color)
        text(end+12,y+dy,f'{ms:.2f}',19,ink)
    saved=float(r['32_saved_pct'])
    text(1335,y,f'{-saved:+.1f}%',23,green if saved>0 else mid,'rm')
text(61,785,'密集 A4 使用 9 份教学样张。满载横条有 25,000 笔、500,000 个采样点。',22,mid)
text(61,829,'右列显示相对整层绘制的耗时变化。离屏读回包含像素传输，无法直接推算手机帧率或机器书写速度。',21,mid)
im.save('timings.png')
