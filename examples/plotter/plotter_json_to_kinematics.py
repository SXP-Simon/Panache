#!/usr/bin/env python3
"""Offline CoreXY & 2-link SCARA kinematics converter for `panache-plotter` v1 JSON.

Zero third-party dependencies (Python 3.10+ stdlib only). Strictly offline:
never opens serial ports, USB devices, or network sockets.
"""
from __future__ import annotations

import argparse
import csv
import io
import json
import math
import re
import sys
from pathlib import Path
from typing import Any

MAX_INPUT_BYTES = 24 * 1024 * 1024
MAX_COORD_MM = 5000.0
MAX_STROKES = 25000
HEX_COLOR_RE = re.compile(r"^#[0-9a-f]{6}$")
BLOCK_ID_RE = re.compile(r"^panache(-[1-9][0-9]*)?$")
BLOCK_NAME_RE = re.compile(r"^Panache( [1-9][0-9]*)?$")


class InputError(ValueError):
    """Raised when input JSON violates the `panache-plotter` v1 contract or reachability."""


def _unique_object_pairs(pairs: list[tuple[str, Any]]) -> dict[str, Any]:
    obj: dict[str, Any] = {}
    for key, val in pairs:
        if key in obj:
            raise InputError(f"Duplicate JSON key: {key!r}")
        obj[key] = val
    return obj


def _reject_constant(token: str) -> Any:
    raise InputError(f"Non-finite JSON constant not allowed: {token!r}")


def _is_num(val: Any) -> bool:
    return isinstance(val, (int, float)) and not isinstance(val, bool) and math.isfinite(val)


def _is_int(val: Any) -> bool:
    return isinstance(val, int) and not isinstance(val, bool)


def _check_range(val: Any, lo: float, hi: float, name: str) -> float:
    if not _is_num(val) or not (lo <= float(val) <= hi):
        raise InputError(f"{name} must be a finite number in [{lo}, {hi}], got {val!r}")
    return float(val)


def _check_int_range(val: Any, lo: int, hi: int, name: str) -> int:
    if not _is_int(val) or not (lo <= val <= hi):
        raise InputError(f"{name} must be an integer in [{lo}, {hi}], got {val!r}")
    return val


def _check_exact_keys(obj: Any, required: set[str], optional: set[str], label: str) -> dict[str, Any]:
    if not isinstance(obj, dict):
        raise InputError(f"{label} must be an object")
    missing = required - set(obj)
    if missing:
        raise InputError(f"{label} missing required fields: {sorted(missing)}")
    extra = set(obj) - required - optional
    if extra:
        raise InputError(f"{label} has unexpected keys: {sorted(extra)}")
    return obj


def _check_bbox(val: Any, label: str) -> None:
    if not isinstance(val, list) or len(val) != 4:
        raise InputError(f"{label} must be a 4-number array")
    for idx, coord in enumerate(val):
        _check_range(coord, 0.0, MAX_COORD_MM, f"{label}[{idx}]")


def _wrap_angle_delta(a: float, b: float) -> float:
    return math.atan2(math.sin(b - a), math.cos(b - a))


def validate_document(doc: Any) -> dict[str, Any]:
    doc = _check_exact_keys(
        doc,
        {"format", "version", "units", "origin", "pen_mm", "pages"},
        {"$schema", "max_segment_mm", "mode", "compensation"},
        "root",
    )
    if "$schema" in doc and not isinstance(doc["$schema"], str):
        raise InputError("$schema must be a string")
    if doc["format"] != "panache-plotter":
        raise InputError(f"Expected format='panache-plotter', got {doc['format']!r}")
    if not _is_int(doc["version"]) or doc["version"] != 1:
        raise InputError(f"Expected integer version=1, got {doc['version']!r}")
    if doc["units"] != "mm":
        raise InputError(f"Expected units='mm', got {doc['units']!r}")
    if doc["origin"] != "top_left":
        raise InputError(f"Expected origin='top_left', got {doc['origin']!r}")
    _check_range(doc["pen_mm"], 0.1, 2.0, "pen_mm")
    if "max_segment_mm" in doc:
        _check_range(doc["max_segment_mm"], 0.1, 50.0, "max_segment_mm")
    if "mode" in doc and doc["mode"] not in ("hybrid", "centerline"):
        raise InputError(f"Invalid mode: {doc['mode']!r}")
    if "compensation" in doc and doc["compensation"] not in ("off", "light", "full"):
        raise InputError(f"Invalid compensation: {doc['compensation']!r}")
    pages = doc["pages"]
    if not isinstance(pages, list) or not (1 <= len(pages) <= 200):
        raise InputError("pages must be an array with 1..=200 items")
    for pi, page in enumerate(pages):
        _validate_page(page, pi)
    return doc


