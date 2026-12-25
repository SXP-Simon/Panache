"""Read saved transparent pages and WriterStudio documents offline, no motion APIs."""
import json
import math
from pathlib import Path
import sys
from PIL import Image
from writerstudio.project import load_project
from writerstudio.machine.gcode_gen import collect_strokes, generate_from_document, native_mod
from writerstudio.machine.gcode_parser import parse_gcode

def analyze(folder,n):
    src=folder/f'case{n}.png'
    ws=src.with_suffix('.wsproj')
    doc=load_project(ws).document
    pg=doc.active_page
    native=json.loads(ws.read_text())['metadata']['panache']['pages'][0]['native_strokes']
    im=Image.open(src).getchannel('A')
    scale=pg.page.width/im.width
    strokes=collect_strokes(pg.objects)
    def mapping(x,y):
        return (math.floor(x/scale),math.floor((pg.page.height-y)/scale))
    pixels={mapping(x,y) for s in strokes for x,y in s.points}
    # Alpha 60 avoids counting anti-aliasing fringes as independent components.
    ink={(i%im.width,i//im.width) for i,a in enumerate(im.getdata()) if a>=60}
    found=[]
    while ink:
        comp={ink.pop()}
        stack=list(comp)
        while stack:
            x,y=stack.pop()
            for u in range(x-1,x+2):
                for v in range(y-1,y+2):
                    if (u,v) in ink:
                        ink.remove((u,v))
                        comp.add((u,v))
                        stack.append((u,v))
        if comp.isdisjoint(pixels):
            # These three test images each have isolated, single-pixel terminals.
            # The controls also check both endpoints and the wire.
            found.append((min(comp),max(comp),len(comp)))
    direct,opt=[parse_gcode(generate_from_document(doc,optimize=flag).lines).stroke_count for flag in (False,True)]
    print(f'{src} native={native} total={len(strokes)} direct={direct} optimized={opt} missing={sorted(found)}')
    assert direct==len(strokes)
    assert src.read_bytes()==(Path('before')/src.name).read_bytes()
    if n>=3:
        assert ws.read_bytes()==(Path('before')/ws.name).read_bytes()
    assert not found
    assert len(strokes)==[3,2,3,3,3][n]
    if n<3:
        assert native == (0 if folder.name == 'before' else 1)

print('WriterStudio native acceleration',native_mod.is_available())
for arg in sys.argv[1:]:
    for i in range(5): analyze(Path(arg),i)
