from collections import Counter
from pathlib import Path

from writerstudio.machine.gcode_gen import collect_strokes, generate_from_document
from writerstudio.machine.gcode_parser import parse_gcode
from writerstudio.project import load_project


def paths(lines):
    return Counter(tuple(line.points) for line in lines)


def compare(path):
    doc = load_project(path).document
    run = generate_from_document(doc)
    replay = parse_gcode(run.lines)
    return paths(collect_strokes(doc.objects)), paths(replay.strokes), run.travel_length


root = Path(__file__).parent
for item in sorted(root.glob("*-5-*.wsproj")):
    old = compare(root.parent / "weight" / item.name.replace("-5-", "-4-"))
    new = compare(item)
    assert old[:2] == new[:2]
    assert new[2] < old[2]
    print(item.name, round(old[2], 1), round(new[2], 1))
