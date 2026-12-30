#!/usr/bin/env python3
"""Offline 1:1 mm SVG & AxiDraw layer preflight verifier for pen plotters.

Zero third-party dependencies (Python 3.10+ stdlib only). Strictly offline:
never opens serial ports, USB devices, or network sockets.

Validates single-line SVG exports for AxiDraw, vpype, Inkscape, and DIY plotters:
- Blocks DTD/entity bombs (`E_UNSAFE_XML`) and malformed XML (`E_MALFORMED_XML`).
- Enforces `<= 64`-char finite numeric tokens (`E_INVALID_COORD`) and 24 MiB cap.
- Checks physical dimensions (`mm`/`cm`/`in`/`pt`/`pc`) and `viewBox` scale
  consistency (`W_NON_PHYSICAL_UNITS`/`E_NON_PHYSICAL_UNITS`,
  `E_VIEWBOX_SCALE_MISMATCH`).
- Flags non-vector traps (`E_UNCONVERTED_TEXT`, `E_EMBEDDED_RASTER`,
  `W_UNSUPPORTED_ELEMENT`) and effective fills including implicit SVG black fill
  (`W_FILLED_SHAPE`).
- Honors AxiDraw Layer Control: skips `%`-prefixed overlay layers (`%0-guide`,
  `%0-travel`, `%0-direction`), records `!`-prefixed pause layers and numbered
  pen layers.
- Evaluates 2D affine transforms, `<path>` (`M/L/H/V/C/S/Q/T/A/Z`), and basic
  vector shapes to compute `stroke_count`, `pen_down_mm`, `pen_up_mm`,
  `estimated_seconds`, `bbox_mm`, and bed envelope checks (`E_BED_BOUNDS`).
"""
from __future__ import annotations

import argparse
import json
import math
import re
import sys
import xml.etree.ElementTree as ET
from pathlib import Path
from typing import Any

MAX_INPUT_BYTES = 24 * 1024 * 1024
MAX_TOKEN_LEN = 64
MAX_PATH_COMMANDS = 500_000
EPS_MM = 1e-3

INKSCAPE_NS = "{http://www.inkscape.org/namespaces/inkscape}"
SKIP_CONTAINERS = frozenset(
    {
        "defs",
        "clippath",
        "mask",
        "pattern",
        "marker",
        "symbol",
        "style",
        "metadata",
        "title",
        "desc",
    }
)

UNSAFE_XML_RE = re.compile(r"<!\s*(?:DOCTYPE|ENTITY)\b", re.IGNORECASE)
DIM_RE = re.compile(r"^\s*([+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?)\s*([a-zA-Z%]*)\s*$")
PATH_TOKEN_RE = re.compile(
    r"[MmLlHhVvCcSsQqTtAaZz]|[+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?"
)
NUM_RE = re.compile(r"[+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?")
TRANSFORM_RE = re.compile(r"([a-zA-Z]+)\s*\(([^)]*)\)")
LEAD_INT_RE = re.compile(r"^(\d+)(?:\D|$)")
RGBA_RE = re.compile(
    r"^rgba\(\s*[^,]+,\s*[^,]+,\s*[^,]+,\s*([+-]?(?:\d+(?:\.\d*)?|\.\d+))\s*\)$",
    re.IGNORECASE,
)

UNIT_TO_MM: dict[str, float] = {
    "mm": 1.0,
    "cm": 10.0,
    "in": 25.4,
    "pt": 25.4 / 72.0,
    "pc": 25.4 / 6.0,
}
PHYSICAL_UNITS = frozenset(UNIT_TO_MM.keys())


class CliError(ValueError):
    """Raised when CLI arguments or input bounds are invalid."""


class CoordError(ValueError):
    """Raised when a numeric SVG token is oversized, malformed, or non-finite."""


def _local_name(tag: str) -> str:
    if "}" in tag:
        return tag.rsplit("}", 1)[1].lower()
    return tag.lower()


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


def _safe_float(token: str, ctx: str = "number") -> float:
    tok = token.strip()
    if not tok or len(tok) > MAX_TOKEN_LEN:
        raise CoordError(f"invalid {ctx} token length ({len(tok)} chars)")
    try:
        val = float(tok)
    except ValueError as exc:
        raise CoordError(f"non-numeric {ctx}: {tok!r}") from exc
    if not math.isfinite(val):
        raise CoordError(f"non-finite {ctx}: {tok!r}")
    return val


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


# 2D affine matrix stored as (a, b, c, d, e, f):
#   x' = a*x + c*y + e
#   y' = b*x + d*y + f
IDENTITY: tuple[float, float, float, float, float, float] = (1.0, 0.0, 0.0, 1.0, 0.0, 0.0)


def _mat_mul(
    m1: tuple[float, float, float, float, float, float],
    m2: tuple[float, float, float, float, float, float],
) -> tuple[float, float, float, float, float, float]:
    a1, b1, c1, d1, e1, f1 = m1
    a2, b2, c2, d2, e2, f2 = m2
    return (
        a1 * a2 + c1 * b2,
        b1 * a2 + d1 * b2,
        a1 * c2 + c1 * d2,
        b1 * c2 + d1 * d2,
        a1 * e2 + c1 * f2 + e1,
        b1 * e2 + d1 * f2 + f1,
    )


