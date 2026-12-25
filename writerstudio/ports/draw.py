"""Draw the default WriterStudio movement at a fixed scale. Run inside ports/."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont
from replay import gaps, read

S = 2
dark = '#172f3e'
green = '#07796b'
red = '#b0452b'
mid = '#506670'
paper = '#f5f3ed'
im = Image.new('RGB',(1480*S,1060*S),paper)
draw = ImageDraw.Draw(im)

def label(x,y,msg,size=21,color=dark):
    font = ImageFont.truetype('NotoSansCJK-Regular.ttc',size*S,index=2)
    draw.text((x*S,y*S),msg,anchor='lm',fill=color,font=font)

def card(x,y,w,h,c):
    draw.rounded_rectangle((x*S,y*S,(x+w)*S,(y+h)*S),radius=15*S,fill=c)

def disk(x,y,r,color):
    draw.ellipse(((x-r)*S,(y-r)*S,(x+r)*S,(y+r)*S),fill=color)

def view(x, y, rings, wires, ink):
    scale = 135 if ink else 145
    def coord(p):
        return (x+(p[0]-31.17)*scale, y+(p[1]-37.38)*scale)
    for group, color in [(wires,red),(rings,green)]:
        for line in group:
            pts=[coord(p) for p in line]
            if group is wires:
                # Clip at the viewport edge by interpolating the one crossing.
                x0=x-184
                i=next(i for i,p in enumerate(pts) if p[0]>=x0)
                a,b=pts[i-1:i+1]
                y0=a[1]+(x0-a[0])*(b[1]-a[1])/(b[0]-a[0])
                pts=[(x0,y0)]+pts[i:]
            width=round(.35*scale*S) if ink else 3*S
            draw.line([(x0*S,y0*S) for x0,y0 in pts], fill=dark if ink else color,
                      width=width,joint='curve')
            if ink:
                for (x0,y0) in pts:
                    disk(x0,y0,width/(2*S),dark)
            elif group is rings:
                for x0,y0 in pts:
                    disk(x0,y0,3.15,color)
    if not ink:
        x0,y0=coord(wires[0][-1])
        disk(x0,y0,8.5,'white')
        disk(x0,y0,6,red)

label(56,62,'写字机上的空心端子',40)
label(57,119,'同一条引线  ·  上排放大看端点与采样位置，下排按设定笔宽模拟落墨',24,mid)
label(1070,63,'WriterStudio  0.4.5',25,mid)
label(1070,109,'离线回放    /    混合    /    关闭补线',20,mid)
for k,(stage,title,desc) in enumerate([
    ('before','01    像素取整','圆周出现直角，引线伸进圆内'),
    ('raw','02    保留小数','圆弧平滑，端点仍偏离圆周'),
    ('after','03    固定交点','沿手绘圆弧走到导线末端')]):
    x=48+468*k
    z,rings,wires=read(Path(stage)/'origin-46-23.H.wsproj')
    delta=min(gaps(rings,wires))
    card(x,167,446,775,'#ffffff')
    label(x+28,215,title,26,green if k==2 else dark)
    label(x+28,258,desc,21,mid)
    view(x+223,431,rings,wires,False)
    label(x+37,610,f'端点偏差   {delta:.3f} mm',23,green if k==2 else red)
    view(x+223,785,rings,wires,True)
label(54,983,'●  引线末端',21,red)
label(221,983,'●  圆周采样',21,green)
label(392,983,'端点偏差是线头到圆周的最短距离。墨水盖住偏差时，仍可从路径判断机器会走到哪里。',20,mid)
label(54,1025,'0.35 mm 圆笔模拟   /   局部放大   /   未连接设备',19,mid)
im.resize((1480,1060),Image.Resampling.LANCZOS).save('comparison.png')
