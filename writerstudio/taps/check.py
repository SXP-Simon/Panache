
"""Offline WriterStudio reader/generator/parser. No serial API or G-code files."""
from pathlib import Path
import sys,math
from writerstudio.machine.gcode_gen import generate_from_document, collect_strokes, native_mod
from writerstudio.machine.gcode_parser import parse_gcode
from writerstudio.project import load_project
from PIL import Image
print("native acceleration",native_mod.is_available())
failed=[]
for folder in sys.argv[1:]:
    for png in sorted(Path(folder).glob("page*.png")):
        path=png.with_suffix(".wsproj")
        if Path(folder).name == "before": path=path.with_suffix(".wsproj.json")
        if not path.exists():
            print(path,"export failed")
            if "before" not in folder: failed.append((path,"export failed"))
            continue
        im=Image.open(png).getchannel("A")
        doc=load_project(path).document
        p=doc.active_page
        scale=p.page.width/im.width
        src=collect_strokes(p.objects)
        def replay(opt):
            job=generate_from_document(doc,optimize=opt)
            parsed=parse_gcode(job.lines)
            return job,parsed
        job,parsed=replay(False)
        opt,full=replay(True)
        # Probe only subpixel taps. Longer table borders are not test markers.
        taps=[]; empty=0; vanished=0
        def cell(x,y):return (math.floor(x/scale),math.floor(y/scale))
        for s in src:
            pts=s.points
            x,y=pts[0]
            pts=[(u,p.page.height-v) for u,v in pts]
            if max(max(abs(u-x),abs(v-(p.page.height-y))) for u,v in pts) < 0.51*scale:
                pixels={cell(*pt) for pt in pts}
                gpts={(float(f"{u:.3f}"),float(f"{v:.3f}")) for u,v in pts}
                gpix={cell(*pt) for pt in gpts}
                if len(gpts)<2:vanished+=1
                if any(im.getpixel(pt)==0 for pt in pixels|gpix):
                    empty+=1
                taps.append((pts,gpts))
        print(path, f"project={len(src)} directG={parsed.stroke_count} optimizedG={full.stroke_count} taps={len(taps)} collapsed={vanished} blank={empty}")
        if "before" not in folder:
            if empty or vanished or len(src)!=parsed.stroke_count:failed.append((path,empty,vanished,len(src)-parsed.stroke_count))
            assert im.tobytes()==Image.open(Path("before")/png.name).getchannel("A").tobytes()
        im.close()
if failed:raise AssertionError(failed)