def _apply_mat(
    m: tuple[float, float, float, float, float, float],
    x: float,
    y: float,
) -> tuple[float, float]:
    a, b, c, d, e, f = m
    return (a * x + c * y + e, b * x + d * y + f)


def _parse_transform(raw: str | None) -> tuple[float, float, float, float, float, float]:
    if not raw or not raw.strip():
        return IDENTITY
    mat = IDENTITY
    pos = 0
    for match in TRANSFORM_RE.finditer(raw):
        gap = raw[pos : match.start()].strip(" ,\t\r\n")
        if gap:
            raise CoordError(f"malformed transform fragment: {gap!r}")
        pos = match.end()
        fn = match.group(1).lower()
        args_raw = match.group(2)
        nums = [_safe_float(m.group(0), f"transform {fn}") for m in NUM_RE.finditer(args_raw)]
        if fn == "matrix":
            if len(nums) != 6:
                raise CoordError(f"matrix() expects 6 values, got {len(nums)}")
            t = (nums[0], nums[1], nums[2], nums[3], nums[4], nums[5])
        elif fn == "translate":
            if len(nums) == 1:
                t = (1.0, 0.0, 0.0, 1.0, nums[0], 0.0)
            elif len(nums) == 2:
                t = (1.0, 0.0, 0.0, 1.0, nums[0], nums[1])
            else:
                raise CoordError(f"translate() expects 1 or 2 values, got {len(nums)}")
        elif fn == "scale":
            if len(nums) == 1:
                t = (nums[0], 0.0, 0.0, nums[0], 0.0, 0.0)
            elif len(nums) == 2:
                t = (nums[0], 0.0, 0.0, nums[1], 0.0, 0.0)
            else:
                raise CoordError(f"scale() expects 1 or 2 values, got {len(nums)}")
        elif fn == "rotate":
            if len(nums) not in (1, 3):
                raise CoordError(f"rotate() expects 1 or 3 values, got {len(nums)}")
            rad = math.radians(nums[0])
            co, si = math.cos(rad), math.sin(rad)
            rot = (co, si, -si, co, 0.0, 0.0)
            if len(nums) == 3:
                cx, cy = nums[1], nums[2]
                t = _mat_mul(_mat_mul((1.0, 0.0, 0.0, 1.0, cx, cy), rot), (1.0, 0.0, 0.0, 1.0, -cx, -cy))
            else:
                t = rot
        elif fn == "skewx":
            if len(nums) != 1:
                raise CoordError(f"skewX() expects 1 value, got {len(nums)}")
            t = (1.0, 0.0, math.tan(math.radians(nums[0])), 1.0, 0.0, 0.0)
        elif fn == "skewy":
            if len(nums) != 1:
                raise CoordError(f"skewY() expects 1 value, got {len(nums)}")
            t = (1.0, math.tan(math.radians(nums[0])), 0.0, 1.0, 0.0, 0.0)
        else:
            raise CoordError(f"unsupported transform function: {fn!r}")
        mat = _mat_mul(mat, t)
    tail = raw[pos:].strip(" ,\t\r\n")
    if tail:
        raise CoordError(f"malformed transform tail: {tail!r}")
    return mat


def _parse_style(style_attr: str | None) -> dict[str, str]:
    out: dict[str, str] = {}
    if not style_attr:
        return out
    for part in style_attr.split(";"):
        if ":" not in part:
            continue
        k, v = part.split(":", 1)
        key = k.strip().lower()
        val = v.strip()
        if key:
            out[key] = val
    return out


def _effective_prop(elem: ET.Element, parent_props: dict[str, str], name: str) -> str | None:
    style_map = _parse_style(elem.get("style"))
    if name in style_map:
        val = style_map[name].strip()
        if val.lower() != "inherit":
            return val
    attr = elem.get(name)
    if attr is not None:
        val = attr.strip()
        if val.lower() != "inherit":
            return val
    return parent_props.get(name)


def _is_filled(fill_val: str | None, fill_opacity: str | None) -> bool:
    if fill_opacity is not None:
        try:
            if _safe_float(fill_opacity, "fill-opacity") <= 0.0:
                return False
        except CoordError:
            pass
    if fill_val is None:
        # SVG default fill is solid black when neither element nor ancestor sets fill="none".
        return True
    low = fill_val.strip().lower()
    if low in ("none", "transparent", ""):
        return False
    m = RGBA_RE.match(low)
    if m:
        try:
            if _safe_float(m.group(1), "fill rgba alpha") <= 0.0:
                return False
        except CoordError:
            pass
    return True


def _parse_length_attr(raw: str | None) -> tuple[float | None, str | None]:
    if raw is None:
        return (None, None)
    m = DIM_RE.match(raw)
    if not m:
        raise CoordError(f"invalid length value: {raw!r}")
    val = _safe_float(m.group(1), "length")
    unit = m.group(2).lower()
    return (val, unit)


