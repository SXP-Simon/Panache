"""Compare only the exported coordinates and the independently parsed, pen-down movement."""
from itertools import pairwise
from pathlib import Path
from writerstudio.project import load_project
from writerstudio.machine.gcode_gen import generate_from_document
from writerstudio.machine.gcode_parser import parse_gcode
import math
import sys
from check import dist


def read(path):
    job = generate_from_document(load_project(path).document)
    parsed = parse_gcode(job.lines)
    assert job.stroke_count == parsed.stroke_count
    rings, wires = [], []
    for s in parsed.strokes:
        (rings if s.points[0] == s.points[-1] else wires).append(s.points)
    return parsed, rings, wires


def gaps(rings, wires):
    return [min(dist(p, a, b) for r in rings for a, b in pairwise(r))
            for s in wires for p in (s[0], s[-1])]


def measure(stage):
    errors, turns = [], []
    strokes = points = commands = n = 0
    length = 0.
    for f in sorted(Path(stage).glob("*.H.wsproj")):
        z, rings, wires = read(f)
        if f.name.startswith(("closed", "mixed")):
            continue
        assert len(rings) == (1 if f.name.startswith("origin") else 3), f
        ct = gaps(rings, wires)
        errors.extend([min(ct)] if f.name.startswith("origin") else ct)
        n += len(rings)
        strokes += z.stroke_count
        points += z.point_count
        commands += z.command_count
        length += z.draw_length
        for ring in rings:
            v = [math.atan2(b[1]-a[1], b[0]-a[0]) for a, b in pairwise(ring) if a != b]
            turns.extend(abs(math.degrees((x-y+math.pi)%(2*math.pi)-math.pi))
                         for x, y in pairwise([v[-1]]+v))
    print(f"{stage}: {n} rings, {sum(g <= .0001 for g in errors)}/{len(errors)} contacts, "
          f"max distance {max(errors):.4f} mm, {strokes} pen-downs, {points} points, "
          f"{commands} commands, length {length:.3f} mm, max turn {max(turns):.2f}, "
          f"above 80 degrees {sum(a > 80 for a in turns)}")


if __name__ == '__main__':
    for name in sys.argv[1:]:
        measure(name)
