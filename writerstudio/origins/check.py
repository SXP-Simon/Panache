from writerstudio.project import load_project, project_to_data, project_from_data
from writerstudio.machine.gcode_gen import collect_strokes, generate_from_document
from writerstudio.machine.gcode_parser import parse_gcode
from PIL import Image, ImageDraw, ImageFont, ImageChops
from pathlib import Path
import json, sys

def read(path,i=0):
    project=load_project(Path(path))
    doc=project.document
    reload=project_from_data(project_to_data(project)).document
    assert len(doc.pages)==len(reload.pages)>0
    pg=doc.pages[i]
    s=collect_strokes(pg.objects)
    assert len(s)>0
    assert [st.points for st in s]==[st.points for st in collect_strokes(reload.pages[i].objects)]
    assert all(0<=x<=pg.page.width and 0<=y<=pg.page.height for st in s for x,y in st.points)
    run=generate_from_document(doc,page_index=i)
    back=parse_gcode(run.lines)
    assert run.stroke_count==back.stroke_count
    assert abs(back.draw_length-run.draw_length)<0.05
    return pg.page,s,run,back

def paint(coords,sz,mm,pen,supersample=3):
    m=supersample
    s=sz[0]/mm*m
    img=Image.new('L',(sz[0]*m,sz[1]*m),0)
    d=ImageDraw.Draw(img)
    w=max(1,round(pen*s))
    lo=(w-1)//2
    hi=w-1-lo
    for st in coords:
        ps=[(round(x*s-0.5),round(y*s-0.5)) for x,y in st]
        if len(ps)<2:continue
        d.line(ps,fill=255,width=w,joint='curve')
        for x,y in ps:
            d.ellipse([x-lo,y-lo,x+hi,y+hi],fill=255)
    return img.resize(sz,Image.Resampling.LANCZOS)

def black(im):
    return Image.composite(Image.new('RGB',im.size,'#203353'),Image.new('RGB',im.size,'white'),im)
def panel(rows,filename,width=405,title='',sub=''):
    cols=len(rows[0])
    gap=3
    head=92 if title else 0
    imgwidth=cols*width+gap*(cols-1)
    h=sum(49+round(width*row[0][1].height/row[0][1].width)+gap for row in rows)+head
    board=Image.new('RGB',(imgwidth,h),'#dce7e5')
    d=ImageDraw.Draw(board)
    font=lambda sz:ImageFont.truetype('/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc',sz)
    if title:
        d.rectangle([0,0,imgwidth,head-1],fill='#183b39')
        d.text((22,8),title,font=font(29),fill='#fff')
        d.text((22,51),sub,font=font(18),fill='#c2e6dc')
    y=head
    for row in rows:
        ht=round(width*row[0][1].height/row[0][1].width)
        for col,(label,im) in enumerate(row):
            x=col*(width+gap)
            d.rectangle([x,y,x+width-1,y+48],fill='#eff6f3')
            d.text((x+16,y+8),label,font=font(21),fill='#195049')
            board.paste(black(im).resize((width,ht),Image.Resampling.LANCZOS),(x,y+49))
        y+=49+ht+gap
    board.save(filename)
base = Path(__file__).resolve().parent.parent / "project"
for name in ("multi.wsproj", "multi-centerline.wsproj"):
    before = base / name
    after = Path(__file__).resolve().parent / name
    data = json.loads(after.read_bytes())
    for i, meta in enumerate(data["metadata"]["panache"]["pages"]):
        tags = meta.pop("stroke_kinds")
        page, paths, run, back = read(after, i)
        before_run = read(before, i)[2]
        assert run.lines == before_run.lines
        assert len(paths) == len(tags) == meta["strokes"]
        print(name, i+1, len(tags), run.stroke_count, "machine lines identical")
        if i > 0 or "centerline" in name:
            continue
        def layer(kinds):
            lines = [[(x-11, 210-y-14) for x, y in path.points]
                     for k, path in zip(tags, paths) if k in kinds]
            return paint(lines, (1080, 1500), 108, 0.35)
        rows = [[(f"{name}  ·  {sum(tags.count(k) for k in keys)} 笔", layer(keys))
                  for keys, name in [("CEN", "完整纸面"), ("N", "原生走线"), ("C", "字形中心线"), ("E", "粗笔画补线")]]]
        panel(rows, "recheck.png", 410, "同一份工程的笔路来自哪里", "A5 实验记录 · 0.35 mm 圆笔模拟 · 轻补 · 分离各层，保留每一笔在纸上的位置")
    assert data == json.loads(before.read_bytes())
