#!/usr/bin/env python3
"""Offline AutoCAD DXF R12 (AC1009) safety, layer & bed-bounds preflight verifier.

Zero third-party dependencies (Python 3.10+ stdlib only). Strictly offline:
never opens serial ports, USB devices, or network sockets.

Validates 1:1 mm DXF exports for CAD/CAM bridges, Inkscape, LibreCAD, and DIY plotters:
- Strict group-code/value stream integrity (`E_ODD_PAIR_STREAM`,
  `E_INVALID_GROUP_CODE`, `E_MISSING_EOF`, `E_UNCLOSED_SECTION`).
- R12 `AC1009` compliance (`E_R12_VIOLATION` on group code 100 or R13+ entities
  like `LWPOLYLINE`/`SPLINE`/`MTEXT`/`HATCH`/`ELLIPSE`/`LEADER`, `W_LAYER_NAME`).
- Metric mm header checks (`$INSUNITS=4`, `$MEASUREMENT=1`;
  `W_NON_MM_UNITS` / `E_NON_MM_UNITS` under `--require-mm-units`).
- Safe parsing of `POLYLINE`+`VERTEX`(with bulge)+`SEQEND`, `LINE`, `POINT`,
  `CIRCLE`, and `ARC` (`E_UNCLOSED_POLYLINE`, `W_DEGENERATE_ENTITY`,
  `W_NONZERO_Z`, `W_NEGATIVE_ZERO`, `E_UNCONVERTED_TEXT`, `E_INVALID_ACI`).
- Skips `0_GUIDE` and frozen/off layers by default (override `0_GUIDE` with
  `--include-guide-layer`), verifies `$EXTMIN`/`$EXTMAX` against actual geometry
  (`W_EXTENTS_MISMATCH`), and checks `--bed-mm` envelope (`E_BED_BOUNDS`).
- Hardened against adversarial inputs: 24 MiB cap, `<= 64`-char finite floats,
  `<= 18`-digit integer parser, 120-char label truncation, entity/vertex caps,
  finite kinematics totals, and strict RFC 8259 JSON (`allow_nan=False`).
"""
from __future__ import annotations

import argparse
import json
import math
import re
import sys
from pathlib import Path
from typing import Any

MAX_INPUT_BYTES = 24 * 1024 * 1024
MAX_TOKEN_LEN = 64
MAX_INT_DIGITS = 18
MAX_ENTITIES = 250_000
MAX_VERTICES = 2_000_000
MAX_LABEL_LEN = 120
MAX_REPORT_ISSUES = 200
EPS_MM = 1e-3
EXTENTS_TOL_MM = 0.05

GUIDE_LAYER = "0_GUIDE"
R13_PLUS_ENTITIES = frozenset(
    {"LWPOLYLINE", "SPLINE", "MTEXT", "HATCH", "ELLIPSE", "LEADER", "MLEADER", "IMAGE"}
)
TEXT_ENTITIES = frozenset({"TEXT", "MTEXT", "ATTRIB", "ATTDEF"})
R12_LAYER_NAME_RE = re.compile(r"^[A-Z0-9_-]{1,31}$")
NEG_ZERO_RE = re.compile(r"^\s*-\s*0+(?:\.0+)?(?:[eE][+-]?\d+)?\s*$")
INT_RE = re.compile(r"^[+-]?\d+$")


class CliError(ValueError):
    """Raised when CLI arguments or input bounds are invalid."""


class CoordError(ValueError):
    """Raised when a numeric DXF token is oversized, malformed, or non-finite."""


def _trunc(text: str, limit: int = MAX_LABEL_LEN) -> str:
    clean = "".join(ch if ch.isprintable() else "?" for ch in text)
    if len(clean) <= limit:
        return clean
    return clean[: max(0, limit - 3)] + "..."


def _safe_float(token: str, ctx: str = "number") -> float:
    tok = token.strip()
    if not tok or len(tok) > MAX_TOKEN_LEN:
        raise CoordError(f"invalid {ctx} token length ({len(tok)} chars)")
    try:
        val = float(tok)
    except ValueError as exc:
        raise CoordError(f"non-numeric {ctx}: {_trunc(tok, 40)!r}") from exc
    if not math.isfinite(val):
        raise CoordError(f"non-finite {ctx}: {_trunc(tok, 40)!r}")
    return val


def _safe_int(token: str, ctx: str = "integer") -> int:
    tok = token.strip()
    if not INT_RE.match(tok):
        raise CoordError(f"non-integer {ctx}: {_trunc(tok, 40)!r}")
    sign = -1 if tok.startswith("-") else 1
    digits = tok.lstrip("+-").lstrip("0") or "0"
    if len(digits) > MAX_INT_DIGITS:
        raise CoordError(f"oversized {ctx} ({len(digits)} digits)")
    return sign * int(digits)


def _positive_finite_arg(raw: str, name: str) -> float:
    try:
        val = _safe_float(raw, name)
    except CoordError as exc:
        raise CliError(f"{name} invalid: {exc}") from exc
    if not (math.isfinite(val) and val > 0.0):
        raise CliError(f"{name} must be finite and > 0, got {raw!r}")
    return val


def _parse_bed(raw: str) -> tuple[float, float]:
    sep = "," if "," in raw else ("x" if "x" in raw else ("X" if "X" in raw else None))
    if sep is None:
        raise CliError(f"--bed-mm must be W,H or WxH (e.g. 210,297), got {raw!r}")
    parts = raw.split(sep)
    if len(parts) != 2:
        raise CliError(f"--bed-mm must have exactly two numbers, got {raw!r}")
    try:
        w = _safe_float(parts[0].strip(), "bed width")
        h = _safe_float(parts[1].strip(), "bed height")
    except CoordError as exc:
        raise CliError(str(exc)) from exc
    if not (10.0 <= w <= 10_000.0 and 10.0 <= h <= 10_000.0):
        raise CliError(f"--bed-mm values must be in [10, 10000] mm, got {raw!r}")
    return (w, h)