def _sample_cubic(
    p0: tuple[float, float],
    p1: tuple[float, float],
    p2: tuple[float, float],
    p3: tuple[float, float],
    steps: int = 8,
) -> list[tuple[float, float]]:
    pts: list[tuple[float, float]] = []
    for i in range(1, steps + 1):
        t = i / steps
        mt = 1.0 - t
        x = mt * mt * mt * p0[0] + 3.0 * mt * mt * t * p1[0] + 3.0 * mt * t * t * p2[0] + t * t * t * p3[0]
        y = mt * mt * mt * p0[1] + 3.0 * mt * mt * t * p1[1] + 3.0 * mt * t * t * p2[1] + t * t * t * p3[1]
        pts.append((x, y))
    return pts


def _sample_quad(
    p0: tuple[float, float],
    p1: tuple[float, float],
    p2: tuple[float, float],
    steps: int = 6,
) -> list[tuple[float, float]]:
    pts: list[tuple[float, float]] = []
    for i in range(1, steps + 1):
        t = i / steps
        mt = 1.0 - t
        x = mt * mt * p0[0] + 2.0 * mt * t * p1[0] + t * t * p2[0]
        y = mt * mt * p0[1] + 2.0 * mt * t * p1[1] + t * t * p2[1]
        pts.append((x, y))
    return pts


def _sample_arc(
    p0: tuple[float, float],
    rx: float,
    ry: float,
    x_rot_deg: float,
    large_arc: bool,
    sweep: bool,
    p1: tuple[float, float],
) -> list[tuple[float, float]]:
    # SVG 1.1 Appendix F.6.5 endpoint-to-center arc parameterization.
    x1, y1 = p0
    x2, y2 = p1
    if x1 == x2 and y1 == y2:
        return []
    rx = abs(rx)
    ry = abs(ry)
    if rx == 0.0 or ry == 0.0:
        return [(x2, y2)]
    phi = math.radians(x_rot_deg % 360.0)
    cos_p, sin_p = math.cos(phi), math.sin(phi)
    dx2, dy2 = (x1 - x2) * 0.5, (y1 - y2) * 0.5
    x1p = cos_p * dx2 + sin_p * dy2
    y1p = -sin_p * dx2 + cos_p * dy2
    lam = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry)
    if lam > 1.0:
        root = math.sqrt(lam)
        rx *= root
        ry *= root
    rx2, ry2 = rx * rx, ry * ry
    x1p2, y1p2 = x1p * x1p, y1p * y1p
    num = max(0.0, rx2 * ry2 - rx2 * y1p2 - ry2 * x1p2)
    den = rx2 * y1p2 + ry2 * x1p2
    factor = math.sqrt(num / den) if den > 0.0 else 0.0
    if large_arc == sweep:
        factor = -factor
    cxp = factor * (rx * y1p) / ry
    cyp = factor * (-ry * x1p) / rx
    cx = cos_p * cxp - sin_p * cyp + (x1 + x2) * 0.5
    cy = sin_p * cxp + cos_p * cyp + (y1 + y2) * 0.5

    def _angle(ux: float, uy: float, vx: float, vy: float) -> float:
        dot = ux * vx + uy * vy
        mag = math.hypot(ux, uy) * math.hypot(vx, vy)
        c = max(-1.0, min(1.0, dot / mag)) if mag > 0.0 else 1.0
        ang = math.acos(c)
        return -ang if (ux * vy - uy * vx) < 0.0 else ang

    ux, uy = (x1p - cxp) / rx, (y1p - cyp) / ry
    vx, vy = (-x1p - cxp) / rx, (-y1p - cyp) / ry
    theta1 = _angle(1.0, 0.0, ux, uy)
    dtheta = _angle(ux, uy, vx, vy)
    if not sweep and dtheta > 0.0:
        dtheta -= 2.0 * math.pi
    elif sweep and dtheta < 0.0:
        dtheta += 2.0 * math.pi
    steps = max(4, min(64, int(math.ceil(abs(dtheta) / (math.pi / 12.0)))))
    pts: list[tuple[float, float]] = []
    for i in range(1, steps + 1):
        th = theta1 + dtheta * (i / steps)
        xp = rx * math.cos(th)
        yp = ry * math.sin(th)
        pts.append((cos_p * xp - sin_p * yp + cx, sin_p * xp + cos_p * yp + cy))
    return pts


