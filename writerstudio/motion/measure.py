"""Compare rendered ink and the default, independently parsed WriterStudio paths."""
import csv
import math
import sys
from itertools import pairwise
from pathlib import Path
from PIL import Image
from writerstudio.project import load_project
from writerstudio.machine.gcode_gen import generate_from_document
from writerstudio.machine.gcode_parser import parse_gcode

SCALE = 148 / 840


def components(a, start, stop):
    points = {(i % 840, i // 840)
              for i, alpha in enumerate(a[840*start:840*stop]) if alpha}
    n = 0
    while points:
        n += 1
        queue = [points.pop()]
        for x, y in queue:
            for u in (x-1, x, x+1):
                for v in (y-1, y, y+1):
                    if (u, v) in points:
                        points.remove((u, v))
                        queue.append((u, v))
    return n


def read(root, name):
    alpha = Image.open(root / (name+'.png')).getchannel('A')
    assert alpha.size == (840, 460)
    a = alpha.tobytes()
    f = root / (name+'.H.wsproj')
    job = generate_from_document(load_project(f).document)
    parsed = parse_gcode(job.lines)
    assert parsed.stroke_count == job.stroke_count
    lengths = [0., 0., 0.]
    counts = [0, 0, 0]
    for stroke in parsed.strokes:
        line = stroke.points
        y = line[0][1] / SCALE
        row = 0 if y < 170 else 1 if y < 274 else 2
        counts[row] += 1
        lengths[row] += sum(math.dist(p,q) for p,q in pairwise(line))
    return a, [components(a,0,170), components(a,170,274), *counts,
               *(round(v,3) for v in lengths)]


def compare(old, new):
    fields = ['digit_parts','latin_parts','digit_strokes','latin_strokes','han_strokes',
              'digit_mm','latin_mm','han_mm']
    out = csv.writer(sys.stdout, lineterminator='\n')
    out.writerow(['font','size','fine','seed','thin','same_alpha','same_han','same_file']+
                 [kind+'_'+k for kind in ['before','after'] for k in fields])
    files = sorted(old.glob("*.png"))
    assert len(files) == 180
    for f in files:
        name = f.stem
        case = name.split('-')
        a, before = read(old, name)
        b, after = read(new, name)
        same = f.read_bytes() == (new/f.name).read_bytes()
        han = a[274*840:] == b[274*840:]
        path = name+'.H.wsproj'
        same_file = (old / path).read_bytes() == (new / path).read_bytes()
        if case[-1]=='0':
            assert same and same_file, name
        out.writerow(case+[int(same),int(han),int(same_file)]+before+after)


if __name__ == "__main__":
    compare(Path(sys.argv[1]),Path(sys.argv[2]))
