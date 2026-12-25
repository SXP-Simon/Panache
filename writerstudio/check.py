"""Offline verification with WriterStudio 0.4.5. No serial connection or device I/O."""
from pathlib import Path

from writerstudio.machine.gcode_gen import collect_strokes, generate_gcode
from writerstudio.machine.gcode_parser import parse_gcode
from writerstudio.project import load_project, project_from_data, project_to_data


def check(name):
    project = load_project(Path(__file__).with_name(name + ".wsproj"))
    doc = project.document
    assert (doc.page.width, doc.page.height) == (148, 210)
    strokes = collect_strokes(doc.objects)
    assert all(0 <= x <= 148 and 0 <= y <= 210 for s in strokes for x, y in s.points)
    reopened = project_from_data(project_to_data(project)).document
    assert [s.points for s in strokes] == [s.points for s in collect_strokes(reopened.objects)]
    project.machine_config.page_size = (doc.page.width, doc.page.height)
    run = generate_gcode(strokes, project.machine_config, document=doc)
    replay = parse_gcode(run.lines)
    assert replay.stroke_count == run.stroke_count > 0
    assert abs(replay.draw_length - run.draw_length) < 0.01
    print(name, len(strokes), run.stroke_count, round(run.draw_length, 1), round(run.travel_length, 1))


for sample in ("liguofu", "yunyan"):
    check(sample)
