#!/usr/bin/env python3
"""Compare two Panache handwriting-server builds using WriterStudio 0.4.5 offline.

From the Panache root, with WriterStudio's Python dependencies installed, run

  PYTHONPATH=/path/to/WriterStudio python3 verify_writerstudio_math.py OLD_SERVER NEW_SERVER

Either argument can instead be a directory containing arrow.wsproj and omega.wsproj
made with these exact inputs. This check never sends G-code to hardware.
"""

import argparse
import json
import math
import os
import secrets
import subprocess
import tempfile
import time
import urllib.request
from collections import Counter, defaultdict
from pathlib import Path

from writerstudio.machine.gcode_gen import generate_from_document
from writerstudio.machine.gcode_parser import parse_gcode
from writerstudio.project import load_project

CASES = {"arrow": "⟦ ⇒ | ⇒ ; ── ; ⇒ | ⇒ ⟧", "omega": "⟦ Ω | Ω ; ── ; Ω | Ω ⟧"}
PARAMS = dict(
    font_option="李国夫手写体.ttf", font_size=62, line_spacing=105, seed=23,
    width=1480, height=950, left_margin=75, right_margin=65, top_margin=100,
    bottom_margin=80, perturb_theta_sigma=0, perturb_x_sigma=0, perturb_y_sigma=0,
    word_spacing_sigma=0, font_size_sigma=0, strikethrough_probability=0,
    hand_drawn_tables="true", preview="false", pdf_save="false",
    writerstudio=json.dumps(dict(width_mm=148, pen_mm=0.35, mode="hybrid", compensation="off")),
)


def export_cases(url, token, destination):
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    boundary = "PanacheMathSamples"

    def request(path, body=None):
        req = urllib.request.Request(url + path, data=body, headers={"Authorization": "Bearer " + token})
        if body is not None:
            req.add_header("Content-Type", "multipart/form-data; boundary=" + boundary)
        with opener.open(req, timeout=30) as response:
            return response.read()

    for case, text in CASES.items():
        form = "".join(
            f'--{boundary}\r\nContent-Disposition: form-data; name="{k}"\r\n\r\n{v}\r\n'
            for k, v in dict(PARAMS, text=text).items()
        )
        endpoint = "/api/generate_handwriting"
        task = json.loads(request(endpoint, (form + f"--{boundary}--\r\n").encode()))
        path = endpoint + "/task/" + task["task_id"]
        for _ in range(600):
            state = json.loads(request(path))
            if state["task_status"] == "completed":
                (destination / (case + ".wsproj")).write_bytes(request(path + "/result"))
                break
            if state["task_status"] not in ("pending", "processing"):
                raise RuntimeError(state)
            time.sleep(0.2)
        else:
            raise TimeoutError(case)


def projects(source, folder, fonts):
    if source.is_dir():
        return source
    folder.mkdir()
    token = secrets.token_hex(32)
    env = dict(
        os.environ, HANDWRITING_LISTEN_ADDR="127.0.0.1:0", HANDWRITING_ACCESS_TOKEN=token,
        HANDWRITING_DESKTOP_SIDECAR="1", HANDWRITING_DATA_DIR=str(folder / "data"),
        HANDWRITING_FONT_DIR=str(fonts.resolve()), HANDWRITING_WEB_DIR="", RUST_LOG="warn",
    )
    log = folder / "server.log"
    with log.open("wb") as output, subprocess.Popen(
        [str(source.resolve())], env=env, cwd=folder, stdin=subprocess.PIPE,
        stdout=output, stderr=subprocess.STDOUT,
    ) as proc:
        try:
            for _ in range(300):
                ready = log.read_text(errors="replace").partition("HANDWRITING_READY ")[2]
                if "\n" in ready:
                    base = json.loads(ready.splitlines()[0])["base"]
                    if not base.startswith("http://127.0.0.1:"):
                        raise RuntimeError("expected a local sidecar")
                    export_cases(base, token, folder)
                    return folder
                if proc.poll() is not None:
                    raise RuntimeError(log.read_text(errors="replace"))
                time.sleep(0.1)
            raise TimeoutError("sidecar startup")
        finally:
            proc.stdin.close()
            try:
                proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                proc.kill()