def _validate_page(page: Any, pi: int) -> None:
    page = _check_exact_keys(
        page,
        {"page", "width_mm", "height_mm", "guide", "stats", "pens", "blocks"},
        {"preset_name"},
        f"pages[{pi}]",
    )
    _check_int_range(page["page"], 1, 200, f"pages[{pi}].page")
    _check_range(page["width_mm"], 10.0, 1000.0, f"pages[{pi}].width_mm")
    _check_range(page["height_mm"], 1.0, MAX_COORD_MM, f"pages[{pi}].height_mm")
    if "preset_name" in page:
        pn = page["preset_name"]
        if not isinstance(pn, str) or not (1 <= len(pn) <= 32):
            raise InputError(f"pages[{pi}].preset_name must be a string of length 1..=32")
    guide = _check_exact_keys(
        page["guide"],
        {
            "style",
            "line_spacing_mm",
            "top_margin_mm",
            "bottom_margin_mm",
            "left_margin_mm",
            "right_margin_mm",
            "ruling_y_mm",
            "reference_only",
        },
        set(),
        f"pages[{pi}].guide",
    )
    if guide["reference_only"] is not True:
        raise InputError(f"pages[{pi}].guide.reference_only must be true")
    if guide["style"] not in ("none", "lines", "grid", "double_lines"):
        raise InputError(f"Invalid guide.style in pages[{pi}]")
    _check_range(guide["line_spacing_mm"], 0.0, 100.0, f"pages[{pi}].guide.line_spacing_mm")
    for mk in ("top_margin_mm", "bottom_margin_mm", "left_margin_mm", "right_margin_mm"):
        _check_range(guide[mk], 0.0, 200.0, f"pages[{pi}].guide.{mk}")
    ruling = guide["ruling_y_mm"]
    if not isinstance(ruling, list) or len(ruling) > 2000:
        raise InputError(f"pages[{pi}].guide.ruling_y_mm must be an array with <= 2000 items")
    for y in ruling:
        _check_range(y, 0.0, MAX_COORD_MM, f"pages[{pi}].guide.ruling_y_mm[]")
    stats = _check_exact_keys(
        page["stats"],
        {
            "strokes",
            "native_strokes",
            "centerline_strokes",
            "extra_strokes",
            "pen_down_mm",
            "air_travel_mm",
            "ink_bbox_mm",
            "estimated_seconds",
        },
        set(),
        f"pages[{pi}].stats",
    )
    for sk in ("strokes", "native_strokes", "centerline_strokes", "extra_strokes"):
        _check_int_range(stats[sk], 0, MAX_STROKES, f"pages[{pi}].stats.{sk}")
    for sk in ("pen_down_mm", "air_travel_mm", "estimated_seconds"):
        v = stats[sk]
        if not _is_num(v) or float(v) < 0.0:
            raise InputError(f"pages[{pi}].stats.{sk} must be finite and >= 0")
    _check_bbox(stats["ink_bbox_mm"], f"pages[{pi}].stats.ink_bbox_mm")
    pens = page["pens"]
    if not isinstance(pens, list) or len(pens) > MAX_STROKES:
        raise InputError(f"pages[{pi}].pens must be an array with <= {MAX_STROKES} items")
    pen_ids: set[int] = set()
    for p_idx, pen in enumerate(pens):
        pen = _check_exact_keys(
            pen,
            {"index", "color", "strokes"},
            set(),
            f"pages[{pi}].pens[{p_idx}]",
        )
        slot = _check_int_range(pen["index"], 1, MAX_STROKES, f"pages[{pi}].pens[{p_idx}].index")
        if slot in pen_ids:
            raise InputError(f"Duplicate pen index {slot} in pages[{pi}].pens")
        pen_ids.add(slot)
        if not isinstance(pen["color"], str) or not HEX_COLOR_RE.match(pen["color"]):
            raise InputError(f"Invalid pen color in pages[{pi}].pens[{p_idx}]")
        _check_int_range(pen["strokes"], 1, MAX_STROKES, f"pages[{pi}].pens[{p_idx}].strokes")
    blocks = page["blocks"]
    if not isinstance(blocks, list) or len(blocks) > MAX_STROKES:
        raise InputError(f"pages[{pi}].blocks must be an array with <= {MAX_STROKES} items")
    for bi, blk in enumerate(blocks):
        blk = _check_exact_keys(
            blk,
            {"id", "name", "bbox_mm", "strokes"},
            set(),
            f"pages[{pi}].blocks[{bi}]",
        )
        if not isinstance(blk["id"], str) or not BLOCK_ID_RE.match(blk["id"]):
            raise InputError(f"Invalid block id in pages[{pi}].blocks[{bi}]")
        if not isinstance(blk["name"], str) or not BLOCK_NAME_RE.match(blk["name"]):
            raise InputError(f"Invalid block name in pages[{pi}].blocks[{bi}]")
        _check_bbox(blk["bbox_mm"], f"pages[{pi}].blocks[{bi}].bbox_mm")
        strokes = blk["strokes"]
        if not isinstance(strokes, list) or not (1 <= len(strokes) <= MAX_STROKES):
            raise InputError(f"pages[{pi}].blocks[{bi}].strokes must have 1..={MAX_STROKES} items")
        for si, st in enumerate(strokes):
            st = _check_exact_keys(
                st,
                {"kind", "color", "pen_index", "pts", "pressure"},
                set(),
                f"pages[{pi}].blocks[{bi}].strokes[{si}]",
            )
            if st["kind"] not in ("native", "centerline", "extra"):
                raise InputError(f"Invalid stroke kind at {pi}/{bi}/{si}")
            if not isinstance(st["color"], str) or not HEX_COLOR_RE.match(st["color"]):
                raise InputError(f"Invalid stroke color at {pi}/{bi}/{si}")
            p_slot = _check_int_range(
                st["pen_index"], 1, MAX_STROKES, f"pages[{pi}].blocks[{bi}].strokes[{si}].pen_index"
            )
            if p_slot not in pen_ids:
                raise InputError(
                    f"Stroke pen_index {p_slot} not declared in pages[{pi}].pens at {pi}/{bi}/{si}"
                )
            pts = st["pts"]
            press = st["pressure"]
            if not isinstance(pts, list) or len(pts) < 2:
                raise InputError(f"Stroke pts must have >= 2 vertices at {pi}/{bi}/{si}")
            if not isinstance(press, list) or len(press) != len(pts):
                raise InputError(
                    f"Stroke pressure length must equal pts length at {pi}/{bi}/{si}"
                )
            for pt in pts:
                if not isinstance(pt, list) or len(pt) != 2:
                    raise InputError(f"Invalid point at {pi}/{bi}/{si}")
                _check_range(pt[0], 0.0, MAX_COORD_MM, "pts[].x")
                _check_range(pt[1], 0.0, MAX_COORD_MM, "pts[].y")
            for pr in press:
                _check_range(pr, 0.0, 1.0, "pressure[]")


