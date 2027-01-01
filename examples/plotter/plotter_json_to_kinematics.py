#!/usr/bin/env python3
"""Offline CoreXY, SCARA, Polargraph (V-plotter) & 5-bar parallel kinematics converter for `panache-plotter` v1 JSON.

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
MAX_PARAM_MM = 100_000.0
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
    if "compensation" in doc and doc["compensation"] not in ("off", "light", "full", "pressure"):
        raise InputError(f"Invalid compensation: {doc['compensation']!r}")
    pages = doc["pages"]
    if not isinstance(pages, list) or not (1 <= len(pages) <= 200):
        raise InputError("pages must be an array with 1..=200 items")
    root_comp = doc.get("compensation")
    for pi, page in enumerate(pages):
        _validate_page(page, pi, root_comp=root_comp)
    return doc


def _validate_page(page: Any, pi: int, root_comp: str | None = None) -> None:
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
        {"ruling_x_mm"},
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
    if "ruling_x_mm" in guide:
        ruling_x = guide["ruling_x_mm"]
        if not isinstance(ruling_x, list) or len(ruling_x) > 2000:
            raise InputError(f"pages[{pi}].guide.ruling_x_mm must be an array with <= 2000 items")
        for x in ruling_x:
            _check_range(x, 0.0, MAX_COORD_MM, f"pages[{pi}].guide.ruling_x_mm[]")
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
                {"widths_mm"},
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
            if "widths_mm" in st:
                if st["kind"] != "centerline":
                    raise InputError(
                        f"widths_mm is only allowed on centerline strokes at {pi}/{bi}/{si}"
                    )
                if root_comp is not None and root_comp != "pressure":
                    raise InputError(
                        f"widths_mm is only allowed when compensation='pressure' at {pi}/{bi}/{si}"
                    )
                ws = st["widths_mm"]
                if not isinstance(ws, list) or len(ws) != len(pts):
                    raise InputError(
                        f"Stroke widths_mm length must equal pts length at {pi}/{bi}/{si}"
                    )
                for wv in ws:
                    _check_range(wv, 0.05, 20.0, "widths_mm[]")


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
    if abs(ox) > MAX_PARAM_MM or abs(oy) > MAX_PARAM_MM:
        raise InputError(f"--offset-mm magnitudes must be <= {MAX_PARAM_MM}, got {raw!r}")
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


def polargraph_ik(x: float, y: float, span: float) -> tuple[float, float, float, float]:
    if not (math.isfinite(span) and 2e-3 < span <= MAX_PARAM_MM):
        raise InputError(f"motor_span_mm must be in (0.002, {MAX_PARAM_MM}] mm, got {span!r}")
    if not (1e-3 < x < span - 1e-3 and y >= 1e-3):
        raise InputError(
            f"Point ({x:.3f}, {y:.3f}) mm is outside polargraph top-beam workspace "
            f"(0, {span:.3f}) x (0, inf) mm"
        )
    l_left = math.hypot(x, y)
    l_right = math.hypot(span - x, y)
    phi1 = math.atan2(y, x)
    phi2 = math.atan2(y, span - x)
    denom = math.sin(phi1 + phi2)
    if denom <= 1e-6:
        raise InputError(
            f"Point ({x:.3f}, {y:.3f}) mm sits too close to the top beam (sin(phi1+phi2)={denom:.2e})"
        )
    t_left = math.cos(phi2) / denom
    t_right = math.cos(phi1) / denom
    return l_left, l_right, t_left, t_right


def polargraph_fk(l_left: float, l_right: float, span: float) -> tuple[float, float]:
    if not (math.isfinite(span) and 0.0 < span <= MAX_PARAM_MM):
        raise InputError(f"motor_span_mm must be in (0, {MAX_PARAM_MM}] mm, got {span!r}")
    fx = (l_left * l_left - l_right * l_right + span * span) / (2.0 * span)
    fy_sq = l_left * l_left - fx * fx
    if fy_sq < -1e-6:
        raise InputError(
            f"Invalid polargraph cord triangle (l_left={l_left:.3f}, l_right={l_right:.3f}, span={span:.3f})"
        )
    return fx, math.sqrt(max(0.0, fy_sq))


def fivebar_ik(x: float, y: float, base_span: float, l1: float, l2: float) -> tuple[float, float, float]:
    """Outward symmetric 5-bar parallel IK (allows both y > 0 and y < 0 for 360-deg shoulders)."""
    if not (
        math.isfinite(base_span)
        and 0.0 < base_span <= MAX_PARAM_MM
        and math.isfinite(l1)
        and 0.0 < l1 <= MAX_PARAM_MM
        and math.isfinite(l2)
        and 0.0 < l2 <= MAX_PARAM_MM
    ):
        raise InputError(f"base_span_mm, l1_mm, and l2_mm must be in (0, {MAX_PARAM_MM}]")
    half_c = 0.5 * base_span
    xl, xr = x + half_c, x - half_c
    dl = math.hypot(xl, y)
    dr = math.hypot(xr, y)
    r_min = abs(l1 - l2) + 1e-6
    r_max = l1 + l2 - 1e-6
    if dl < r_min or dl > r_max or dr < r_min or dr > r_max:
        raise InputError(
            f"Point ({x:.3f}, {y:.3f}) mm has shoulder distances (dl={dl:.3f}, dr={dr:.3f}) "
            f"outside 5-bar annulus [{r_min:.3f}, {r_max:.3f}] mm"
        )
    cos_al = max(-1.0, min(1.0, (l1 * l1 + dl * dl - l2 * l2) / (2.0 * l1 * dl)))
    cos_ar = max(-1.0, min(1.0, (l1 * l1 + dr * dr - l2 * l2) / (2.0 * l1 * dr)))
    theta_left = math.atan2(y, xl) + math.acos(cos_al)
    theta_right = math.atan2(y, xr) - math.acos(cos_ar)
    el_x = -half_c + l1 * math.cos(theta_left)
    el_y = l1 * math.sin(theta_left)
    er_x = half_c + l1 * math.cos(theta_right)
    er_y = l1 * math.sin(theta_right)
    e_dist = math.hypot(er_x - el_x, er_y - el_y)
    if e_dist <= 1e-6 or e_dist >= 2.0 * l2 - 1e-6:
        raise InputError(
            f"Point ({x:.3f}, {y:.3f}) mm hits 5-bar distal singularity (elbow_dist={e_dist:.3f} mm)"
        )
    cross = (er_x - el_x) * (y - el_y) - (er_y - el_y) * (x - el_x)
    if cross <= 1e-6:
        raise InputError(
            f"Point ({x:.3f}, {y:.3f}) mm crosses the elbow chord into flipped 5-bar assembly mode (cross={cross:.3f})"
        )
    cos_gamma = max(-1.0, min(1.0, (2.0 * l2 * l2 - e_dist * e_dist) / (2.0 * l2 * l2)))
    gamma_deg = math.degrees(math.acos(cos_gamma))
    if not (12.0 <= gamma_deg <= 168.0):
        raise InputError(
            f"Point ({x:.3f}, {y:.3f}) mm exceeds safe 5-bar transmission angle [12, 168] deg "
            f"(gamma={gamma_deg:.2f} deg)"
        )
    return theta_left, theta_right, gamma_deg


def fivebar_fk(theta_left: float, theta_right: float, base_span: float, l1: float, l2: float) -> tuple[float, float]:
    half_c = 0.5 * base_span
    el_x = -half_c + l1 * math.cos(theta_left)
    el_y = l1 * math.sin(theta_left)
    er_x = half_c + l1 * math.cos(theta_right)
    er_y = l1 * math.sin(theta_right)
    e_dist = math.hypot(er_x - el_x, er_y - el_y)
    if e_dist <= 1e-6 or e_dist >= 2.0 * l2 - 1e-6:
        raise InputError(f"Invalid 5-bar elbow separation {e_dist:.3f} mm in FK")
    mx = 0.5 * (el_x + er_x)
    my = 0.5 * (el_y + er_y)
    h = math.sqrt(max(0.0, l2 * l2 - (0.5 * e_dist) ** 2))
    ux = (er_x - el_x) / e_dist
    uy = (er_y - el_y) / e_dist
    return mx - h * uy, my + h * ux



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
    motor_span_mm: float = 600.0,
    base_span_mm: float = 80.0,
    include_widths: bool = False,
) -> tuple[dict[str, Any], list[dict[str, Any]]]:
    if kinematics not in ("corexy", "scara", "polargraph", "fivebar"):
        raise InputError(f"Unsupported kinematics: {kinematics!r}")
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
    ll_min, ll_max = math.inf, -math.inf
    lr_min, lr_max = math.inf, -math.inf
    ten_min, ten_max = math.inf, -math.inf
    tl_min, tl_max = math.inf, -math.inf
    tr_min, tr_max = math.inf, -math.inf
    g_min, g_max = math.inf, -math.inf
    w_min, w_max = math.inf, -math.inf

    for blk in page["blocks"]:
        block_id = blk["id"]
        for si, st in enumerate(blk["strokes"]):
            stroke_count += 1
            pts = st["pts"]
            press = st["pressure"]
            widths = st.get("widths_mm")
            prev_xy: tuple[float, float] | None = None
            prev_q: tuple[float, float] | None = None
            for vi, ((xp, yp), pr) in enumerate(zip(pts, press)):
                wv: float | None = float(widths[vi]) if isinstance(widths, list) else None
                if wv is not None:
                    w_min = min(w_min, wv)
                    w_max = max(w_max, wv)
                # Polargraph hangs downward from the top beam; planar machines use Y-up Cartesian.
                if kinematics == "polargraph":
                    xm = ox + float(xp)
                    ym = oy + float(yp)
                else:
                    xm = ox + float(xp)
                    ym = oy + (height_mm - float(yp))
                vertex_count += 1
                row: dict[str, Any] | None = None
                if kinematics == "corexy":
                    a_mm = xm + ym
                    b_mm = xm - ym
                    a_min, a_max = min(a_min, a_mm), max(a_max, a_mm)
                    b_min, b_max = min(b_min, b_mm), max(b_max, b_mm)
                    if include_samples:
                        row = {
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
                elif kinematics == "scara":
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
                        row = {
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
                elif kinematics == "polargraph":
                    ll, lr, tl_ratio, tr_ratio = polargraph_ik(xm, ym, motor_span_mm)
                    fx, fy = polargraph_fk(ll, lr, motor_span_mm)
                    fk_err = math.hypot(fx - xm, fy - ym)
                    max_fk_err = max(max_fk_err, fk_err)
                    ll_min, ll_max = min(ll_min, ll), max(ll_max, ll)
                    lr_min, lr_max = min(lr_min, lr), max(lr_max, lr)
                    ten_min = min(ten_min, tl_ratio, tr_ratio)
                    ten_max = max(ten_max, tl_ratio, tr_ratio)
                    if prev_xy is not None and prev_q is not None:
                        seg = math.hypot(xm - prev_xy[0], ym - prev_xy[1])
                        mid_cart_x = 0.5 * (prev_xy[0] + xm)
                        mid_cart_y = 0.5 * (prev_xy[1] + ym)
                        mid_ll = 0.5 * (prev_q[0] + ll)
                        mid_lr = 0.5 * (prev_q[1] + lr)
                        mid_fx, mid_fy = polargraph_fk(mid_ll, mid_lr, motor_span_mm)
                        chord = math.hypot(mid_fx - mid_cart_x, mid_fy - mid_cart_y)
                        if chord > max_chord_err:
                            max_chord_err = chord
                            worst_seg_mm = seg
                    prev_xy = (xm, ym)
                    prev_q = (ll, lr)
                    if include_samples:
                        row = {
                            "block_id": block_id,
                            "stroke_index": si,
                            "vertex_index": vi,
                            "pen_index": st["pen_index"],
                            "color": st["color"],
                            "kind": st["kind"],
                            "x_mm": round(xm, 4),
                            "y_mm": round(ym, 4),
                            "pressure": round(float(pr), 3),
                            "left_mm": round(ll, 4),
                            "right_mm": round(lr, 4),
                            "left_steps": round(ll * steps_per_mm, 2),
                            "right_steps": round(lr * steps_per_mm, 2),
                            "left_tension_ratio": round(tl_ratio, 4),
                            "right_tension_ratio": round(tr_ratio, 4),
                        }
                else:
                    tl, tr, gamma_deg = fivebar_ik(xm, ym, base_span_mm, l1, l2)
                    fx, fy = fivebar_fk(tl, tr, base_span_mm, l1, l2)
                    fk_err = math.hypot(fx - xm, fy - ym)
                    max_fk_err = max(max_fk_err, fk_err)
                    tl_deg = math.degrees(tl)
                    tr_deg = math.degrees(tr)
                    tl_min, tl_max = min(tl_min, tl_deg), max(tl_max, tl_deg)
                    tr_min, tr_max = min(tr_min, tr_deg), max(tr_max, tr_deg)
                    g_min, g_max = min(g_min, gamma_deg), max(g_max, gamma_deg)
                    if prev_xy is not None and prev_q is not None:
                        seg = math.hypot(xm - prev_xy[0], ym - prev_xy[1])
                        mid_cart_x = 0.5 * (prev_xy[0] + xm)
                        mid_cart_y = 0.5 * (prev_xy[1] + ym)
                        mid_tl = prev_q[0] + 0.5 * _wrap_angle_delta(prev_q[0], tl)
                        mid_tr = prev_q[1] + 0.5 * _wrap_angle_delta(prev_q[1], tr)
                        mid_fx, mid_fy = fivebar_fk(mid_tl, mid_tr, base_span_mm, l1, l2)
                        chord = math.hypot(mid_fx - mid_cart_x, mid_fy - mid_cart_y)
                        if chord > max_chord_err:
                            max_chord_err = chord
                            worst_seg_mm = seg
                    prev_xy = (xm, ym)
                    prev_q = (tl, tr)
                    if include_samples:
                        row = {
                            "block_id": block_id,
                            "stroke_index": si,
                            "vertex_index": vi,
                            "pen_index": st["pen_index"],
                            "color": st["color"],
                            "kind": st["kind"],
                            "x_mm": round(xm, 4),
                            "y_mm": round(ym, 4),
                            "pressure": round(float(pr), 3),
                            "theta_left_rad": round(tl, 6),
                            "theta_right_rad": round(tr, 6),
                            "theta_left_deg": round(tl_deg, 4),
                            "theta_right_deg": round(tr_deg, 4),
                            "transmission_deg": round(gamma_deg, 3),
                        }
                if row is not None:
                    if include_widths and wv is not None:
                        row["width_mm"] = round(wv, 4)
                    rows.append(row)

    summary: dict[str, Any] = {
        "page": page["page"],
        "kinematics": kinematics,
        "offset_mm": [ox, oy],
        "strokes": stroke_count,
        "vertices": vertex_count,
    }
    if w_min <= w_max:
        summary["width_mm_range"] = [round(w_min, 4), round(w_max, 4)]
    if kinematics == "corexy":
        summary["steps_per_mm"] = steps_per_mm
        summary["a_range_mm"] = [round(a_min, 3), round(a_max, 3)] if vertex_count else [0.0, 0.0]
        summary["b_range_mm"] = [round(b_min, 3), round(b_max, 3)] if vertex_count else [0.0, 0.0]
    elif kinematics == "scara":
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
    elif kinematics == "polargraph":
        summary["frame"] = "top_beam_down"
        summary["motor_span_mm"] = motor_span_mm
        summary["steps_per_mm"] = steps_per_mm
        summary["left_cord_range_mm"] = (
            [round(ll_min, 3), round(ll_max, 3)] if vertex_count else [0.0, 0.0]
        )
        summary["right_cord_range_mm"] = (
            [round(lr_min, 3), round(lr_max, 3)] if vertex_count else [0.0, 0.0]
        )
        summary["tension_ratio_range"] = (
            [round(ten_min, 4), round(ten_max, 4)] if vertex_count else [0.0, 0.0]
        )
        summary["max_fk_error_mm"] = max_fk_err
        summary["max_chord_error_mm"] = round(max_chord_err, 6)
        summary["worst_segment_mm"] = round(worst_seg_mm, 4)
    else:
        summary["frame"] = "base_center_up"
        summary["base_span_mm"] = base_span_mm
        summary["l1_mm"] = l1
        summary["l2_mm"] = l2
        summary["assembly"] = "outward"
        summary["theta_left_range_deg"] = (
            [round(tl_min, 3), round(tl_max, 3)] if vertex_count else [0.0, 0.0]
        )
        summary["theta_right_range_deg"] = (
            [round(tr_min, 3), round(tr_max, 3)] if vertex_count else [0.0, 0.0]
        )
        summary["transmission_angle_range_deg"] = (
            [round(g_min, 3), round(g_max, 3)] if vertex_count else [0.0, 0.0]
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
        description=(
            "Offline CoreXY / 2-link SCARA / Polargraph / 5-bar parallel kinematics "
            "converter for panache-plotter v1 JSON."
        )
    )
    parser.add_argument("input", nargs="?", default="-", help="Path to .plotter.json or '-' for stdin")
    parser.add_argument(
        "--kinematics", choices=("corexy", "scara", "polargraph", "fivebar"), required=True
    )
    parser.add_argument("--page", type=int, default=1, help="1-based page number to convert (default: 1)")
    parser.add_argument("--offset-mm", default=None, help="Machine offset 'ox,oy' in mm")
    parser.add_argument("--steps-per-mm", type=float, default=80.0, help="CoreXY / Polargraph motor steps/mm")
    parser.add_argument(
        "--l1-mm",
        type=float,
        default=None,
        help="Proximal arm length in mm (default: 150 for scara, 160 for fivebar)",
    )
    parser.add_argument(
        "--l2-mm",
        type=float,
        default=None,
        help="Distal arm length in mm (default: 150 for scara, 200 for fivebar)",
    )
    parser.add_argument("--elbow", choices=("down", "up"), default="down", help="SCARA elbow branch")
    parser.add_argument(
        "--motor-span-mm",
        type=float,
        default=600.0,
        help="Polargraph top motor spacing D in mm (default: 600)",
    )
    parser.add_argument(
        "--base-span-mm",
        type=float,
        default=80.0,
        help="5-bar active shoulder motor spacing c in mm (default: 80)",
    )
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
        if not (math.isfinite(args.steps_per_mm) and 0.0 < args.steps_per_mm <= MAX_PARAM_MM):
            raise InputError(f"--steps-per-mm must be in (0, {MAX_PARAM_MM}]")
        if not (math.isfinite(args.motor_span_mm) and 2e-3 < args.motor_span_mm <= MAX_PARAM_MM):
            raise InputError(f"--motor-span-mm must be in (0.002, {MAX_PARAM_MM}]")
        if not (math.isfinite(args.base_span_mm) and 0.0 < args.base_span_mm <= MAX_PARAM_MM):
            raise InputError(f"--base-span-mm must be in (0, {MAX_PARAM_MM}]")
        l1 = (
            args.l1_mm
            if args.l1_mm is not None
            else (160.0 if args.kinematics == "fivebar" else 150.0)
        )
        l2 = (
            args.l2_mm
            if args.l2_mm is not None
            else (200.0 if args.kinematics == "fivebar" else 150.0)
        )
        if not (
            math.isfinite(l1)
            and 0.0 < l1 <= MAX_PARAM_MM
            and math.isfinite(l2)
            and 0.0 < l2 <= MAX_PARAM_MM
        ):
            raise InputError(f"--l1-mm and --l2-mm must be in (0, {MAX_PARAM_MM}]")
        if args.offset_mm is not None:
            offset = parse_offset(args.offset_mm)
        elif args.kinematics == "corexy":
            offset = (0.0, 0.0)
        elif args.kinematics == "scara":
            offset = (75.0, -105.0)
        elif args.kinematics == "polargraph":
            offset = (
                round((args.motor_span_mm - float(target["width_mm"])) * 0.5, 4),
                round(0.35 * args.motor_span_mm, 4),
            )
        else:
            offset = (round(-0.5 * float(target["width_mm"]), 4), 95.0)
        summary, rows = convert_page(
            target,
            args.kinematics,
            offset,
            args.steps_per_mm,
            l1,
            l2,
            args.elbow,
            include_samples=(args.output_format != "summary"),
            motor_span_mm=args.motor_span_mm,
            base_span_mm=args.base_span_mm,
            include_widths=(args.output_format == "jsonl"),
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
