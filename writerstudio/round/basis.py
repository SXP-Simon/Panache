"""Check all stored junction coordinates against the renderer's pixel-space basis."""
import json
from math import ceil, cos, floor, hypot, pi, sin, sqrt
from pathlib import Path


def q(x):
    # All fixture coordinates are positive. Match Rust's ties-away rounding.
    return floor(x * 10_000 + .5) / 10_000


def fill(basis, pen=.35):
    (x, y), (u, v), (p, t) = basis
    a, b, c, d = u - x, v - y, p - x, t - y
    radius = (hypot(a+d, b-c) + hypot(a-d, b+c)) / 2
    outer = max(radius - .48 * pen, min(.38 * pen, .75 * radius))
    rings = ceil(outer / (.82 * pen))
    steps = max(16, ceil(pi * sqrt(outer / .02)))
    points = [[q(x), q(y)]]
    for i in range(1, rings+1):
        factor = (outer / radius) * (i / rings)
        for j in range(steps+1):
            angle = 2 * pi * j / steps
            points.append([
                q(x + factor * (a * cos(angle) + c * sin(angle))),
                q(y + factor * (b * cos(angle) + d * sin(angle))),
            ])
    return points, radius, rings


def check(row):
    name, end, w, h, paper, *xy = row
    scale = paper / w
    height = q(h * scale)
    raw = [[(x+.5)*scale, height - (y+.5)*scale] for x,y in zip(xy[::2], xy[1::2])]
    rounded = [[q(x), q(y)] for x,y in raw]
    result = []
    for stage, basis in [("before", rounded), ("after", raw)]:
        calculated, radius, rings = fill(basis)
        f = Path(stage) / f"{name}.H.wsproj"
        strokes = json.loads(f.read_bytes())["doc"]["objects"][0]["strokes"]
        contact = next(s["pts"] for s in strokes if len(s["pts"]) == len(calculated)
                       and s["pts"][0] == calculated[0])
        assert calculated == contact, (name, end, stage)
        result.append(f"{radius:.8f} mm / {rings} rings / {len(contact)} points")
    print(f"{name:<14} {'right' if end else 'left ':5}  " + "  ->  ".join(result))


records = Path("basis.jsonl").read_text(encoding="utf-8").splitlines()
assert len(records) == 10
for line in records:
    check(json.loads(line))
