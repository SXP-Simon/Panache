"""Inspect the original pen paths as displayed by the Flutter preview."""
import json
import math
from pathlib import Path

for path in sorted(Path(__file__).parent.glob("multi*.wsproj")):
    data = json.loads(path.read_bytes())
    pages = data["doc"]["pages"]
    stats = data["metadata"]["panache"]["pages"]
    assert len(pages) == len(stats) == 2
    for n, (sheet, meta) in enumerate(zip(pages, stats), 1):
        lines = [s["pts"] for obj in sheet["objects"] for s in obj["strokes"]]
        down = math.fsum(math.dist(a, b) for line in lines for a, b in zip(line, line[1:]))
        up = math.fsum(math.dist(a[-1], b[0]) for a, b in zip(lines, lines[1:]))
        assert meta["strokes"] == len(lines)
        assert abs(meta["pen_down_mm"] - down) < 0.001
        print(path.name, n, len(lines), round(down, 2), round(up, 2))
