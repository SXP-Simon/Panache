import json
from pathlib import Path

from writerstudio.machine.gcode_gen import generate_from_document
from writerstudio.project import load_project

root = Path(__file__).parent
both = root / "both.wsproj"
selected = root / "second.wsproj"
multi = json.loads(both.read_bytes())
one = json.loads(selected.read_bytes())
assert one["doc"]["objects"] == multi["doc"]["pages"][1]["objects"]
assert one["metadata"]["panache"]["pages"][0] == multi["metadata"]["panache"]["pages"][1]
a = generate_from_document(load_project(both).document, page_index=1)
b = generate_from_document(load_project(selected).document, page_index=0)
assert a.lines == b.lines
print(a.stroke_count, round(a.draw_length, 1), round(a.travel_length, 1))