def _round4(val: float) -> float:
    r = round(val, 4)
    return 0.0 if r == 0.0 else r


def _trapezoid_seconds(dist_mm: float, speed_mm_s: float, accel_mm_s2: float) -> float:
    if dist_mm <= 0.0 or speed_mm_s <= 0.0:
        return 0.0
    d_ramp = (speed_mm_s * speed_mm_s) / accel_mm_s2
    if dist_mm >= d_ramp:
        return (dist_mm - d_ramp) / speed_mm_s + 2.0 * (speed_mm_s / accel_mm_s2)
    return 2.0 * math.sqrt(dist_mm / accel_mm_s2)


def _bulge_arc_points(
    p0: tuple[float, float], p1: tuple[float, float], bulge: float
) -> list[tuple[float, float]]:
    """Expand a DXF VERTEX bulge segment into intermediate points (excluding p0, including p1)."""
    if abs(bulge) < 1e-9:
        return [p1]
    dx = p1[0] - p0[0]
    dy = p1[1] - p0[1]
    chord = math.hypot(dx, dy)
    if not math.isfinite(chord) or chord < 1e-9:
        return [p1]
    theta = 4.0 * math.atan(bulge)
    sin_half = math.sin(theta / 2.0)
    if abs(sin_half) < 1e-9:
        return [p1]
    radius = chord / (2.0 * sin_half)
    # Signed center offset perpendicular to chord.
    half_chord = chord / 2.0
    dist_c = half_chord / math.tan(theta / 2.0)
    mx = (p0[0] + p1[0]) / 2.0
    my = (p0[1] + p1[1]) / 2.0
    nx = -dy / chord
    ny = dx / chord
    cx = mx + nx * dist_c
    cy = my + ny * dist_c
    a0 = math.atan2(p0[1] - cy, p0[0] - cx)
    steps = max(4, min(64, int(math.ceil(abs(theta) / (math.pi / 16.0)))))
    pts: list[tuple[float, float]] = []
    abs_r = abs(radius)
    for k in range(1, steps):
        ang = a0 + theta * (k / steps)
        px = cx + abs_r * math.cos(ang)
        py = cy + abs_r * math.sin(ang)
        if not (math.isfinite(px) and math.isfinite(py)):
            raise CoordError("bulge arc produced non-finite coordinate")
        pts.append((px, py))
    pts.append(p1)
    return pts


def _sample_arc(
    cx: float, cy: float, radius: float, start_deg: float, end_deg: float, max_steps: int = 64
) -> list[tuple[float, float]]:
    if not (math.isfinite(radius) and radius > 0.0):
        raise CoordError(f"invalid arc/circle radius: {radius}")
    if not (math.isfinite(start_deg) and math.isfinite(end_deg) and abs(start_deg) <= 1e6 and abs(end_deg) <= 1e6):
        raise CoordError("arc start/end angle out of supported range")
    sweep = (end_deg - start_deg) % 360.0
    if sweep <= 1e-9:
        sweep = 360.0
    if not math.isfinite(sweep):
        raise CoordError("invalid arc sweep angle")
    steps = max(4, min(max_steps, int(math.ceil(sweep / 11.25))))
    pts: list[tuple[float, float]] = []
    for k in range(steps + 1):
        ang = math.radians(start_deg + sweep * (k / steps))
        px = cx + radius * math.cos(ang)
        py = cy + radius * math.sin(ang)
        if not (math.isfinite(px) and math.isfinite(py)):
            raise CoordError("arc/circle produced non-finite coordinate")
        pts.append((px, py))
    return pts


