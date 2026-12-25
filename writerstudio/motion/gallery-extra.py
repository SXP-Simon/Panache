"""Small fonts and boundary examples from WriterStudio's default offline replay."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont
from writerstudio.project import load_project
from writerstudio.machine.gcode_gen import generate_from_document
from writerstudio.machine.gcode_parser import parse_gcode

samples = [
 ('Handlee',46,'true',23,1),
 ('Kalam',30,'true',912,1),
 ('PatrickHand',59,'false',23,1),
 ('IndieFlower',30,'false',23,1),
 ('ShadowsIntoLight',30,'false',912,1),
 ('Kalam',46,'false',23,2),
]
def compare():
    ink = '#143451'
    gray = '#4a6276'
    orange = '#9e3e25'
    teal = '#086959'
    s=2
    w=1550
    dy=284
    h=286+len(samples)*dy
    im=Image.new("RGB",(w*s,h*s),'#f1f5f4')
    d=ImageDraw.Draw(im)
    def text(x,y,label,size=23,color=ink):
        d.text((x*s,y*s),label,font=ImageFont.truetype('NotoSansCJK-Regular.ttc',s*size,index=2),anchor="lm",fill=color)
    text(43,55,"五种字体的数字和英文",40)
    text(45,112,"同一稿件的 WriterStudio 默认回放，模拟 0.35 mm 圆笔。每组三列等比例，裁去行间空白。",23,gray)
    for j,(title,color) in enumerate([('未单独调细',ink),('调细后  ·  碎片独立扰动',orange),('调细后  ·  同字共用扰动',teal)]):
        text(45+j*504,171,title,25,color)
    for i,(font,size,fine,seed,thin) in enumerate(samples):
        prefix=f'{font}-{size}-{fine}-{seed}'
        top=215+dy*i
        text(45,top+15,f"{font}    /    {size} px    /    调细 {thin} px    /    微调{'开启' if fine=='true' else '关闭'}    /    种子 {seed}",21)
        views=[]
        for root,t in [('original',0),('original',thin),('pivot',thin)]:
            f=Path(root)/(prefix+'-'+str(t)+'.H.wsproj')
            strokes=parse_gcode(generate_from_document(load_project(f).document).lines).strokes
            views.append([[line.points for line in strokes if lo <= line.points[0][1]*840/148 < hi]
                          for lo,hi in [(0,170),(170,274)]])
        xx=[a for view in views for row in view for pts in row for a,b in pts]
        yy=[[b for view in views for pts in view[k] for a,b in pts] for k in range(2)]
        scale=min(430/(max(xx)-min(xx)),*[65/(max(z)-min(z)) for z in yy])
        for j,col in enumerate([ink,orange,teal]):
            x=36+j*504
            y=top+42
            d.rounded_rectangle((x*s,y*s,(x+477)*s,(y+222)*s),radius=15*s,fill='white')
            for k,row in enumerate(views[j]):
                mid=(max(yy[k])+min(yy[k]))*.5
                for pts in row:
                    line=[((x+24+(a-min(xx))*scale)*s, (y+51+k*82+(b-mid)*scale)*s) for a,b in pts]
                    width=round(.35*scale*s)
                    d.line(line,width=width,fill=col,joint='curve')
                    for end in (line[0], line[-1]):
                        d.ellipse((end[0]-width/2,end[1]-width/2,end[0]+width/2,end[1]+width/2),fill=col)
            text(x+26,y+197,f"前两行    {sum(map(len,views[j]))} 笔",18,col)
    text(45,h-34,"读数是这两行的落笔次数。字母粘连或交叉也会改变笔数，应对照字形判断。没有连接实体设备。",21,gray)
    im.resize((w,h), Image.Resampling.LANCZOS).save("fonts.png")

if __name__=='__main__':
    compare()
