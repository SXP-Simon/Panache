"""Sample short source centerlines against the real default replay geometry. No files written."""
from collections import defaultdict
from itertools import pairwise
import json
import math
from pathlib import Path
import sys
sys.dont_write_bytecode = True
root = Path(__file__).resolve().parent
lab = root.parent
import importlib.util
spec = importlib.util.spec_from_file_location("ws", Path(sys.argv[1]))
ws = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ws)
validate = ws.validate
from writerstudio.project import load_project
from writerstudio.machine.gcode_gen import collect_strokes, generate_from_document
from writerstudio.machine.config import GCodeConfig
from writerstudio.machine.gcode_parser import parse_gcode


def samples(points):
    for a, b in pairwise(points):
        n = max(1, math.ceil(math.dist(a, b) / .025))
        for i in range(n):
            t = i / n
            yield (a[0] + (b[0] - a[0])*t, a[1] + (b[1] - a[1])*t)
    yield points[-1]


def distance(p, a, b):
    u, v = b[0]-a[0], b[1]-a[1]
    n = u*u + v*v
    t = max(0, min(1, ((p[0]-a[0])*u + (p[1]-a[1])*v) / n)) if n else 0
    return math.dist(p, (a[0]+u*t, a[1]+v*t))


def misses(short, replay, tol):
    grid = defaultdict(list)
    for stroke in replay.strokes:
        for a, b in pairwise(stroke.points):
            for x in range(math.floor(min(a[0], b[0])-tol), math.floor(max(a[0], b[0])+tol)+1):
                for y in range(math.floor(min(a[1], b[1])-tol), math.floor(max(a[1], b[1])+tol)+1):
                    grid[x,y].append((a,b))

    def inside(p):
        return any(distance(p, a, b) <= tol for a, b in grid[math.floor(p[0]), math.floor(p[1])])

    flags = [[inside(p) for p in s] for s in short]
    return sum(not all(f) for f in flags), sum(not any(f) for f in flags)


def report():
    print("project page count small(<=0.2) optimize simplify "
          "partial/entirely outside: [0.002] [0.05] [0.175]mm")
    totals = {0: [0]*9, .25: [0]*9}
    for stem in ("hybrid/both", "hybrid/light", "hybrid/full", "origins/multi",
                 "origins/multi-centerline", "verify/whole", "route/a-5-full", "route/b-5-off"):
        path = lab / f"{stem}.wsproj"
        validate(json.loads(path.read_bytes()))
        doc = load_project(path).document
        for i, pg in enumerate(doc.pages):
            paths = collect_strokes(pg.objects)
            tiny = [[(x, pg.page.height-y) for x, y in samples(s.points)]
                    for s in paths if s.length() <= .2+1e-10]
            for opt, simplify in [(False, 0), (True, 0), (True, .25)]:
                job = generate_from_document(doc, GCodeConfig(simplify_mm=simplify), optimize=opt, page_index=i)
                replay = parse_gcode(job.lines)
                counts = [misses(tiny, replay, tol) for tol in (.002, .05, .175)]
                if not opt:
                    assert counts[0] == (0, 0)
                    continue
                row = [1, len(paths), len(tiny)] + [value for pair in counts for value in pair]
                totals[simplify] = [prev+n for prev, n in zip(totals[simplify], row)]
                print(f"{stem:30} {i+1} {len(paths):4} {len(tiny):3} {int(opt)} {simplify:4.2f} "
                      + " ".join(f"{partial:3}/{total:2}" for partial, total in counts), flush=True)


    for tol, row in totals.items():
        print(f"simplify={tol}, pages={row[0]}, all={row[1]}, small={row[2]}, misses={row[3:]}")

if __name__ == "__main__":
    report()