def analyze_dxf(
    text: str,
    *,
    bed_mm: tuple[float, float] = (210.0, 297.0),
    allow_negative: bool = False,
    require_r12: bool = False,
    require_mm_units: bool = False,
    include_guide_layer: bool = False,
    rapid_mm_s: float = 120.0,
    draw_mm_s: float = 45.0,
    accel_mm_s2: float = 800.0,
) -> dict[str, Any]:
    errors: list[dict[str, str]] = []
    warnings: list[dict[str, str]] = []
    seen_warn_codes: dict[str, int] = {}

    def add_err(code: str, message: str) -> None:
        if len(errors) < MAX_REPORT_ISSUES:
            errors.append({"code": code, "message": _trunc(message, 240)})

    def add_warn(code: str, message: str, cap: int = 5) -> None:
        cnt = seen_warn_codes.get(code, 0) + 1
        seen_warn_codes[code] = cnt
        if cnt <= cap and len(warnings) < MAX_REPORT_ISSUES:
            warnings.append({"code": code, "message": _trunc(message, 240)})

    def make_report() -> dict[str, Any]:
        return {
            "ok": len(errors) == 0,
            "acadver": None,
            "insunits": None,
            "measurement": None,
            "is_r12": False,
            "metric_mm_units": False,
            "bed_mm": [_round4(bed_mm[0]), _round4(bed_mm[1])],
            "limits_mm": None,
            "header_extents_mm": None,
            "bbox_mm": None,
            "stroke_count": 0,
            "vertex_count": 0,
            "pen_down_mm": 0.0,
            "pen_up_mm": 0.0,
            "estimated_seconds": 0.0,
            "pen_layers": [],
            "skipped_layers": [],
            "errors": errors,
            "warnings": warnings,
        }

    # Normalize CRLF -> LF; reject lone CR as malformed pair stream.
    normalized = text.replace("\r\n", "\n")
    if "\r" in normalized:
        add_err("E_ODD_PAIR_STREAM", "stray CR character detected in DXF line stream")
        normalized = normalized.replace("\r", "\n")

    lines = normalized.split("\n")
    if lines and lines[-1] == "":
        lines.pop()
    if not lines:
        add_err("E_MISSING_EOF", "empty DXF input")
        return make_report()
    if len(lines) % 2 != 0:
        add_err("E_ODD_PAIR_STREAM", f"odd number of lines ({len(lines)}); DXF requires code/value pairs")
        lines.pop()

    pairs: list[tuple[int, str]] = []
    bad_group_codes = 0
    neg_zero_count = 0
    for idx in range(0, len(lines), 2):
        raw_code = lines[idx]
        raw_val = lines[idx + 1]
        try:
            code = _safe_int(raw_code, "group code")
        except CoordError as exc:
            bad_group_codes += 1
            if bad_group_codes <= 5:
                add_err("E_INVALID_GROUP_CODE", f"pair {idx // 2 + 1}: {exc}")
            continue
        if not (0 <= code <= 1071):
            bad_group_codes += 1
            if bad_group_codes <= 5:
                add_err("E_INVALID_GROUP_CODE", f"pair {idx // 2 + 1}: group code {code} outside 0..=1071")
            continue
        pairs.append((code, raw_val.strip()))

    if not pairs or pairs[-1] != (0, "EOF"):
        add_err("E_MISSING_EOF", "DXF stream must terminate with group code 0 / value EOF")

    header: dict[str, list[tuple[int, str]]] = {}
    layers_meta: dict[str, dict[str, Any]] = {}
    skipped_layers_set: list[str] = []

    def mark_skipped(name: str) -> None:
        short = _trunc(name)
        if short not in skipped_layers_set:
            skipped_layers_set.append(short)

    # First pass over sections to extract HEADER and TABLES/LAYER before validating ENTITIES.
    section: str | None = None
    table: str | None = None
    entity_pairs: list[tuple[int, str]] = []
    saw_code_100 = 0
    i = 0
    end_idx = len(pairs) - (1 if pairs and pairs[-1] == (0, "EOF") else 0)
    while i < end_idx:
        code, val = pairs[i]
        if code == 100:
            saw_code_100 += 1
        if code == 0 and val == "SECTION":
            if section is not None:
                add_err("E_UNCLOSED_SECTION", f"nested SECTION started before ENDSEC for {section}")
            if i + 1 < end_idx and pairs[i + 1][0] == 2:
                section = pairs[i + 1][1].upper()
                i += 2
                continue
            add_err("E_UNCLOSED_SECTION", "SECTION missing group code 2 name")
            i += 1
            continue
        if code == 0 and val == "ENDSEC":
            if section is None:
                add_err("E_UNCLOSED_SECTION", "unexpected ENDSEC outside any SECTION")
            if table is not None:
                add_err("E_UNCLOSED_SECTION", f"TABLE {table} missing ENDTAB before ENDSEC")
                table = None
            section = None
            i += 1
            continue
        if section == "HEADER":
            if code == 9:
                var = val.upper()
                i += 1
                vals: list[tuple[int, str]] = []
                while i < end_idx and pairs[i][0] not in (0, 9):
                    if pairs[i][0] == 100:
                        saw_code_100 += 1
                    vals.append(pairs[i])
                    i += 1
                header[var] = vals
                continue
            i += 1
            continue
        if section == "TABLES":
            if code == 0 and val == "TABLE":
                if table is not None:
                    add_err("E_UNCLOSED_SECTION", f"nested TABLE before ENDTAB for {table}")
                if i + 1 < end_idx and pairs[i + 1][0] == 2:
                    table = pairs[i + 1][1].upper()
                    i += 2
                    continue
                add_err("E_UNCLOSED_SECTION", "TABLE missing group code 2 name")
                i += 1
                continue
            if code == 0 and val == "ENDTAB":
                if table is None:
                    add_err("E_UNCLOSED_SECTION", "unexpected ENDTAB outside TABLE")
                table = None
                i += 1
                continue
            if table == "LAYER" and code == 0 and val == "LAYER":
                i += 1
                l_name = ""
                l_aci: int | None = 7
                l_flags = 0
                while i < end_idx and pairs[i][0] != 0:
                    c, v = pairs[i]
                    if c == 100:
                        saw_code_100 += 1
                    elif c == 2:
                        l_name = v
                    elif c == 62:
                        try:
                            l_aci = _safe_int(v, "layer ACI")
                        except CoordError as exc:
                            add_err("E_INVALID_ACI", f"layer {_trunc(l_name)}: {exc}")
                            l_aci = None
                    elif c == 70:
                        try:
                            l_flags = _safe_int(v, "layer flag")
                        except CoordError:
                            add_warn("W_DEGENERATE_ENTITY", f"layer {_trunc(l_name)}: invalid flag 70")
                    i += 1
                if l_aci is not None:
                    if l_aci == 0 or abs(l_aci) > 255:
                        add_err("E_INVALID_ACI", f"layer {_trunc(l_name)}: ACI {l_aci} outside 1..=255")
                if l_name:
                    layers_meta[l_name.upper()] = {
                        "raw_name": l_name,
                        "aci": abs(l_aci) if l_aci is not None else 7,
                        "off": l_aci is not None and l_aci < 0,
                        "frozen": bool(l_flags & 1),
                    }
                continue
            i += 1
            continue
        if section == "ENTITIES":
            entity_pairs.append((code, val))
            i += 1
            continue
        i += 1

    if section is not None:
        add_err("E_UNCLOSED_SECTION", f"SECTION {section} missing ENDSEC before EOF")
    if table is not None:
        add_err("E_UNCLOSED_SECTION", f"TABLE {table} missing ENDTAB before EOF")

    acadver: str | None = None
    if "$ACADVER" in header:
        for c, v in header["$ACADVER"]:
            if c == 1:
                acadver = v.upper()
                break
    is_r12 = acadver == "AC1009"
    enforce_r12 = require_r12 or is_r12

    if require_r12 and not is_r12:
        add_err(
            "E_R12_VIOLATION",
            f"expected $ACADVER=AC1009 (R12), got {_trunc(acadver) if acadver else 'missing'}",
        )
    elif acadver is not None and not is_r12:
        add_warn("W_MODERN_DXF", f"$ACADVER is {_trunc(acadver)}; strict R12 plotters prefer AC1009")

    if saw_code_100 > 0:
        if enforce_r12:
            add_err("E_R12_VIOLATION", f"found {saw_code_100} subclass marker group code(s) 100 forbidden in R12 AC1009")
        else:
            add_warn("W_MODERN_DXF", f"found {saw_code_100} group code 100 marker(s) (R13+)")

    # Validate R12 layer naming conventions.
    if enforce_r12:
        for info in layers_meta.values():
            raw_name = info["raw_name"]
            if not R12_LAYER_NAME_RE.match(raw_name):
                add_warn(
                    "W_LAYER_NAME",
                    f"layer {_trunc(raw_name)!r} violates R12 naming ([A-Z0-9_-], <=31 chars)",
                )

    insunits: int | None = None
    if "$INSUNITS" in header:
        for c, v in header["$INSUNITS"]:
            if c == 70:
                try:
                    insunits = _safe_int(v, "$INSUNITS")
                except CoordError as exc:
                    add_err("E_INVALID_COORD", f"$INSUNITS invalid: {exc}")
                break
    measurement: int | None = None
    if "$MEASUREMENT" in header:
        for c, v in header["$MEASUREMENT"]:
            if c == 70:
                try:
                    measurement = _safe_int(v, "$MEASUREMENT")
                except CoordError as exc:
                    add_err("E_INVALID_COORD", f"$MEASUREMENT invalid: {exc}")
                break

    metric_mm_units = insunits == 4 and measurement == 1
    if not metric_mm_units:
        msg = (
            f"expected metric mm headers ($INSUNITS=4, $MEASUREMENT=1), "
            f"got $INSUNITS={insunits}, $MEASUREMENT={measurement}"
        )
        if require_mm_units:
            add_err("E_NON_MM_UNITS", msg)
        else:
            add_warn("W_NON_MM_UNITS", msg)

    def parse_header_xy(var_name: str) -> tuple[float, float] | None:
        items = header.get(var_name)
        if not items:
            return None
        hx = hy = None
        for c, v in items:
            if c in (10, 20):
                if NEG_ZERO_RE.match(v):
                    nonlocal neg_zero_count
                    neg_zero_count += 1
                try:
                    fv = _safe_float(v, f"{var_name}:{c}")
                except CoordError as exc:
                    add_err("E_INVALID_COORD", f"{var_name} invalid: {exc}")
                    return None
                if c == 10:
                    hx = fv
                else:
                    hy = fv
        if hx is None or hy is None:
            return None
        return (hx, hy)

    ext_min_h = parse_header_xy("$EXTMIN")
    ext_max_h = parse_header_xy("$EXTMAX")
    lim_min_h = parse_header_xy("$LIMMIN")
    lim_max_h = parse_header_xy("$LIMMAX")
    header_extents_mm = (
        [_round4(ext_min_h[0]), _round4(ext_min_h[1]), _round4(ext_max_h[0]), _round4(ext_max_h[1])]
        if ext_min_h is not None and ext_max_h is not None
        else None
    )
    limits_mm = (
        [_round4(lim_min_h[0]), _round4(lim_min_h[1]), _round4(lim_max_h[0]), _round4(lim_max_h[1])]
        if lim_min_h is not None and lim_max_h is not None
        else None
    )

    def is_layer_skipped(layer_name: str) -> bool:
        if layer_name.upper() == GUIDE_LAYER and not include_guide_layer:
            mark_skipped(layer_name)
            return True
        meta = layers_meta.get(layer_name.upper())
        if meta is not None and (meta["off"] or meta["frozen"]):
            mark_skipped(layer_name)
            return True
        return False

    def parse_coord(val: str, ctx: str) -> float:
        nonlocal neg_zero_count
        if NEG_ZERO_RE.match(val):
            neg_zero_count += 1
        return _safe_float(val, ctx)

    all_ext = [math.inf, math.inf, -math.inf, -math.inf]
    plot_bbox = [math.inf, math.inf, -math.inf, -math.inf]
    pen_layer_stats: dict[str, dict[str, Any]] = {}
    stroke_count = 0
    vertex_count = 0
    pen_down_mm = 0.0
    pen_up_mm = 0.0
    est_seconds = 0.0
    cur_pos: tuple[float, float] = (0.0, 0.0)
    bed_overflow_reported = False
    neg_coord_reported = False
    entity_count = 0
    total_vertices_seen = 0
    vertex_limit_hit = False

    def touch_all_ext(pts: list[tuple[float, float]]) -> None:
        for px, py in pts:
            if px < all_ext[0]:
                all_ext[0] = px
            if py < all_ext[1]:
                all_ext[1] = py
            if px > all_ext[2]:
                all_ext[2] = px
            if py > all_ext[3]:
                all_ext[3] = py

    def record_stroke(layer_name: str, pts: list[tuple[float, float]], closed: bool = False) -> None:
        nonlocal stroke_count, vertex_count, pen_down_mm, pen_up_mm, est_seconds
        nonlocal cur_pos, bed_overflow_reported, neg_coord_reported, total_vertices_seen, vertex_limit_hit
        if not pts:
            return
        touch_all_ext(pts)
        if is_layer_skipped(layer_name):
            return
        if len(pts) < 2:
            return
        total_vertices_seen += len(pts)
        if total_vertices_seen > MAX_VERTICES:
            vertex_limit_hit = True
            add_err("E_INVALID_COORD", f"vertex count exceeds safety limit ({MAX_VERTICES})")
            return

        work_pts = list(pts)
        if closed and len(work_pts) >= 3:
            if math.hypot(work_pts[0][0] - work_pts[-1][0], work_pts[0][1] - work_pts[-1][1]) > 1e-6:
                work_pts.append(work_pts[0])

        for px, py in work_pts:
            if not (math.isfinite(px) and math.isfinite(py)):
                add_err("E_INVALID_COORD", "non-finite stroke vertex coordinate")
                return
            if px < plot_bbox[0]:
                plot_bbox[0] = px
            if py < plot_bbox[1]:
                plot_bbox[1] = py
            if px > plot_bbox[2]:
                plot_bbox[2] = px
            if py > plot_bbox[3]:
                plot_bbox[3] = py
            if not allow_negative and (px < -EPS_MM or py < -EPS_MM) and not neg_coord_reported:
                neg_coord_reported = True
                add_err(
                    "E_BED_BOUNDS",
                    f"negative coordinate ({px:.3f}, {py:.3f}) mm outside origin; pass --allow-negative if intentional",
                )
            if (px > bed_mm[0] + EPS_MM or py > bed_mm[1] + EPS_MM) and not bed_overflow_reported:
                bed_overflow_reported = True
                add_err(
                    "E_BED_BOUNDS",
                    f"coordinate ({px:.3f}, {py:.3f}) mm exceeds bed ({bed_mm[0]:.1f}, {bed_mm[1]:.1f}) mm",
                )

        air = math.hypot(work_pts[0][0] - cur_pos[0], work_pts[0][1] - cur_pos[1])
        if not math.isfinite(air) or not math.isfinite(pen_up_mm + air):
            add_err("E_INVALID_COORD", "pen-up travel distance overflow")
            return
        pen_up_mm += air
        est_up = _trapezoid_seconds(air, rapid_mm_s, accel_mm_s2)

        down = 0.0
        for (ax, ay), (bx, by) in zip(work_pts, work_pts[1:]):
            seg = math.hypot(bx - ax, by - ay)
            if not math.isfinite(seg) or not math.isfinite(down + seg):
                add_err("E_INVALID_COORD", "pen-down segment length overflow")
                return
            down += seg
        if not math.isfinite(pen_down_mm + down):
            add_err("E_INVALID_COORD", "total pen-down length overflow")
            return
        est_down = _trapezoid_seconds(down, draw_mm_s, accel_mm_s2)
        if not (math.isfinite(est_up) and math.isfinite(est_down) and math.isfinite(est_seconds + est_up + est_down)):
            add_err("E_INVALID_COORD", "estimated plot time overflow")
            return

        pen_down_mm += down
        est_seconds += est_up + est_down
        cur_pos = work_pts[-1]
        stroke_count += 1
        vertex_count += len(pts)

        short = _trunc(layer_name)
        meta = layers_meta.get(layer_name.upper())
        aci = meta["aci"] if meta is not None else 7
        bucket = pen_layer_stats.setdefault(
            layer_name.upper(), {"name": short, "aci": aci, "strokes": 0, "pen_down_mm": 0.0}
        )
        bucket["strokes"] += 1
        bucket["pen_down_mm"] += down

    # Parse ENTITIES stream.
    j = 0
    while j < len(entity_pairs):
        if vertex_limit_hit:
            break
        code, val = entity_pairs[j]
        if code != 0:
            j += 1
            continue
        etype = val.upper()
        j += 1
        entity_count += 1
        if entity_count > MAX_ENTITIES:
            add_err("E_INVALID_COORD", f"entity count exceeds safety limit ({MAX_ENTITIES})")
            break

        if etype == "POLYLINE":
            layer = "0"
            flags = 0
            while j < len(entity_pairs) and entity_pairs[j][0] != 0:
                c, v = entity_pairs[j]
                if c == 8:
                    layer = v
                elif c == 70:
                    try:
                        flags = _safe_int(v, "POLYLINE flag")
                    except CoordError as exc:
                        add_err("E_INVALID_COORD", f"POLYLINE flag invalid: {exc}")
                elif c == 62:
                    try:
                        ec = _safe_int(v, "entity ACI")
                        if ec < 0 or ec > 256:
                            add_err("E_INVALID_ACI", f"POLYLINE ACI {ec} out of range")
                    except CoordError as exc:
                        add_err("E_INVALID_ACI", str(exc))
                j += 1
            if flags & (16 | 64):
                add_warn("W_UNSUPPORTED_ENTITY", f"POLYLINE 3D mesh flag={flags} skipped")
                while j < len(entity_pairs):
                    if entity_pairs[j][0] == 0:
                        sub = entity_pairs[j][1].upper()
                        if sub == "SEQEND":
                            j += 1
                            while j < len(entity_pairs) and entity_pairs[j][0] != 0:
                                j += 1
                            break
                        if sub != "VERTEX":
                            add_err("E_UNCLOSED_POLYLINE", "POLYLINE missing SEQEND")
                            break
                    j += 1
                continue

            raw_verts: list[tuple[float, float, float]] = []
            closed = bool(flags & 1)
            found_seqend = False
            while j < len(entity_pairs):
                if entity_pairs[j][0] != 0:
                    j += 1
                    continue
                sub = entity_pairs[j][1].upper()
                if sub == "VERTEX":
                    j += 1
                    vx = vy = vz = bulge = 0.0
                    has_x = has_y = False
                    coord_ok = True
                    while j < len(entity_pairs) and entity_pairs[j][0] != 0:
                        c, v = entity_pairs[j]
                        try:
                            if c == 10:
                                vx = parse_coord(v, "VERTEX X")
                                has_x = True
                            elif c == 20:
                                vy = parse_coord(v, "VERTEX Y")
                                has_y = True
                            elif c == 30:
                                vz = parse_coord(v, "VERTEX Z")
                                if abs(vz) > 1e-4:
                                    add_warn("W_NONZERO_Z", f"VERTEX has non-zero Z={vz:.4f} mm")
                            elif c == 42:
                                bulge = parse_coord(v, "VERTEX bulge")
                        except CoordError as exc:
                            add_err("E_INVALID_COORD", f"VERTEX coordinate error: {exc}")
                            coord_ok = False
                        j += 1
                    if coord_ok and has_x and has_y:
                        raw_verts.append((vx, vy, bulge))
                    elif coord_ok:
                        add_warn("W_DEGENERATE_ENTITY", "VERTEX missing X or Y coordinate")
                    if total_vertices_seen + len(raw_verts) > MAX_VERTICES:
                        vertex_limit_hit = True
                        add_err("E_INVALID_COORD", f"vertex count exceeds safety limit ({MAX_VERTICES})")
                        break
                    continue
                if sub == "SEQEND":
                    found_seqend = True
                    j += 1
                    while j < len(entity_pairs) and entity_pairs[j][0] != 0:
                        j += 1
                    break
                break
            if vertex_limit_hit:
                break
            if not found_seqend:
                add_err("E_UNCLOSED_POLYLINE", f"POLYLINE on layer {_trunc(layer)!r} missing SEQEND")
            if len(raw_verts) < 2:
                add_warn("W_DEGENERATE_ENTITY", f"POLYLINE on layer {_trunc(layer)!r} has < 2 vertices")
                if raw_verts:
                    touch_all_ext([(raw_verts[0][0], raw_verts[0][1])])
                continue
            pts: list[tuple[float, float]] = [(raw_verts[0][0], raw_verts[0][1])]
            try:
                for k in range(len(raw_verts) - 1):
                    p0 = (raw_verts[k][0], raw_verts[k][1])
                    p1 = (raw_verts[k + 1][0], raw_verts[k + 1][1])
                    pts.extend(_bulge_arc_points(p0, p1, raw_verts[k][2]))
                    if total_vertices_seen + len(pts) > MAX_VERTICES:
                        vertex_limit_hit = True
                        raise CoordError(f"expanded bulge polyline exceeds safety limit ({MAX_VERTICES} vertices)")
                if closed and abs(raw_verts[-1][2]) >= 1e-9:
                    pts.extend(
                        _bulge_arc_points(
                            (raw_verts[-1][0], raw_verts[-1][1]),
                            (raw_verts[0][0], raw_verts[0][1]),
                            raw_verts[-1][2],
                        )
                    )
                    if total_vertices_seen + len(pts) > MAX_VERTICES:
                        vertex_limit_hit = True
                        raise CoordError(f"expanded bulge polyline exceeds safety limit ({MAX_VERTICES} vertices)")
                    closed = False
            except CoordError as exc:
                add_err("E_INVALID_COORD", f"POLYLINE bulge error: {exc}")
                continue
            record_stroke(layer, pts, closed=closed)
            continue

        # Single-block entity fields.
        fields: list[tuple[int, str]] = []
        while j < len(entity_pairs) and entity_pairs[j][0] != 0:
            fields.append(entity_pairs[j])
            j += 1

        layer = "0"
        for c, v in fields:
            if c == 8:
                layer = v
            elif c == 62:
                try:
                    ec = _safe_int(v, "entity ACI")
                    if ec < 0 or ec > 256:
                        add_err("E_INVALID_ACI", f"{etype} ACI {ec} out of range")
                except CoordError as exc:
                    add_err("E_INVALID_ACI", str(exc))

        if etype in TEXT_ENTITIES:
            add_err("E_UNCONVERTED_TEXT", f"unconverted {etype} entity on layer {_trunc(layer)!r}; convert text to polylines")
            if etype == "MTEXT" and enforce_r12:
                add_err("E_R12_VIOLATION", "MTEXT is not valid in strict DXF R12 AC1009")
            continue

        if etype in R13_PLUS_ENTITIES:
            if enforce_r12:
                add_err("E_R12_VIOLATION", f"{etype} entity is not valid in strict DXF R12 AC1009")
            else:
                add_warn("W_UNSUPPORTED_ENTITY", f"{etype} entity skipped by R12-focused preflight")
            continue

        try:
            if etype == "LINE":
                ax = ay = bx = by = az = bz = 0.0
                for c, v in fields:
                    if c == 10:
                        ax = parse_coord(v, "LINE X1")
                    elif c == 20:
                        ay = parse_coord(v, "LINE Y1")
                    elif c == 30:
                        az = parse_coord(v, "LINE Z1")
                    elif c == 11:
                        bx = parse_coord(v, "LINE X2")
                    elif c == 21:
                        by = parse_coord(v, "LINE Y2")
                    elif c == 31:
                        bz = parse_coord(v, "LINE Z2")
                if abs(az) > 1e-4 or abs(bz) > 1e-4:
                    add_warn("W_NONZERO_Z", f"LINE has non-zero Z ({az:.4f}, {bz:.4f}) mm")
                record_stroke(layer, [(ax, ay), (bx, by)], closed=False)
            elif etype == "POINT":
                px = py = pz = 0.0
                for c, v in fields:
                    if c == 10:
                        px = parse_coord(v, "POINT X")
                    elif c == 20:
                        py = parse_coord(v, "POINT Y")
                    elif c == 30:
                        pz = parse_coord(v, "POINT Z")
                if abs(pz) > 1e-4:
                    add_warn("W_NONZERO_Z", f"POINT has non-zero Z={pz:.4f} mm")
                touch_all_ext([(px, py)])
                record_stroke(layer, [(px, py), (px, py)], closed=False)
            elif etype == "CIRCLE":
                cx = cy = cz = r = 0.0
                for c, v in fields:
                    if c == 10:
                        cx = parse_coord(v, "CIRCLE X")
                    elif c == 20:
                        cy = parse_coord(v, "CIRCLE Y")
                    elif c == 30:
                        cz = parse_coord(v, "CIRCLE Z")
                    elif c == 40:
                        r = parse_coord(v, "CIRCLE radius")
                if abs(cz) > 1e-4:
                    add_warn("W_NONZERO_Z", f"CIRCLE has non-zero Z={cz:.4f} mm")
                if r <= 0.0:
                    add_warn("W_DEGENERATE_ENTITY", f"CIRCLE has non-positive radius {r}")
                else:
                    pts = _sample_arc(cx, cy, r, 0.0, 360.0, max_steps=32)
                    record_stroke(layer, pts, closed=False)
            elif etype == "ARC":
                cx = cy = cz = r = a0 = 0.0
                a1 = 360.0
                for c, v in fields:
                    if c == 10:
                        cx = parse_coord(v, "ARC X")
                    elif c == 20:
                        cy = parse_coord(v, "ARC Y")
                    elif c == 30:
                        cz = parse_coord(v, "ARC Z")
                    elif c == 40:
                        r = parse_coord(v, "ARC radius")
                    elif c == 50:
                        a0 = parse_coord(v, "ARC start angle")
                    elif c == 51:
                        a1 = parse_coord(v, "ARC end angle")
                if abs(cz) > 1e-4:
                    add_warn("W_NONZERO_Z", f"ARC has non-zero Z={cz:.4f} mm")
                if r <= 0.0:
                    add_warn("W_DEGENERATE_ENTITY", f"ARC has non-positive radius {r}")
                else:
                    pts = _sample_arc(cx, cy, r, a0, a1, max_steps=64)
                    record_stroke(layer, pts, closed=False)
            elif etype == "SEQEND":
                add_err("E_UNCLOSED_POLYLINE", "orphan SEQEND without matching POLYLINE")
            elif etype == "VERTEX":
                add_err("E_UNCLOSED_POLYLINE", "orphan VERTEX outside POLYLINE")
            else:
                add_warn("W_UNSUPPORTED_ENTITY", f"unsupported DXF entity {etype} skipped")
        except CoordError as exc:
            add_err("E_INVALID_COORD", f"{etype} coordinate error: {exc}")

    if neg_zero_count > 0:
        add_warn("W_NEGATIVE_ZERO", f"found {neg_zero_count} negative-zero coordinate token(s) (-0.0/-0.0000)")

    # Validate $EXTMIN/$EXTMAX against actual entity extents (including skipped guide entities).
    if ext_min_h is not None and ext_max_h is not None and math.isfinite(all_ext[0]):
        diffs = [
            abs(ext_min_h[0] - all_ext[0]),
            abs(ext_min_h[1] - all_ext[1]),
            abs(ext_max_h[0] - all_ext[2]),
            abs(ext_max_h[1] - all_ext[3]),
        ]
        max_diff = max(diffs)
        if not math.isfinite(max_diff) or max_diff > EXTENTS_TOL_MM:
            add_warn(
                "W_EXTENTS_MISMATCH",
                f"header $EXTMIN/$EXTMAX drifts {max_diff:.3f} mm from entity extents",
            )

    if stroke_count == 0 and not errors:
        add_warn("W_EMPTY_PLOT", "no plottable vector strokes remained after layer filtering")

    pen_layers = [
        {
            "name": v["name"],
            "aci": v["aci"],
            "strokes": v["strokes"],
            "pen_down_mm": _round4(v["pen_down_mm"]),
        }
        for v in sorted(pen_layer_stats.values(), key=lambda x: x["name"])
    ]

    return {
        "ok": len(errors) == 0,
        "acadver": acadver,
        "insunits": insunits,
        "measurement": measurement,
        "is_r12": is_r12,
        "metric_mm_units": metric_mm_units,
        "bed_mm": [_round4(bed_mm[0]), _round4(bed_mm[1])],
        "limits_mm": limits_mm,
        "header_extents_mm": header_extents_mm,
        "bbox_mm": (
            [_round4(v) for v in plot_bbox] if stroke_count > 0 and math.isfinite(plot_bbox[0]) else None
        ),
        "stroke_count": stroke_count,
        "vertex_count": vertex_count,
        "pen_down_mm": _round4(pen_down_mm),
        "pen_up_mm": _round4(pen_up_mm),
        "estimated_seconds": _round4(est_seconds),
        "pen_layers": pen_layers,
        "skipped_layers": skipped_layers_set,
        "errors": errors,
        "warnings": warnings,
    }


