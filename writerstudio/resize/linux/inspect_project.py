"""Read the two-page A5 fixture offline using only the Python standard library."""

from collections import Counter
import json
import math
from pathlib import Path
import sys


def check(condition, message):
    if not condition:
        raise ValueError(message)


def inspect(project):
    check(project["format"] == "writerstudio-project" and project["version"] == 1,
          "Expected a WriterStudio v1 project")
    pages = project["doc"]["pages"]
    meta = project["metadata"]["panache"]
    check(len(pages) == len(meta["pages"]) == 2, "Expected two pages")
    check((meta["mode"], meta["compensation"], meta["pen_mm"]) ==
          ("hybrid", "light", 0.35), "Unexpected plotter settings")
    print("Page  Native  Center  Extra  Strokes  Points  Pen-down/mm  Pen-up/mm")
    for index, (page, stats) in enumerate(zip(pages, meta["pages"]), start=1):
        check(stats["page"] == index, "Page number mismatch")
        check(page["page"] == {"height": 210, "width": 148, "margin": 0},
              "Expected A5 dimensions")
        lines = []
        for obj in page["objects"]:
            check(obj["source"] == {"kind": "static", "data": {}},
                  "Expected static strokes")
            for stroke in obj["strokes"]:
                points = stroke["pts"]
                check(not stroke["closed"] and len(points) >= 2, "Invalid path")
                check(all(0 <= x <= 148 and 0 <= y <= 210 for x, y in points),
                      "Point outside the paper")
                lines.append(points)
        count = Counter(stats["stroke_kinds"])
        check(set(count) == set("NCE"), "Missing or unrecognized stroke kind")
        check(len(lines) == stats["strokes"] == sum(count.values()),
              "Stroke count mismatch")
        check(count["N"] == stats["native_strokes"] and
              count["E"] == stats["extra_strokes"], "Origin count mismatch")
        down = math.fsum(math.dist(a, b) for line in lines
                         for a, b in zip(line, line[1:]))
        up = math.fsum(math.dist(a[-1], b[0]) for a, b in zip(lines, lines[1:]))
        check(abs(stats["pen_down_mm"] - down) < 0.001, "Pen-down length mismatch")
        points = sum(map(len, lines))
        print(f'{index:4}  {count["N"]:6}  {count["C"]:6}  {count["E"]:5}'
              f'  {len(lines):7}  {points:6}  {down:11.2f}  {up:9.2f}')


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("Usage: python3 inspect_project.py results/Panache.wsproj")
    inspect(json.loads(Path(sys.argv[1]).read_bytes()))
