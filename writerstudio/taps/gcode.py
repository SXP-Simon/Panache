
from writerstudio.machine.gcode_gen import generate_gcode, GCodeConfig, Stroke, native_mod
from writerstudio.machine.gcode_parser import parse_gcode
cfg=GCodeConfig(page_size=(10.0,10.0))
print("native",native_mod.is_available(),"decimals",cfg.decimals,"simplify",cfg.simplify_mm)
for n in [1,16]:
    for x0,x in [(5.,5.),(5.,5.0001),(5.,5.0004),(5.,5.0005),(5.,5.0006),(5.,5.001),(5.,5.0011),(5.0015,5.0025),(5.0025,5.0035)]:
        job=generate_gcode([Stroke([(x0,1.+i/2),(x,1.+i/2)]) for i in range(n)], cfg, optimize=False)
        parsed=parse_gcode(job.lines)
        print(n,x0,x,'draw',round(parsed.draw_length,6),'strokes',len(parsed.strokes),'distinct',sum(len(set(p.points))>1 for p in parsed.strokes),'XY',[v for v in job.lines if 'X' in v and 'Y' in v][1:3] if n==1 else '-')