def _format_summary(report: dict[str, Any]) -> str:
    status = "PASS" if report["ok"] else "FAIL"
    out = [f"DXF Preflight: {status}"]
    out.append(
        f"Version: {report['acadver'] or 'missing'} (R12={report['is_r12']}), "
        f"units=$INSUNITS={report['insunits']}/$MEASUREMENT={report['measurement']} (mm={report['metric_mm_units']})"
    )
    out.append(
        f"Strokes: {report['stroke_count']}, vertices={report['vertex_count']}, "
        f"pen_down={report['pen_down_mm']:.2f} mm, pen_up={report['pen_up_mm']:.2f} mm, "
        f"est={report['estimated_seconds']:.1f} s"
    )
    if report["bbox_mm"] is not None:
        b = report["bbox_mm"]
        out.append(
            f"BBox: [{b[0]:.3f}..{b[2]:.3f}, {b[1]:.3f}..{b[3]:.3f}] mm "
            f"(bed={report['bed_mm'][0]:.1f} x {report['bed_mm'][1]:.1f} mm)"
        )
    if report["pen_layers"]:
        parts = [f"{p['name']}(ACI {p['aci']}, {p['strokes']}st/{p['pen_down_mm']:.1f}mm)" for p in report["pen_layers"]]
        out.append("Pen layers: " + ", ".join(parts))
    if report["skipped_layers"]:
        out.append("Skipped layers: " + ", ".join(report["skipped_layers"]))
    if report["errors"]:
        out.append(f"Errors ({len(report['errors'])}):")
        for item in report["errors"][:20]:
            out.append(f"  [{item['code']}] {item['message']}")
    if report["warnings"]:
        out.append(f"Warnings ({len(report['warnings'])}):")
        for item in report["warnings"][:20]:
            out.append(f"  [{item['code']}] {item['message']}")
    return "\n".join(out) + "\n"