def _parse_path_d(d: str) -> list[list[tuple[float, float]]]:
    tokens: list[str] = []
    for match in PATH_TOKEN_RE.finditer(d):
        if len(tokens) >= MAX_PATH_COMMANDS:
            raise CoordError(f"path exceeds {MAX_PATH_COMMANDS} token safety limit")
        tokens.append(match.group(0))
    polylines: list[list[tuple[float, float]]] = []
    cur: list[tuple[float, float]] = []
    cx = cy = sx = sy = 0.0
    last_cmd = ""
    last_ctrl: tuple[float, float] | None = None
    idx = 0

    def _is_cmd(tok: str) -> bool:
        return len(tok) == 1 and tok.isalpha()

    def _read_num() -> float:
        nonlocal idx
        if idx >= len(tokens) or _is_cmd(tokens[idx]):
            raise CoordError(f"missing coordinate for path command {cmd!r}")
        val = _safe_float(tokens[idx], f"path {cmd}")
        idx += 1
        return val

    def _read_flag() -> bool:
        nonlocal idx
        if idx >= len(tokens) or _is_cmd(tokens[idx]):
            raise CoordError(f"missing arc flag for command {cmd!r}")
        tok = tokens[idx]
        if tok not in ("0", "1"):
            val = _safe_float(tok, "arc flag")
            if val not in (0.0, 1.0):
                raise CoordError(f"invalid arc flag: {tok!r}")
            idx += 1
            return val == 1.0
        idx += 1
        return tok == "1"

    cmd = ""
    while idx < len(tokens):
        if _is_cmd(tokens[idx]):
            cmd = tokens[idx]
            idx += 1
        elif not cmd:
            raise CoordError(f"path data must start with a command, got {tokens[idx]!r}")
        elif cmd == "M":
            cmd = "L"
        elif cmd == "m":
            cmd = "l"

        if cmd in ("M", "m"):
            x, y = _read_num(), _read_num()
            if cmd == "m":
                x, y = cx + x, cy + y
            if len(cur) >= 2:
                polylines.append(cur)
            cur = [(x, y)]
            cx, cy = x, y
            sx, sy = x, y
            last_ctrl = None
        elif cmd in ("L", "l"):
            x, y = _read_num(), _read_num()
            if cmd == "l":
                x, y = cx + x, cy + y
            if not cur:
                cur = [(cx, cy)]
            cur.append((x, y))
            cx, cy = x, y
            last_ctrl = None
        elif cmd in ("H", "h"):
            x = _read_num()
            if cmd == "h":
                x = cx + x
            if not cur:
                cur = [(cx, cy)]
            cur.append((x, cy))
            cx = x
            last_ctrl = None
        elif cmd in ("V", "v"):
            y = _read_num()
            if cmd == "v":
                y = cy + y
            if not cur:
                cur = [(cx, cy)]
            cur.append((cx, y))
            cy = y
            last_ctrl = None
        elif cmd in ("C", "c"):
            x1, y1 = _read_num(), _read_num()
            x2, y2 = _read_num(), _read_num()
            x, y = _read_num(), _read_num()
            if cmd == "c":
                x1, y1 = cx + x1, cy + y1
                x2, y2 = cx + x2, cy + y2
                x, y = cx + x, cy + y
            if not cur:
                cur = [(cx, cy)]
            cur.extend(_sample_cubic((cx, cy), (x1, y1), (x2, y2), (x, y)))
            last_ctrl = (x2, y2)
            cx, cy = x, y
        elif cmd in ("S", "s"):
            x2, y2 = _read_num(), _read_num()
            x, y = _read_num(), _read_num()
            if cmd == "s":
                x2, y2 = cx + x2, cy + y2
                x, y = cx + x, cy + y
            if last_cmd in ("C", "c", "S", "s") and last_ctrl is not None:
                x1, y1 = 2.0 * cx - last_ctrl[0], 2.0 * cy - last_ctrl[1]
            else:
                x1, y1 = cx, cy
            if not cur:
                cur = [(cx, cy)]
            cur.extend(_sample_cubic((cx, cy), (x1, y1), (x2, y2), (x, y)))
            last_ctrl = (x2, y2)
            cx, cy = x, y
        elif cmd in ("Q", "q"):
            x1, y1 = _read_num(), _read_num()
            x, y = _read_num(), _read_num()
            if cmd == "q":
                x1, y1 = cx + x1, cy + y1
                x, y = cx + x, cy + y
            if not cur:
                cur = [(cx, cy)]
            cur.extend(_sample_quad((cx, cy), (x1, y1), (x, y)))
            last_ctrl = (x1, y1)
            cx, cy = x, y
        elif cmd in ("T", "t"):
            x, y = _read_num(), _read_num()
            if cmd == "t":
                x, y = cx + x, cy + y
            if last_cmd in ("Q", "q", "T", "t") and last_ctrl is not None:
                x1, y1 = 2.0 * cx - last_ctrl[0], 2.0 * cy - last_ctrl[1]
            else:
                x1, y1 = cx, cy
            if not cur:
                cur = [(cx, cy)]
            cur.extend(_sample_quad((cx, cy), (x1, y1), (x, y)))
            last_ctrl = (x1, y1)
            cx, cy = x, y
        elif cmd in ("A", "a"):
            rx, ry = _read_num(), _read_num()
            x_rot = _read_num()
            large_arc = _read_flag()
            sweep = _read_flag()
            x, y = _read_num(), _read_num()
            if cmd == "a":
                x, y = cx + x, cy + y
            if not cur:
                cur = [(cx, cy)]
            cur.extend(_sample_arc((cx, cy), rx, ry, x_rot, large_arc, sweep, (x, y)))
            last_ctrl = None
            cx, cy = x, y
        elif cmd in ("Z", "z"):
            if cur:
                if (cx, cy) != (sx, sy):
                    cur.append((sx, sy))
                if len(cur) >= 2:
                    polylines.append(cur)
                cur = []
            cx, cy = sx, sy
            last_ctrl = None
        last_cmd = cmd
    if len(cur) >= 2:
        polylines.append(cur)
    return polylines


