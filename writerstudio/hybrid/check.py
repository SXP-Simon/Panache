"""Run in the WriterStudio 0.4.5 environment. No ports or devices are used."""
from collections import Counter
import json
from pathlib import Path

from writerstudio.core.geometry import rdp_simplify
from writerstudio.machine.gcode_gen import collect_strokes, generate_from_document
from writerstudio.machine.gcode_parser import parse_gcode
from writerstudio.project import load_project, project_from_data, project_to_data

root = Path(__file__).parent
selected = load_project(root / "second.wsproj").document
for filename in ("both.wsproj", "light.wsproj", "full.wsproj"):
    path = root / filename
    doc = load_project(path).document
    restored = project_from_data(project_to_data(load_project(path))).document
    stats = json.loads(path.read_bytes())["metadata"]["panache"]["pages"]
    assert len(doc.pages) == len(restored.pages) == len(stats) == 2
    for i, page in enumerate(doc.pages):
        points = [s.points for s in collect_strokes(page.objects)]
        assert points == [s.points for s in collect_strokes(restored.pages[i].objects)]
        assert len(points) == stats[i]["strokes"]
        assert stats[i]["native_strokes"] == [156, 37][i]
        assert all(0 <= x <= 148 and 0 <= y <= 210 for p in points for x, y in p)
        job = generate_from_document(doc, page_index=i)
        replay = parse_gcode(job.lines)
        assert replay.stroke_count == job.stroke_count
        assert abs(replay.draw_length - job.draw_length) < 0.05
        print(filename, i + 1, len(points), job.stroke_count, round(job.draw_length, 1))
        if filename != "both.wsproj":
            continue
        if i == 1:
            assert job.lines == generate_from_document(selected).lines
        # Count shared vertices across separate paths, ignoring repeats within a path.
        def contacts(lines):
            return Counter(v for line in lines for v in {tuple(p) for p in line})

        before = contacts(points)
        for tolerance in (0.03, 0.08, 0.25):
            after = contacts(rdp_simplify(p, tolerance) for p in points)
            lost = sum(n > 1 and after[v] < n for v, n in before.items())
            print(f"  {tolerance} mm, reduced multiplicity at {lost} shared vertices")
