"""Replay the Panache fixtures with WriterStudio 0.4.5, offline, at its defaults."""
from functools import lru_cache
from itertools import pairwise
from math import dist
from pathlib import Path

from writerstudio.project import load_project
from writerstudio.machine.gcode_gen import generate_from_document
from writerstudio.machine.gcode_parser import parse_gcode

SCALE = 148 / 640
PAGE_H = 540 * SCALE


def region(line):
    # There are three separate rows in these fixtures. The controller
    # coordinates are measured down from the upper edge of the sheet.
    y = line[0][1] / SCALE
    return 0 if y < 145 else 1 if y < 224 else 2


@lru_cache(maxsize=240)
def replay(stage, name, mode="H"):
    f = stage / f"{name}.{mode}.wsproj"
    document = load_project(f).document
    assert len(document.pages) == 1
    page = document.pages[0]
    assert abs(page.page.height - PAGE_H) < .0001
    assert page.page.width == 148
    job = generate_from_document(document)
    parsed = parse_gcode(job.lines)
    assert parsed.stroke_count == job.stroke_count
    paths = tuple(tuple(s.points) for s in parsed.strokes)
    assert paths
    for s in paths:
        assert all(0 <= x <= 148 and 0 <= y <= PAGE_H for x, y in s)
    return paths


def length(paths):
    return sum(dist(a, b) for path in paths for a, b in pairwise(path))


def rows(paths):
    return tuple(tuple(p for p in paths if region(p) == k) for k in range(3))