def parse_offset(raw: str) -> tuple[float, float]:
    parts = raw.split(",")
    if len(parts) != 2:
        raise InputError(f"--offset-mm must be 'x,y', got {raw!r}")
    try:
        ox, oy = float(parts[0].strip()), float(parts[1].strip())
    except ValueError as exc:
        raise InputError(f"Invalid --offset-mm: {raw!r}") from exc
    if not (math.isfinite(ox) and math.isfinite(oy)):
        raise InputError(f"--offset-mm must be finite, got {raw!r}")
    return ox, oy


def scara_ik(x: float, y: float, l1: float, l2: float, elbow: str) -> tuple[float, float]:
    r = math.hypot(x, y)
    r_min = abs(l1 - l2) + 1e-6
    r_max = l1 + l2 - 1e-6
    if r < r_min or r > r_max:
        raise InputError(
            f"Point ({x:.3f}, {y:.3f}) mm has radius {r:.3f} mm outside SCARA "
            f"reachable annulus [{r_min:.3f}, {r_max:.3f}] mm"
        )
    cos_t2 = max(-1.0, min(1.0, (x * x + y * y - l1 * l1 - l2 * l2) / (2.0 * l1 * l2)))
    t2 = math.acos(cos_t2) if elbow == "down" else -math.acos(cos_t2)
    t1 = math.atan2(y, x) - math.atan2(l2 * math.sin(t2), l1 + l2 * math.cos(t2))
    return t1, t2


def scara_fk(t1: float, t2: float, l1: float, l2: float) -> tuple[float, float]:
    return (
        l1 * math.cos(t1) + l2 * math.cos(t1 + t2),
        l1 * math.sin(t1) + l2 * math.sin(t1 + t2),
    )