def _read_bounded_bytes(path_arg: str) -> bytes:
    if path_arg == "-":
        data = sys.stdin.buffer.read(MAX_INPUT_BYTES + 1)
    else:
        path = Path(path_arg)
        if not path.is_file():
            raise CliError(f"Input file not found: {path_arg}")
        with path.open("rb") as fh:
            data = fh.read(MAX_INPUT_BYTES + 1)
    if len(data) > MAX_INPUT_BYTES:
        raise CliError(f"Input exceeds {MAX_INPUT_BYTES} byte safety limit")
    return data


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Offline AutoCAD DXF R12 (AC1009) safety, layer & bed-bounds preflight verifier."
    )
    parser.add_argument("input", nargs="?", default="-", help="DXF file path or '-' for stdin")
    parser.add_argument("--bed-mm", default="210,297", help="Machine bed W,H or WxH in mm (default: 210,297)")
    parser.add_argument("--allow-negative", action="store_true", help="Allow negative coordinates (rotated/offset DXF)")
    parser.add_argument(
        "--require-r12",
        action="store_true",
        help="Escalate missing or non-AC1009 $ACADVER to E_R12_VIOLATION",
    )
    parser.add_argument(
        "--require-mm-units",
        action="store_true",
        help="Escalate missing or non-mm ($INSUNITS!=4/$MEASUREMENT!=1) headers to E_NON_MM_UNITS",
    )
    parser.add_argument(
        "--include-guide-layer",
        action="store_true",
        help="Include 0_GUIDE entities in stroke stats, bbox, and bed checks instead of skipping",
    )
    parser.add_argument("--rapid-mm-s", default="120.0", help="Pen-up rapid speed mm/s (default: 120)")
    parser.add_argument("--draw-mm-s", default="45.0", help="Pen-down speed mm/s (default: 45)")
    parser.add_argument("--accel-mm-s2", default="800.0", help="Acceleration mm/s^2 (default: 800)")
    parser.add_argument("--strict", action="store_true", help="Treat warnings as failures (exit code 2)")
    parser.add_argument("--format", choices=("summary", "json"), default="summary", help="Output format")
    parser.add_argument("-o", "--output", default=None, help="Optional output file path")
    args = parser.parse_args(argv)

    try:
        bed_mm = _parse_bed(args.bed_mm)
        rapid_mm_s = _positive_finite_arg(args.rapid_mm_s, "--rapid-mm-s")
        draw_mm_s = _positive_finite_arg(args.draw_mm_s, "--draw-mm-s")
        accel_mm_s2 = _positive_finite_arg(args.accel_mm_s2, "--accel-mm-s2")
        raw_bytes = _read_bounded_bytes(args.input)
        if raw_bytes.startswith(b"AutoCAD Binary DXF") or b"\x00" in raw_bytes:
            report = {
                "ok": False,
                "acadver": None,
                "insunits": None,
                "measurement": None,
                "is_r12": False,
                "metric_mm_units": False,
                "bed_mm": [_round4(bed_mm[0]), _round4(bed_mm[1])],
                "limits_mm": None,
                "header_extents_mm": None,
                "bbox_mm": None,
                "stroke_count": 0,
                "vertex_count": 0,
                "pen_down_mm": 0.0,
                "pen_up_mm": 0.0,
                "estimated_seconds": 0.0,
                "pen_layers": [],
                "skipped_layers": [],
                "errors": [
                    {
                        "code": "E_BINARY_DXF",
                        "message": "binary DXF or NUL byte detected; export ASCII DXF R12 (AC1009)",
                    }
                ],
                "warnings": [],
            }
        else:
            try:
                text = raw_bytes.decode("utf-8")
            except UnicodeDecodeError as exc:
                raise CliError(f"Input is not valid UTF-8: {exc}") from exc
            report = analyze_dxf(
                text,
                bed_mm=bed_mm,
                allow_negative=args.allow_negative,
                require_r12=args.require_r12,
                require_mm_units=args.require_mm_units,
                include_guide_layer=args.include_guide_layer,
                rapid_mm_s=rapid_mm_s,
                draw_mm_s=draw_mm_s,
                accel_mm_s2=accel_mm_s2,
            )
    except CliError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 2
    except OSError as exc:
        print(f"error: failed to read input: {exc}", file=sys.stderr)
        return 1

    rendered = (
        json.dumps(report, ensure_ascii=False, indent=2, allow_nan=False) + "\n"
        if args.format == "json"
        else _format_summary(report)
    )
    try:
        if args.output:
            Path(args.output).write_text(rendered, encoding="utf-8")
        else:
            sys.stdout.write(rendered)
    except OSError as exc:
        print(f"error: failed to write output: {exc}", file=sys.stderr)
        return 1

    if not report["ok"] or (args.strict and report["warnings"]):
        return 2
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