def canonical(points):
    # Exact arithmetic in 0.0001 mm project units. Preserve directed turns.
    out = []
    for c in points:
        if len(out) >= 2:
            a, b = out[-2:]
            dx, dy = b[0] - a[0], b[1] - a[1]
            ex, ey = c[0] - b[0], c[1] - b[1]
            if dx * ey == dy * ex and dx * ex + dy * ey > 0:
                out.pop()
        out.append(c)
    return out


def project(path):
    doc = json.loads(path.read_bytes())["doc"]
    strokes = doc["objects"][0]["strokes"]
    visits = defaultdict(Counter)
    paths = []
    for index, stroke in enumerate(strokes):
        points = [tuple(round(10000 * v) for v in p) for p in stroke["pts"]]
        for p in points:
            visits[p][index] += 1
        paths.append(points)
    pins = {p: counts for p, counts in visits.items() if sum(counts.values()) > 1}
    return strokes, paths, pins


def distance(p, a, b):
    x, y = b[0] - a[0], b[1] - a[1]
    if x == y == 0:
        return math.dist(p, a)
    t = ((p[0] - a[0]) * x + (p[1] - a[1]) * y) / (x*x + y*y)
    t = min(1, max(0, t))
    return math.hypot(p[0] - a[0] - t*x, p[1] - a[1] - t*y)


def compare(before, after, case):
    old, raw, shared = project(before)
    new, compact, remaining = project(after)
    assert shared == remaining and len(shared) >= 9, "lost a shared coordinate"
    grid = 0
    for a, b, line, reduced in zip(old, new, raw, compact, strict=True):
        # Only the six grid strokes in these two specific fixtures exceed 8 mm.
        if max(max(axis) - min(axis) for axis in zip(*line)) > 80000:
            assert a == b and len(line) == 33, "changed the hand-drawn table"
            grid += 1
        assert a["closed"] == b["closed"]
        assert canonical(line) == canonical(reduced), "changed the directed polyline"
        original = iter(line)
        assert all(p in original for p in reduced), "added, moved or reordered a vertex"
    assert grid == 6
    counts = [sum(map(len, paths)) for paths in (raw, compact)]
    assert counts[1] < counts[0], "no reduction in project vertices"

    first, second = [generate_from_document(load_project(p).document, page_index=0)
                     for p in (before, after)]
    sizes = [len(job.text().encode()) for job in (first, second)]
    assert sizes[1] < sizes[0]
    assert first.stroke_count == second.stroke_count
    for key in ("draw_length", "travel_length"):
        assert math.isclose(getattr(first, key), getattr(second, key), abs_tol=1e-7)
    left, right = [parse_gcode(job.lines).strokes for job in (first, second)]
    assert len(left) == first.stroke_count
    delta = 0
    for l, r in zip(left, right, strict=True):
        if l.points == r.points:
            continue
        assert l.points[0] == r.points[0] and l.points[-1] == r.points[-1]
        for a, b in ((l.points, r.points), (r.points, l.points)):
            for p in a:
                delta = max(delta, min(distance(p, u, v) for u, v in zip(b, b[1:])))
    # WriterStudio emits three decimal places and can insert taper boundary points.
    assert delta <= 0.0015, f"rounded G-code deviation {delta} mm"
    print(f"{case}  shared={len(shared)}  grid={grid}  points={counts[0]}→{counts[1]}  "
          f"G-code={sizes[0]}→{sizes[1]} bytes  saved={1-sizes[1]/sizes[0]:.1%}  "
          f"max vertex-to-polyline distance={delta:.8f} mm")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run without -O to enable verification")
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("before", type=Path)
    cli.add_argument("after", type=Path)
    cli.add_argument("--fonts", type=Path, default=Path("assets/font_assets"))
    args = cli.parse_args()
    with tempfile.TemporaryDirectory() as work:
        before = projects(args.before, Path(work) / "before", args.fonts)
        after = projects(args.after, Path(work) / "after", args.fonts)
        for case in CASES:
            compare(before / (case + ".wsproj"), after / (case + ".wsproj"), case)
