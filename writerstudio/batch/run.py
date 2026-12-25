#!/usr/bin/env python3
"""Repeat this gallery in a temporary Flutter test project, with no web or device I/O."""

import argparse
from collections import defaultdict
import csv
from itertools import permutations
import json
import math
import os
from pathlib import Path
import platform
import random
import shutil
from statistics import median
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent


def fixture(directory, name, width, height, pen, strokes, kinds):
    length = sum(math.dist(a, b) for line in strokes for a, b in zip(line, line[1:]))
    obj = dict(name="Panache", source=dict(kind="static", data={}),
               transform=[1, 0, 0, 1, 0, 0], visible=True, locked=False,
               strokes=[dict(pts=line, closed=False) for line in strokes])
    stats = dict(page=1, strokes=len(strokes), stroke_kinds=kinds,
                 native_strokes=kinds.count("N"), extra_strokes=kinds.count("E"),
                 pen_down_mm=length)
    meta = dict(mode="hybrid", compensation="light", pen_mm=pen, pages=[stats])
    content = dict(format="writerstudio-project", version=1, metadata=dict(panache=meta),
                   doc=dict(page=dict(width=width, height=height, margin=0), objects=[obj]))
    path = directory / f"{name}.wsproj"
    with path.open("w", encoding="utf-8") as f:
        json.dump(content, f, separators=(",", ":"))
    return dict(name=name, width=width, height=height, pen=pen, paths=len(strokes),
                points=sum(map(len, strokes)), size=path.stat().st_size)


def inputs(directory):
    lesson = json.loads((HERE / "lesson.wsproj").read_text(encoding="utf-8"))
    original = lesson["doc"]["objects"][0]["strokes"]
    kinds = lesson["metadata"]["panache"]["pages"][0]["stroke_kinds"]
    xs, ys = zip(*(p for s in original for p in s["pts"]))
    mx, my = (max(xs) + min(xs)) / 2, (max(ys) + min(ys)) / 2
    cases = []
    for name, w, h, nx, ny, scale, pen in (
        ("a4-row", 210, 297, 3, 1, .6, .2),
        ("a4", 210, 297, 3, 3, .6, .2),
        ("notes", 1000, 125, 11, 1, .75, .25),
    ):
        lines = []
        for row in range(ny):
            for col in range(nx):
                x0, y0 = (col + .5) * w / nx, (row + .5) * h / ny
                for stroke in original:
                    lines.append([(round(x0 + (x - mx) * scale, 4),
                                   round(y0 + (y - my) * scale, 4))
                                  for x, y in stroke["pts"]])
        cases.append(fixture(directory, name, w, h, pen, lines, kinds * nx * ny))

    # 25,000 ordered strokes, 20 points each. Materialize this large sheet only in temp.
    lines = [[(1 + (i % 360) * 2.75 + j / 8, .625 + (i // 360) / 8)
              for j in range(20)] for i in range(25000)]
    cases.append(fixture(directory, "limit", 1000, 10, .1, lines, "CN" * 12500))
    return cases


def prepare(project):
    (project / "lib").mkdir()
    (project / "test").mkdir()
    for src in ("project.dart", "plain.dart"):
        shutil.copy(HERE / "sources" / src, project / "lib" / src)
    grouped = (HERE / "sources/grouped.dart").read_text(encoding="utf-8")
    assert grouped.count("_count == 16") == 1
    order = list(permutations(range(4)))
    random.Random(303).shuffle(order)
    (project / 'order.json').write_text(json.dumps(order), encoding='utf-8')
    for n in (16, 32, 64):
        (project / f"lib/g{n}.dart").write_text(
            grouped.replace("_count == 16", f"_count == {n}"), encoding="utf-8")
    for name in ("probe_test.dart", "build_test.dart"):
        shutil.copy(HERE / "sources" / name, project / "test")
    (project / "pubspec.yaml").write_text("""name: zoom_probe
publish_to: none
environment:
  sdk: '>=3.13.0 <4.0.0'
dependencies:
  flutter:
    sdk: flutter
dev_dependencies:
  flutter_test:
    sdk: flutter
""", encoding="utf-8")


def summarize(out):
    groups = defaultdict(lambda: defaultdict(list))
    with (out / "readbacks.csv").open(encoding="utf-8") as f:
        for row in csv.DictReader(f):
            key = (row["sheet"], row["view"], row["zoom"])
            groups[key][row["group"]].append(float(row["readback_ms"]))
    with (out / "summary.csv").open("w", newline="", encoding="utf-8") as f:
        writer = csv.writer(f, lineterminator="\n")
        writer.writerow(["sheet", "view", "zoom", "plain_ms", "16_ms", "32_ms", "64_ms",
                         "16_saved_pct", "32_saved_pct", "64_saved_pct"])
        for key, runs in groups.items():
            assert all(len(series) == 24 for series in runs.values())
            mids = [median(runs[g]) for g in ("plain", "16", "32", "64")]
            writer.writerow([*key, *(f"{m:.3f}" for m in mids),
                             *(f"{100 * (1-m/mids[0]):.1f}" for m in mids[1:])])


def summarize_build(out):
    groups = defaultdict(lambda: defaultdict(list))
    with (out / "build.csv").open(encoding="utf-8") as f:
        for row in csv.DictReader(f):
            group = groups[(row["sheet"], row["group"])]
            for name, value in list(row.items())[4:]:
                group[name].append(int(value))
            group["first_ink_us"].append(int(row["build_us"]) + int(row["ink_record_us"]))
    with (out / "build-summary.csv").open("w", newline="", encoding="utf-8") as f:
        writer = csv.writer(f, lineterminator="\n")
        writer.writerow(["sheet", "group", *next(iter(groups.values()))])
        for (sheet, name), series in sorted(groups.items()):
            assert all(len(values) == 24 for values in series.values())
            writer.writerow([sheet, name, *(median(values) for values in series.values())])


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", type=Path, default=Path("probe-output"))
    parser.add_argument("--stage", choices=["all", "readbacks", "build"], default="all")
    args = parser.parse_args()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    flutter = shutil.which("flutter")
    if not flutter:
        parser.error("Install the Flutter SDK and make flutter available on PATH.")
    with tempfile.TemporaryDirectory(prefix="panache-batches-") as temp:
        work = Path(temp)
        prepare(work)
        fixtures = inputs(work)
        (out / "cases.json").write_text(json.dumps(fixtures, indent=2) + "\n", encoding="utf-8")
        (work / "cases.json").write_text(json.dumps(fixtures), encoding="utf-8")
        env = dict(os.environ, BATCH_OUTPUT=str(out), FLUTTER_SUPPRESS_ANALYTICS="true")
        sdk = json.loads(subprocess.check_output(
            [flutter, "--version", "--machine"], cwd=work, env=env, text=True))
        version = {key: sdk.get(key) for key in
                   ("frameworkVersion", "frameworkRevision", "engineRevision", "dartSdkVersion")}
        version.update(system=platform.system(), arch=platform.machine(), python=platform.python_version())
        (out / "environment.json").write_text(json.dumps(version, indent=2) + "\n", encoding="utf-8")
        subprocess.run([flutter, "pub", "get", "--offline"], cwd=work, check=True, env=env)
        test = [flutter, "test", "--no-pub", "-r", "expanded"]
        if args.stage != "build":
            subprocess.run([*test, "test/probe_test.dart"], cwd=work, check=True, env=env)
            summarize(out)
        if args.stage != "readbacks":
            subprocess.run([*test, "test/build_test.dart"], cwd=work, check=True, env=env)
            summarize_build(out)


if __name__ == "__main__":
    main()