def load_json_bounded(path: str | None) -> dict[str, Any]:
    try:
        if path is None or path == "-":
            raw = sys.stdin.buffer.read(MAX_INPUT_BYTES + 1)
        else:
            with Path(path).open("rb") as fh:
                raw = fh.read(MAX_INPUT_BYTES + 1)
    except OSError as exc:
        raise InputError(f"Failed to read input: {exc}") from exc
    if len(raw) > MAX_INPUT_BYTES:
        raise InputError(f"Input exceeds {MAX_INPUT_BYTES} byte safety limit")
    try:
        text = raw.decode("utf-8")
        doc = json.loads(
            text,
            object_pairs_hook=_unique_object_pairs,
            parse_constant=_reject_constant,
        )
    except (UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise InputError(f"Failed to parse UTF-8 JSON: {exc}") from exc
    return validate_document(doc)


def convert_page(
    page: dict[str, Any],
    kinematics: str,
    offset: tuple[float, float],
    steps_per_mm: float,
    l1: float,
    l2: float,
    elbow: str,
    include_samples: bool,
) -> tuple[dict[str, Any], list[dict[str, Any]]]:
    height_mm = float(page["height_mm"])
    ox, oy = offset
    rows: list[dict[str, Any]] = []
    stroke_count = 0
    vertex_count = 0
    max_fk_err = 0.0
    max_chord_err = 0.0
    worst_seg_mm = 0.0
    a_min, a_max = math.inf, -math.inf
    b_min, b_max = math.inf, -math.inf
    t1_min, t1_max = math.inf, -math.inf
    t2_min, t2_max = math.inf, -math.inf

    for blk in page["blocks"]:
        block_id = blk["id"]
        for si, st in enumerate(blk["strokes"]):
            stroke_count += 1
            pts = st["pts"]
            press = st["pressure"]
            prev_xy: tuple[float, float] | None = None
            prev_q: tuple[float, float] | None = None
            for vi, ((xp, yp), pr) in enumerate(zip(pts, press)):
                # Convert top-left page coordinates to right-handed machine Cartesian frame.
                xm = ox + float(xp)
                ym = oy + (height_mm - float(yp))
                vertex_count += 1
                if kinematics == "corexy":
                    a_mm = xm + ym
                    b_mm = xm - ym
                    a_min, a_max = min(a_min, a_mm), max(a_max, a_mm)
                    b_min, b_max = min(b_min, b_mm), max(b_max, b_mm)
                    if include_samples:
                        rows.append(
                            {
                                "block_id": block_id,
                                "stroke_index": si,
                                "vertex_index": vi,
                                "pen_index": st["pen_index"],
                                "color": st["color"],
                                "kind": st["kind"],
                                "x_mm": round(xm, 4),
                                "y_mm": round(ym, 4),
                                "pressure": round(float(pr), 3),
                                "a_mm": round(a_mm, 4),
                                "b_mm": round(b_mm, 4),
                                "a_steps": round(a_mm * steps_per_mm, 2),
                                "b_steps": round(b_mm * steps_per_mm, 2),
                            }
                        )
                else:
                    t1, t2 = scara_ik(xm, ym, l1, l2, elbow)
                    fx, fy = scara_fk(t1, t2, l1, l2)
                    fk_err = math.hypot(fx - xm, fy - ym)
                    max_fk_err = max(max_fk_err, fk_err)
                    t1_deg = math.degrees(t1)
                    t2_deg = math.degrees(t2)
                    t1_min, t1_max = min(t1_min, t1_deg), max(t1_max, t1_deg)
                    t2_min, t2_max = min(t2_min, t2_deg), max(t2_max, t2_deg)
                    if prev_xy is not None and prev_q is not None:
                        seg = math.hypot(xm - prev_xy[0], ym - prev_xy[1])
                        mid_cart_x = 0.5 * (prev_xy[0] + xm)
                        mid_cart_y = 0.5 * (prev_xy[1] + ym)
                        # Unwrap shortest angular delta so crossing the -X (+/- pi) branch cut
                        # never fabricates a false ~2r midpoint chord error.
                        mid_t1 = prev_q[0] + 0.5 * _wrap_angle_delta(prev_q[0], t1)
                        mid_t2 = prev_q[1] + 0.5 * _wrap_angle_delta(prev_q[1], t2)
                        mid_fx, mid_fy = scara_fk(mid_t1, mid_t2, l1, l2)
                        chord = math.hypot(mid_fx - mid_cart_x, mid_fy - mid_cart_y)
                        if chord > max_chord_err:
                            max_chord_err = chord
                            worst_seg_mm = seg
                    prev_xy = (xm, ym)
                    prev_q = (t1, t2)
                    if include_samples:
                        rows.append(
                            {
                                "block_id": block_id,
                                "stroke_index": si,
                                "vertex_index": vi,
                                "pen_index": st["pen_index"],
                                "color": st["color"],
                                "kind": st["kind"],
                                "x_mm": round(xm, 4),
                                "y_mm": round(ym, 4),
                                "pressure": round(float(pr), 3),
                                "theta1_rad": round(t1, 6),
                                "theta2_rad": round(t2, 6),
                                "theta1_deg": round(t1_deg, 4),
                                "theta2_deg": round(t2_deg, 4),
                            }
                        )

    summary: dict[str, Any] = {
        "page": page["page"],
        "kinematics": kinematics,
        "offset_mm": [ox, oy],
        "strokes": stroke_count,
        "vertices": vertex_count,
    }
    if kinematics == "corexy":
        summary["steps_per_mm"] = steps_per_mm
        summary["a_range_mm"] = [round(a_min, 3), round(a_max, 3)] if vertex_count else [0.0, 0.0]
        summary["b_range_mm"] = [round(b_min, 3), round(b_max, 3)] if vertex_count else [0.0, 0.0]
    else:
        summary["l1_mm"] = l1
        summary["l2_mm"] = l2
        summary["elbow"] = elbow
        summary["theta1_range_deg"] = (
            [round(t1_min, 3), round(t1_max, 3)] if vertex_count else [0.0, 0.0]
        )
        summary["theta2_range_deg"] = (
            [round(t2_min, 3), round(t2_max, 3)] if vertex_count else [0.0, 0.0]
        )
        summary["max_fk_error_mm"] = max_fk_err
        summary["max_chord_error_mm"] = round(max_chord_err, 6)
        summary["worst_segment_mm"] = round(worst_seg_mm, 4)
    return summary, rows


def main(argv: list[str] | None = None) -> int:
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            try:
                stream.reconfigure(encoding="utf-8")
            except (OSError, ValueError):
                pass

    parser = argparse.ArgumentParser(
        description="Offline CoreXY / 2-link SCARA kinematics converter for panache-plotter v1 JSON."
    )
    parser.add_argument("input", nargs="?", default="-", help="Path to .plotter.json or '-' for stdin")
    parser.add_argument("--kinematics", choices=("corexy", "scara"), required=True)
    parser.add_argument("--page", type=int, default=1, help="1-based page number to convert (default: 1)")
    parser.add_argument("--offset-mm", default=None, help="Machine offset 'ox,oy' in mm")
    parser.add_argument("--steps-per-mm", type=float, default=80.0, help="CoreXY motor steps/mm")
    parser.add_argument("--l1-mm", type=float, default=150.0, help="SCARA proximal arm length (mm)")
    parser.add_argument("--l2-mm", type=float, default=150.0, help="SCARA distal arm length (mm)")
    parser.add_argument("--elbow", choices=("down", "up"), default="down", help="SCARA elbow branch")
    parser.add_argument(
        "--output-format", choices=("summary", "csv", "jsonl"), default="summary"
    )
    parser.add_argument("-o", "--output", default="-", help="Output file path or '-' for stdout")
    args = parser.parse_args(argv)

    try:
        doc = load_json_bounded(args.input)
        target = next((p for p in doc["pages"] if p["page"] == args.page), None)
        if target is None:
            raise InputError(f"Page {args.page} not found in document")
        offset = (
            parse_offset(args.offset_mm)
            if args.offset_mm is not None
            else ((0.0, 0.0) if args.kinematics == "corexy" else (75.0, -105.0))
        )
        if not (math.isfinite(args.steps_per_mm) and args.steps_per_mm > 0.0):
            raise InputError("--steps-per-mm must be > 0")
        if not (math.isfinite(args.l1_mm) and args.l1_mm > 0.0 and math.isfinite(args.l2_mm) and args.l2_mm > 0.0):
            raise InputError("--l1-mm and --l2-mm must be > 0")
        summary, rows = convert_page(
            target,
            args.kinematics,
            offset,
            args.steps_per_mm,
            args.l1_mm,
            args.l2_mm,
            args.elbow,
            include_samples=(args.output_format != "summary"),
        )
    except InputError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 2

    if args.output_format == "summary":
        payload = json.dumps(summary, ensure_ascii=False, indent=2) + "\n"
    elif args.output_format == "jsonl":
        payload = "".join(json.dumps(r, ensure_ascii=False) + "\n" for r in rows)
    else:
        buf = io.StringIO()
        if rows:
            writer = csv.DictWriter(buf, fieldnames=list(rows[0].keys()), lineterminator="\n")
            writer.writeheader()
            writer.writerows(rows)
        payload = buf.getvalue()

    try:
        if args.output == "-":
            sys.stdout.write(payload)
            sys.stdout.flush()
        else:
            Path(args.output).write_text(payload, encoding="utf-8")
    except BrokenPipeError:
        return 0
    except OSError as exc:
        print(f"error: failed to write output: {exc}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
