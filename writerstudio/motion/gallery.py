"""Actual Panache alpha and WriterStudio offline replay for thinned script motion."""
from pathlib import Path
import sys
from PIL import Image, ImageDraw, ImageFont
from report import replay, rows, length

def parts(a, top, bottom, threshold):
    cells={(x,y) for y in range(top,bottom) for x in range(640) if a[x,y]>=threshold}
    count=0
    while cells:
        todo=[cells.pop()]
        count+=1
        for x,y in todo:
            for u in (x-1,x,x+1):
                for v in (y-1,y,y+1):
                    if (u,v) in cells:
                        cells.remove((u,v))
                        todo.append((u,v))
    return count

def draw(before,after):
    page=Image.new("RGB",(3100,2410),"#f1f4f3")
    d=ImageDraw.Draw(page)
    dark='#16374c'
    red='#a73e2a'
    green='#076657'
    def label(x,y,text,size=22,color=dark):
        f=ImageFont.truetype("NotoSansCJK-Regular.ttc",size*2,index=2)
        d.text((x*2,y*2),text,font=f,fill=color,anchor='lm')
    label(42,52,'调细后，一个字里的笔画怎么一起移动？',39)
    label(45,108,'Handlee   ·   46 px   ·   原稿宽 148 mm   ·   混合笔路   ·   补偿关闭',23)
    for j,title in enumerate(['原始透明页','透明度 ≥ 26 / 255','WriterStudio 默认回放']):
        label(45+501*j,168,title,26)
    for k,(stage,name,caption,color) in enumerate([
        (before,'split-true-off','英数未单独调细',dark),
        (before,'split-true-both1','各调细 1 px    /    原先各块独立扰动',red),
        (after,'split-true-both1','各调细 1 px    /    同字共用位移、转角和旋转中心',green),
    ]):
        top=216+309*k
        label(44,top,caption,23,color)
        a=Image.open(stage/(name+'.png')).getchannel('A').load()
        for j in range(3):
            x=35+501*j; y=top+26
            d.rounded_rectangle((x*2,y*2,x*2+951,y*2+501),radius=18,fill='white')
            ox=2*x+74;oy=2*y+12
            if j<2:
                threshold=1 if not j else 26
                for u in range(65,338):
                    for v in range(78,218):
                        q=a[u,v] if j==0 else (255 if a[u,v]>=threshold else 0)
                        if not q:continue
                        shade=tuple(255-(255-c)*q//255 for c in (14,58,67))
                        xx=ox+(u-65)*3;yy=oy+(v-78)*3
                        d.rectangle((xx,yy,xx+2,yy+2),fill=shade)
                info=f'数字 {parts(a,0,145,threshold)} 块    ·    英文 {parts(a,145,224,threshold)} 块'
            else:
                num,latin,_=rows(replay(stage,name))
                for line in (*num,*latin):
                    pts=[(ox+(u*640/148-65)*3,oy+(v*640/148-78)*3) for u,v in line]
                    d.line(pts,width=5,fill=green,joint='curve')
                info=f'数字 {length(num):.2f} mm    ·    英文 {length(latin):.2f} mm'
            label(x+28,y+227,info,21,color)
    label(43,1145,'连通块按八邻域计数，用于定位断笔。相邻字相接也可能减少块数，请同时核对字形。',21)
    label(43,1182,'回放取自 WriterStudio 0.4.5 内存中解析的指令。使用 0.35 mm 圆笔模拟，未连接设备。',20)
    page.resize((1550,1205),Image.Resampling.LANCZOS).save("motion.png")

if __name__=='__main__':
    draw(Path(sys.argv[1]),Path(sys.argv[2]))
