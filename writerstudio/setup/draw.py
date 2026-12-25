"""Plot the four real start ordinates from probe.py. The plot uses output +Y down."""
import re
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

metrics = Path("results.txt").read_text()
rows = [line for line in metrics.splitlines() if line.startswith("page ") and " canvas " in line]
assert len(rows) == 4
data = [[float(b) for a,b in re.findall(r"(?:first|last)=\(([-\d.]+), ([-\d.]+)\)",r)] for r in rows]
assert data==[[20,50],[20,100],[-25,5],[-75,5]]
im = Image.new("RGB",(1460,838),"#f6f9f8")
draw = ImageDraw.Draw(im)
def text(x,y,msg,size=25,color="#143b40",anchor="lm"):
    f=ImageFont.truetype("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",size,index=2)
    draw.text((x,y),msg,fill=color,font=f,anchor=anchor)
draw.rectangle((0,0,1460,112), fill="#113b38")
text(36,34,"同一处落笔，为什么换一页会偏得更远？",34,"white")
text(36,82,"WriterStudio 0.4.5 离线计算  ·  两页原始首点均为 (10, 190) mm  ·  仅比较输出 Y 方向",21,"#d0eee0")
text(445,162,"不使用旧标记",28,anchor="mm")
text(1090,162,"沿用旧手动标记  (12, 5)",28,anchor="mm")
def y(v):return 430+v*2.4
draw.rectangle((125,y(-90),1416,y(0)),fill="#f8e6e0")
draw.rectangle((125,y(0),1416,y(116)),fill="white")
for v in (-75,-50,-25,0,25,50,75,100):
    draw.line((125,y(v),1416,y(v)),fill="#bfddd6" if v else "#557c71",width=1 if v else 3)
    text(104,y(v),f"{v}",21,anchor="rm")
draw.line((768,y(-90),768,y(116)),fill="#bcd0cf",width=2)
text(148,241,"纸外",21,"#a9462f")
text(148,468,"纸内",21)
text(105,188,"Y / mm",20,anchor="rm")
for j,(first,last) in enumerate(data):
    x=278+j*321
    color="#a73f29" if first<0 else "#09695e"
    draw.line((x,y(first),x,y(last)),fill=color,width=5)
    draw.ellipse((x-9,y(first)-9,x+9,y(first)+9),fill=color)
    text(x+18,y(first),f"首点 {first:g}",25,color)
    draw.line((x-9,y(last),x+9,y(last)),width=4,fill="#4c6466")
    text(x+18,y(last)+7,f"终点 {last:g}",20,"#4c6466")
    text(x+38,744,"第 1 页" if j%2==0 else "第 2 页",23,anchor="mm")
text(38,799,"工程版面检查均通过。普通手动标记对齐的是内容外框，打开新工程后请复核旧标记和实际可达范围。",22)
im.save("marker.png")
