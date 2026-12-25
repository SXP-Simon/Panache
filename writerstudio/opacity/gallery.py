"""Draw the exported alpha and the parsed pen-down paths, at the same scale per row."""
from PIL import Image,ImageDraw,ImageFont
from pathlib import Path
from report import replay,geometry,length
import sys
old,new=map(Path,sys.argv[1:3])
ink='#14334c'
label='#455f70'
dark='#973514'
green='#026859'
s=2
w,h=1520,1400
im=Image.new("RGB",(w*s,h*s),"#f3f6f6")
d=ImageDraw.Draw(im)
def xy(x,y):
    return (round(x*s),round(y*s))
def text(x,y,value,size=22,fg=ink,anchor="lm"):
    f=ImageFont.truetype('NotoSansCJK-Regular.ttc',size*s,index=2)
    assert d.textlength(value,font=f) < (w-60)*s
    d.text(xy(x,y),value,font=f,fill=fg,anchor=anchor)
def draw(row,label,filename,box,dx,dy,scale,col):
    a,b,r,t=box
    scale=scale*s
    if label==0:
        pic=Image.open(old/(row+'.png')).convert('RGBA').crop(box)
        pic=pic.resize((round(pic.width*scale),round(pic.height*scale)),Image.Resampling.LANCZOS)
        im.paste(pic,xy(dx,dy),pic)
    else:
        strokes=replay([None,old,new][label],filename)
        for path in strokes:
            line=[(dx*s+(x*5-a)*scale,dy*s+(y*5-b)*scale) for x,y in path]
            pw=round(.35*scale*5)
            d.line(line,fill=col,width=pw,joint='curve')
            for x,y in (line[0],line[-1]):
                q=pw/2
                d.ellipse([x-q,y-q,x+q,y+q],fill=col)
text(38,51,'淡字和深色插图放在一起，写字机会怎么走？',40)
text(40,110,'同一份 Panache 原稿，混合笔路，纸宽 148 mm。右侧两列为 WriterStudio 默认指令的回放，模拟 0.35 mm 圆笔。',22,label)
for j,(name,color) in enumerate([('原稿的透明墨迹',ink),('修正前的回放',dark),('修正后的回放',green)]):
    text(40+493*j,168,name,27,color)
text(40,228,'01    正文不透明度 22%    /    插图保留原色    /    关闭补偿',26)
text(40,785,'02    全稿不透明度 40%    /    下方 B 再调到 30%    /    充分补偿',26)
for j,color in enumerate([ink,dark,green]):
    dx=30+j*493
    for y,height in [(264,459),(821,457)]:
        d.rounded_rectangle([xy(dx,y),xy(dx+476,y+height)],radius=14*s,fill='white')
    name='flat-low'
    path=name+'.H.off.wsproj'
    draw(name,j,path,(46,137,444,465),dx+20,285,1.09,color)
    if j==0:
        note='正文最大 Alpha 值 56 / 255'
    else:
        root=(old,new)[j-1]
        groups=geometry(root,path)
        n=sum(k=='C' for k,line in groups['main'])
        note=f"正文中心线 {n} 条   ·   插图 {len(groups['detail'])} 条"
    text(dx+22,679,note,21,color)
    name='pair-40-255-30'
    path=name+'.H.full.wsproj'
    draw(name,j,path,(43,171,179,471),dx+14,832,1.40,color)
    for y,row,note in [(941,'main','上方原字'),(1171,'detail','下方调淡')]:
        text(dx+245,y-19,note,21,label)
        if j==0:
            note='102 / 255' if row=='main' else '31 / 255'
        else:
            lines=geometry((old,new)[j-1],path)[row]
            note=f"{sum(k=='E' for k,line in lines)} 条补线"
        text(dx+245,y+22,note,28,color)
text(40,1330,'回放显示机器优化后的路线。中心线和补线的条数从原工程读取。',22,label)
text(40,1367,'Alpha 值 0 表示完全透明，255 表示不透明。纸张洇墨与实体笔压需要试写。',21,label)
im.resize((w,h),Image.Resampling.LANCZOS).save("comparison.png",optimize=True)