def _parse_points_attr(raw: str, close: bool) -> list[list[tuple[float, float]]]:
    nums = [_safe_float(m.group(0), "points") for m in NUM_RE.finditer(raw)]
    if len(nums) % 2 != 0:
        raise CoordError(f"odd coordinate count ({len(nums)}) in points attribute")
    pts = [(nums[i], nums[i + 1]) for i in range(0, len(nums), 2)]
    if close and len(pts) >= 2 and pts[0] != pts[-1]:
        pts.append(pts[0])
    return [pts] if len(pts) >= 2 else []


def _parse_ellipse_pts(
    cx: float, cy: float, rx: float, ry: float, steps: int = 36
) -> list[list[tuple[float, float]]]:
    if rx <= 0.0 or ry <= 0.0:
        return []
    pts = [
        (cx + rx * math.cos(2.0 * math.pi * i / steps), cy + ry * math.sin(2.0 * math.pi * i / steps))
        for i in range(steps + 1)
    ]
    return [pts]


def analyze_svg(
    text: str,
    *,
    bed_mm: tuple[float, float] = (210.0, 297.0),
    allow_negative: bool = False,
    require_physical_units: bool = False,
    axidraw_layers: bool = True,
    rapid_mm_s: float = 120.0,
    draw_mm_s: float = 45.0,
    accel_mm_s2: float = 800.0,
) -> dict[str, Any]:
    if not (math.isfinite(rapid_mm_s) and 1.0 <= rapid_mm_s <= 5000.0):
        raise CliError(f"--rapid-mm-s must be in [1, 5000], got {rapid_mm_s}")
    if not (math.isfinite(draw_mm_s) and 1.0 <= draw_mm_s <= 5000.0):
        raise CliError(f"--draw-mm-s must be in [1, 5000], got {draw_mm_s}")
    if not (math.isfinite(accel_mm_s2) and 10.0 <= accel_mm_s2 <= 100_000.0):
        raise CliError(f"--accel-mm-s2 must be in [10, 100000], got {accel_mm_s2}")

    errors: list[dict[str, str]] = []
    warnings: list[dict[str, str]] = []

    def add_err(code: str, message: str) -> None:
        errors.append({"code": code, "message": message})

    def add_warn(code: str, message: str) -> None:
        warnings.append({"code": code, "message": message})

    base_report: dict[str, Any] = {
        "ok": False,
        "page_size_mm": None,
        "physical_units": False,
        "viewbox": None,
        "bed_mm": [_round4(bed_mm[0]), _round4(bed_mm[1])],
        "stroke_count": 0,
        "pen_down_mm": 0.0,
        "pen_up_mm": 0.0,
        "estimated_seconds": 0.0,
        "bbox_mm": None,
        "pen_layers": [],
        "skipped_layers": [],
        "pause_layers": [],
        "errors": errors,
        "warnings": warnings,
    }

    if UNSAFE_XML_RE.search(text):
        add_err("E_UNSAFE_XML", "DTD/ENTITY declarations are forbidden for safety (XXE/entity expansion)")
        return base_report

    try:
        root = ET.fromstring(text)
    except ET.ParseError as exc:
        add_err("E_MALFORMED_XML", f"XML parse error: {exc}")
        return base_report

    if _local_name(root.tag) != "svg":
        add_err("E_MALFORMED_XML", f"root element must be <svg>, got <{root.tag}>")
        return base_report

    # Parse width / height and viewBox -> user-to-mm scale transform.
    try:
        raw_w, unit_w = _parse_length_attr(root.get("width"))
        raw_h, unit_h = _parse_length_attr(root.get("height"))
    except CoordError as exc:
        add_err("E_INVALID_COORD", f"invalid root width/height: {exc}")
        return base_report

    has_phys = (
        raw_w is not None
        and raw_h is not None
        and unit_w in PHYSICAL_UNITS
        and unit_h in PHYSICAL_UNITS
        and raw_w > 0.0
        and raw_h > 0.0
    )
    base_report["physical_units"] = has_phys

    width_mm: float | None = None
    height_mm: float | None = None
    if has_phys and raw_w is not None and raw_h is not None and unit_w and unit_h:
        width_mm = raw_w * UNIT_TO_MM[unit_w]
        height_mm = raw_h * UNIT_TO_MM[unit_h]
    elif raw_w is not None and raw_h is not None and raw_w > 0.0 and raw_h > 0.0:
        msg = (
            f"root <svg> lacks physical units (width={root.get('width')!r}, "
            f"height={root.get('height')!r}); assuming 96 DPI CSS px"
        )
        if require_physical_units:
            add_err("E_NON_PHYSICAL_UNITS", msg)
        else:
            add_warn("W_NON_PHYSICAL_UNITS", msg)
        if unit_w in ("", "px") and unit_h in ("", "px"):
            width_mm = raw_w * (25.4 / 96.0)
            height_mm = raw_h * (25.4 / 96.0)
    else:
        msg = "root <svg> is missing positive width/height dimensions"
        if require_physical_units:
            add_err("E_NON_PHYSICAL_UNITS", msg)
        else:
            add_warn("W_NON_PHYSICAL_UNITS", msg)

    vb_raw = root.get("viewBox")
    vb: tuple[float, float, float, float] | None = None
    if vb_raw is not None:
        try:
            vb_vals = [_safe_float(m.group(0), "viewBox") for m in NUM_RE.finditer(vb_raw)]
        except CoordError as exc:
            add_err("E_INVALID_COORD", f"invalid viewBox: {exc}")
            return base_report
        if len(vb_vals) != 4 or vb_vals[2] <= 0.0 or vb_vals[3] <= 0.0:
            add_err("E_VIEWBOX_SCALE_MISMATCH", f"invalid viewBox {vb_raw!r}")
            return base_report
        vb = (vb_vals[0], vb_vals[1], vb_vals[2], vb_vals[3])
        base_report["viewbox"] = [_round4(v) for v in vb]
        if width_mm is None or height_mm is None:
            width_mm = vb[2]
            height_mm = vb[3]

    if width_mm is not None and height_mm is not None:
        base_report["page_size_mm"] = [_round4(width_mm), _round4(height_mm)]

    root_mat = IDENTITY
    if vb is not None and width_mm is not None and height_mm is not None:
        sx = width_mm / vb[2]
        sy = height_mm / vb[3]
        if max(sx, sy) <= 0.0 or abs(sx - sy) / max(sx, sy) > 0.01:
            add_err(
                "E_VIEWBOX_SCALE_MISMATCH",
                f"non-uniform viewBox-to-mm scale (sx={sx:.4f}, sy={sy:.4f}); "
                f"page={width_mm:.2f}x{height_mm:.2f}mm vs viewBox={vb[2]:.2f}x{vb[3]:.2f}",
            )
        root_mat = (sx, 0.0, 0.0, sy, -vb[0] * sx, -vb[1] * sy)

    pen_layers: list[dict[str, Any]] = []
    skipped_layers: list[str] = []
    pause_layers: list[str] = []
    cur_layer: dict[str, Any] | None = None

    stroke_count = 0
    pen_down_mm = 0.0
    pen_up_mm = 0.0
    est_seconds = 0.0
    cursor = (0.0, 0.0)
    bbox = [math.inf, math.inf, -math.inf, -math.inf]
    bed_violation_reported = False
    filled_warned = 0

    def _record_polyline(pts: list[tuple[float, float]], mat: tuple[float, float, float, float, float, float]) -> None:
        nonlocal stroke_count, pen_down_mm, pen_up_mm, est_seconds, cursor, bed_violation_reported
        if len(pts) < 2:
            return
        tpts: list[tuple[float, float]] = []
        for x, y in pts:
            tx, ty = _apply_mat(mat, x, y)
            if not (math.isfinite(tx) and math.isfinite(ty)):
                add_err("E_INVALID_COORD", "transformed coordinate overflowed to non-finite value")
                return
            tpts.append((tx, ty))
            bbox[0] = min(bbox[0], tx)
            bbox[1] = min(bbox[1], ty)
            bbox[2] = max(bbox[2], tx)
            bbox[3] = max(bbox[3], ty)
            if not bed_violation_reported:
                min_x = -math.inf if allow_negative else -EPS_MM
                min_y = -math.inf if allow_negative else -EPS_MM
                if (
                    tx < min_x
                    or ty < min_y
                    or tx > bed_mm[0] + EPS_MM
                    or ty > bed_mm[1] + EPS_MM
                ):
                    add_err(
                        "E_BED_BOUNDS",
                        f"stroke coordinate ({tx:.2f}, {ty:.2f}) mm exceeds bed "
                        f"[0..{bed_mm[0]:.1f}, 0..{bed_mm[1]:.1f}] mm",
                    )
                    bed_violation_reported = True
        air = math.hypot(tpts[0][0] - cursor[0], tpts[0][1] - cursor[1])
        if not math.isfinite(air):
            add_err("E_INVALID_COORD", "pen-up travel distance overflowed to non-finite value")
            return
        seg_sum = 0.0
        seg_secs = 0.0
        for a, b in zip(tpts, tpts[1:]):
            seg = math.hypot(b[0] - a[0], b[1] - a[1])
            if not (math.isfinite(seg) and math.isfinite(seg_sum + seg)):
                add_err("E_INVALID_COORD", "pen-down stroke length overflowed to non-finite value")
                return
            seg_sum += seg
            seg_secs += _trapezoid_seconds(seg, draw_mm_s, accel_mm_s2)
        if not (math.isfinite(pen_up_mm + air) and math.isfinite(pen_down_mm + seg_sum)):
            add_err("E_INVALID_COORD", "cumulative travel length overflowed to non-finite value")
            return
        pen_up_mm += air
        est_seconds += _trapezoid_seconds(air, rapid_mm_s, accel_mm_s2) + seg_secs
        pen_down_mm += seg_sum
        stroke_count += 1
        cursor = tpts[-1]
        if cur_layer is not None:
            cur_layer["strokes"] += 1
            cur_layer["pen_down_mm"] += seg_sum

    max_depth = 256
    depth_violation_reported = False

    def _walk(
        elem: ET.Element,
        parent_mat: tuple[float, float, float, float, float, float],
        parent_props: dict[str, str],
        depth: int,
    ) -> None:
        nonlocal cur_layer, filled_warned, depth_violation_reported
        if depth > max_depth:
            if not depth_violation_reported:
                add_err("E_MALFORMED_XML", f"SVG element nesting exceeds {max_depth} level safety limit")
                depth_violation_reported = True
            return
        tag = _local_name(elem.tag)
        if tag in SKIP_CONTAINERS:
            return

        props = dict(parent_props)
        for key in ("fill", "fill-opacity", "stroke", "display", "visibility"):
            eff = _effective_prop(elem, parent_props, key)
            if eff is not None:
                props[key] = eff

        if props.get("display", "").lower() == "none" or props.get("visibility", "").lower() == "hidden":
            return

        try:
            local_mat = _parse_transform(elem.get("transform"))
        except CoordError as exc:
            add_err("E_INVALID_COORD", f"<{tag}> transform error: {exc}")
            return
        mat = _mat_mul(parent_mat, local_mat)

        prev_layer = cur_layer
        if tag == "g" and axidraw_layers:
            label = elem.get(f"{INKSCAPE_NS}label")
            groupmode = elem.get(f"{INKSCAPE_NS}groupmode", "")
            if groupmode.lower() == "layer" or label is not None:
                lbl = (label if label is not None else elem.get("id", "")).strip()
                if lbl.startswith("%"):
                    skipped_layers.append(lbl)
                    return
                if lbl.startswith("!"):
                    pause_layers.append(lbl)
                else:
                    lm = LEAD_INT_RE.match(lbl)
                    if lm:
                        digits = lm.group(1).lstrip("0")
                        if not digits:
                            layer_num: int | None = 0
                        elif len(digits) <= 18:
                            layer_num = int(digits)
                        else:
                            layer_num = None
                        layer_info = {
                            "label": lbl[:120] + ("..." if len(lbl) > 120 else ""),
                            "number": layer_num,
                            "strokes": 0,
                            "pen_down_mm": 0.0,
                        }
                        pen_layers.append(layer_info)
                        cur_layer = layer_info

        if tag in ("text", "tspan"):
            add_err("E_UNCONVERTED_TEXT", f"<{tag}> element must be converted to paths before plotting")
            cur_layer = prev_layer
            return
        if tag == "image":
            add_err("E_EMBEDDED_RASTER", "<image> raster element cannot be plotted as single-line strokes")
            cur_layer = prev_layer
            return
        if tag == "use":
            add_warn("W_UNSUPPORTED_ELEMENT", "<use> reference is not expanded by offline preflight")
            cur_layer = prev_layer
            return

        polylines: list[list[tuple[float, float]]] | None = None
        try:
            if tag == "path":
                d_attr = elem.get("d", "")
                polylines = _parse_path_d(d_attr) if d_attr.strip() else []
            elif tag == "line":
                x1 = _safe_float(elem.get("x1", "0"), "line x1")
                y1 = _safe_float(elem.get("y1", "0"), "line y1")
                x2 = _safe_float(elem.get("x2", "0"), "line x2")
                y2 = _safe_float(elem.get("y2", "0"), "line y2")
                polylines = [[(x1, y1), (x2, y2)]]
            elif tag == "polyline":
                polylines = _parse_points_attr(elem.get("points", ""), False)
            elif tag == "polygon":
                polylines = _parse_points_attr(elem.get("points", ""), True)
            elif tag == "rect":
                x = _safe_float(elem.get("x", "0"), "rect x")
                y = _safe_float(elem.get("y", "0"), "rect y")
                rw = _safe_float(elem.get("width", "0"), "rect width")
                rh = _safe_float(elem.get("height", "0"), "rect height")
                if rw > 0.0 and rh > 0.0:
                    polylines = [[(x, y), (x + rw, y), (x + rw, y + rh), (x, y + rh), (x, y)]]
                else:
                    polylines = []
            elif tag == "circle":
                cx = _safe_float(elem.get("cx", "0"), "circle cx")
                cy = _safe_float(elem.get("cy", "0"), "circle cy")
                r = _safe_float(elem.get("r", "0"), "circle r")
                polylines = _parse_ellipse_pts(cx, cy, r, r)
            elif tag == "ellipse":
                cx = _safe_float(elem.get("cx", "0"), "ellipse cx")
                cy = _safe_float(elem.get("cy", "0"), "ellipse cy")
                rx = _safe_float(elem.get("rx", "0"), "ellipse rx")
                ry = _safe_float(elem.get("ry", "0"), "ellipse ry")
                polylines = _parse_ellipse_pts(cx, cy, rx, ry)
        except CoordError as exc:
            add_err("E_INVALID_COORD", f"<{tag}> geometry error: {exc}")
            cur_layer = prev_layer
            return

        if polylines is not None:
            if polylines and _is_filled(props.get("fill"), props.get("fill-opacity")):
                filled_warned += 1
                if filled_warned <= 5:
                    elem_id = elem.get("id") or tag
                    add_warn(
                        "W_FILLED_SHAPE",
                        f"<{tag} id={elem_id!r}> resolves to non-empty fill "
                        f"({props.get('fill') or 'implicit #000000'}); plotters require fill='none'",
                    )
            for poly in polylines:
                _record_polyline(poly, mat)
            cur_layer = prev_layer
            return

        for child in elem:
            _walk(child, mat, props, depth + 1)
        cur_layer = prev_layer

    _walk(root, root_mat, {}, 0)

    if stroke_count == 0 and not errors:
        add_warn("W_EMPTY_PLOT", "no plottable vector strokes remained after filtering non-plotting layers")

    for layer in pen_layers:
        layer["pen_down_mm"] = _round4(layer["pen_down_mm"])

    base_report["stroke_count"] = stroke_count
    base_report["pen_down_mm"] = _round4(pen_down_mm)
    base_report["pen_up_mm"] = _round4(pen_up_mm)
    base_report["estimated_seconds"] = _round4(est_seconds)
    base_report["bbox_mm"] = [_round4(v) for v in bbox] if stroke_count > 0 and math.isfinite(bbox[0]) else None
    base_report["pen_layers"] = pen_layers
    base_report["skipped_layers"] = skipped_layers
    base_report["pause_layers"] = pause_layers
    base_report["ok"] = len(errors) == 0
    return base_report


def _format_summary(report: dict[str, Any]) -> str:
    status = "PASS" if report["ok"] else "FAIL"
    out = [f"SVG Preflight: {status}"]
    if report["page_size_mm"] is not None:
        pw, ph = report["page_size_mm"]
        unit_note = "physical" if report["physical_units"] else "non-physical"
        out.append(f"Page: {pw:.2f} x {ph:.2f} mm ({unit_note}), bed={report['bed_mm'][0]:.1f} x {report['bed_mm'][1]:.1f} mm")
    out.append(f"Strokes: {report['stroke_count']}, pen_down={report['pen_down_mm']:.2f} mm, pen_up={report['pen_up_mm']:.2f} mm, est={report['estimated_seconds']:.1f} s")
    if report["bbox_mm"] is not None:
        b = report["bbox_mm"]
        out.append(f"BBox: [{b[0]:.3f}..{b[2]:.3f}, {b[1]:.3f}..{b[3]:.3f}] mm")
    if report["pen_layers"]:
        parts = [f"{p['label']}({p['strokes']}st/{p['pen_down_mm']:.1f}mm)" for p in report["pen_layers"]]
        out.append("Pen layers: " + ", ".join(parts))
    if report["skipped_layers"]:
        out.append("Skipped (%): " + ", ".join(report["skipped_layers"]))
    if report["pause_layers"]:
        out.append("Pause (!): " + ", ".join(report["pause_layers"]))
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
        description="Offline 1:1 mm SVG & AxiDraw layer preflight verifier for pen plotters."
    )
    parser.add_argument("input", nargs="?", default="-", help="SVG file path or '-' for stdin")
    parser.add_argument("--bed-mm", default="210,297", help="Machine bed W,H or WxH in mm (default: 210,297)")
    parser.add_argument("--allow-negative", action="store_true", help="Allow negative coordinates (center-origin SVG)")
    parser.add_argument(
        "--require-physical-units",
        action="store_true",
        help="Escalate missing/px/unitless SVG dimensions from warning to error",
    )
    parser.add_argument(
        "--no-axidraw-layers",
        action="store_true",
        help="Do not skip AxiDraw '%%'-prefixed layers or classify '!' pause layers",
    )
    parser.add_argument("--rapid-mm-s", type=float, default=120.0, help="Pen-up rapid speed mm/s (default: 120)")
    parser.add_argument("--draw-mm-s", type=float, default=45.0, help="Pen-down speed mm/s (default: 45)")
    parser.add_argument("--accel-mm-s2", type=float, default=800.0, help="Acceleration mm/s^2 (default: 800)")
    parser.add_argument("--strict", action="store_true", help="Treat warnings as failures (exit code 2)")
    parser.add_argument("--format", choices=("summary", "json"), default="summary", help="Output format")
    parser.add_argument("-o", "--output", default=None, help="Optional output file path")
    args = parser.parse_args(argv)

    try:
        bed_mm = _parse_bed(args.bed_mm)
        raw_bytes = _read_bounded_bytes(args.input)
        try:
            text = raw_bytes.decode("utf-8")
        except UnicodeDecodeError as exc:
            raise CliError(f"Input is not valid UTF-8: {exc}") from exc
        report = analyze_svg(
            text,
            bed_mm=bed_mm,
            allow_negative=args.allow_negative,
            require_physical_units=args.require_physical_units,
            axidraw_layers=not args.no_axidraw_layers,
            rapid_mm_s=args.rapid_mm_s,
            draw_mm_s=args.draw_mm_s,
            accel_mm_s2=args.accel_mm_s2,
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
