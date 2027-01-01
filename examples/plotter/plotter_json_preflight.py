#!/usr/bin/env python3
"""Offline verifier for Panache `panache-plotter` v1 (.plotter.json) and WriterStudio v1 (.wsproj).

Zero third-party dependencies (Python 3.10+ stdlib only). Strictly offline:
never opens serial ports, USB devices, or network sockets.

Modes (`--kind auto|plotter-json|wsproj`):
- `plotter-json` (`panache-plotter` v1): enforces Draft 2020-12 key whitelists
  (`additionalProperties: false`), `format`/`version`/`units`/`origin`, `guide`,
  `pens` 1-based sequential table, `pts.length === pressure.length` (`0..=1`),
  optional `max_segment_mm` arc-length bound, `--bed-mm` bounds, and cross-checks
  `page.stats` (`strokes`, `native_strokes`, `centerline_strokes`, `extra_strokes`,
  `pen_down_mm`, `air_travel_mm`, `ink_bbox_mm`) against recomputed geometry.
- `wsproj` (`writerstudio-project` v1): enforces strict WriterStudio v1 key
  whitelists, blocks schema leakage (`pressure`, `color`, `pen_index`, `kind`,
  `is_dot_dab`, `guide.style="grid"`, `ruling_x_mm`, `ruling_y_mm`,
  `reference_only` via `E_WSPROJ_SCHEMA_LEAK`), blocks privacy leaks (serial
  ports, font paths, raw text via `E_WSPROJ_PRIVACY_LEAK`), cross-checks optional
  `metadata.panache.pages`, and validates page / `--bed-mm` bounds.

Both modes emit top-N `air_hotspots` with 1-based `page`/`stroke_index` and
ready-to-copy `--stroke-range <K>..` resume flags.

Exit codes: `0` pass (or warnings without `--strict`), `2` validation failure
(or warnings with `--strict`), `1` CLI / IO error.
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
MAX_PAGES = 200
MAX_STROKES = 60_000
MAX_VERTICES = 2_000_000
MAX_PAGE_STROKES = 25_000
MAX_RULING_LINES = 2_000
MAX_INT_DIGITS = 18
MAX_JSON_DEPTH = 64
MAX_LABEL_LEN = 120
MAX_REPORT_ISSUES = 200
STATS_TOL_MM = 0.05
SEG_TOL_MM = 0.02

HEX_COLOR_RE = re.compile(r"^#[0-9a-f]{6}$")
BLOCK_ID_RE = re.compile(r"^panache(-[1-9][0-9]*)?$")
BLOCK_NAME_RE = re.compile(r"^Panache( [1-9][0-9]*)?$")
KEY_SPLIT_RE = re.compile(r"[^a-z0-9]+")
DEPTH_SCAN_RE = re.compile(r'\\.|"|[{}\[\]]', re.DOTALL)

SENSITIVE_KEY_TOKENS = frozenset(
    {
        "serial",
        "port",
        "baud",
        "device",
        "font",
        "path",
        "text",
        "content",
        "token",
        "secret",
        "calibration",
        "password",
        "apikey",
        "usb",
        "tty",
    }
)

PLOTTER_ROOT_KEYS = frozenset(
    {
        "$schema",
        "format",
        "version",
        "units",
        "origin",
        "pen_mm",
        "max_segment_mm",
        "mode",
        "compensation",
        "pages",
    }
)
PLOTTER_ROOT_REQ = ("format", "version", "units", "origin", "pen_mm", "pages")
PLOTTER_PAGE_KEYS = frozenset(
    {"page", "width_mm", "height_mm", "preset_name", "guide", "stats", "pens", "blocks"}
)
PLOTTER_PAGE_REQ = ("page", "width_mm", "height_mm", "guide", "stats", "pens", "blocks")
PLOTTER_GUIDE_KEYS = frozenset(
    {
        "style",
        "line_spacing_mm",
        "top_margin_mm",
        "bottom_margin_mm",
        "left_margin_mm",
        "right_margin_mm",
        "ruling_y_mm",
        "ruling_x_mm",
        "reference_only",
    }
)
PLOTTER_GUIDE_REQ = (
    "style",
    "line_spacing_mm",
    "top_margin_mm",
    "bottom_margin_mm",
    "left_margin_mm",
    "right_margin_mm",
    "ruling_y_mm",
    "reference_only",
)
PLOTTER_STATS_KEYS = frozenset(
    {
        "strokes",
        "native_strokes",
        "centerline_strokes",
        "extra_strokes",
        "pen_down_mm",
        "air_travel_mm",
        "ink_bbox_mm",
        "estimated_seconds",
    }
)
PLOTTER_PEN_KEYS = frozenset({"index", "color", "strokes"})
PLOTTER_BLOCK_KEYS = frozenset({"id", "name", "bbox_mm", "strokes"})
PLOTTER_STROKE_KEYS = frozenset({"kind", "color", "pen_index", "pts", "pressure", "widths_mm"})

WSPROJ_ROOT_KEYS = frozenset({"format", "version", "doc", "metadata"})
WSPROJ_SINGLE_DOC_KEYS = frozenset({"page", "objects"})
WSPROJ_MULTI_DOC_KEYS = frozenset({"pages", "current_page_index"})
WSPROJ_NAMED_PAGE_KEYS = frozenset({"id", "name", "page", "objects"})
WSPROJ_PAGE_KEYS = frozenset({"width", "height", "margin", "preset_name", "guide"})
WSPROJ_PAGE_REQ = ("width", "height", "margin")
WSPROJ_GUIDE_KEYS = frozenset(
    {
        "style",
        "grid_x",
        "grid_y",
        "line_spacing",
        "double_gap",
        "top_margin",
        "bottom_margin",
        "left_margin",
        "right_margin",
        "baseline_offset",
        "line_width",
        "color",
        "rotation",
    }
)
WSPROJ_GUIDE_STYLES = frozenset({"none", "lines", "double_lines"})
WSPROJ_OBJECT_KEYS = frozenset({"name", "source", "strokes", "transform", "visible", "locked"})
WSPROJ_STROKE_KEYS = frozenset({"pts", "closed", "widths"})
WSPROJ_LEAK_STROKE_KEYS = frozenset({"pressure", "color", "pen_index", "kind", "is_dot_dab"})
WSPROJ_META_PANACHE_KEYS = frozenset({"mode", "pen_mm", "compensation", "pages"})
WSPROJ_META_PAGE_KEYS = frozenset(
    {"page", "stroke_kinds", "native_strokes", "extra_strokes", "pen_down_mm", "strokes"}
)


class CliError(ValueError):
    """Raised when CLI arguments or IO fail."""


class NonFiniteError(ValueError):
    """Raised on NaN/Infinity or overflowing numeric JSON tokens."""


class DuplicateKeyError(ValueError):
    """Raised on duplicate keys inside a JSON object."""


class OversizedIntError(ValueError):
    """Raised on integer tokens exceeding MAX_INT_DIGITS."""


def _trunc(text: Any, limit: int = MAX_LABEL_LEN) -> str:
    raw = str(text)
    clean = "".join(ch if ch.isprintable() else "?" for ch in raw)
    if len(clean) <= limit:
        return clean
    return clean[: max(0, limit - 3)] + "..."


def _round4(val: float) -> float:
    out = round(val, 4)
    return 0.0 if out == 0.0 else out


def _is_int(v: Any) -> bool:
    return isinstance(v, int) and not isinstance(v, bool)


def _is_num(v: Any) -> bool:
    return isinstance(v, (int, float)) and not isinstance(v, bool) and math.isfinite(float(v))


def _is_neg_zero(v: Any) -> bool:
    if not isinstance(v, (int, float)) or isinstance(v, bool):
        return False
    fv = float(v)
    return fv == 0.0 and math.copysign(1.0, fv) < 0.0


def _is_sensitive_key(key: str) -> bool:
    norm = re.sub(r"([a-z0-9])([A-Z])", r"\1_\2", key).lower()
    if norm in ("api_key", "raw_text", "font_path"):
        return True
    tokens = [t for t in KEY_SPLIT_RE.split(norm) if t]
    return any(t in SENSITIVE_KEY_TOKENS for t in tokens)


def _parse_bed(raw: str) -> tuple[float, float]:
    sep = "," if "," in raw else ("x" if "x" in raw else ("X" if "X" in raw else None))
    if sep is None:
        raise CliError(f"--bed-mm must be W,H or WxH (e.g. 148,210), got {_trunc(raw, 40)!r}")
    parts = raw.split(sep)
    if len(parts) != 2:
        raise CliError(f"--bed-mm must have exactly two numbers, got {_trunc(raw, 40)!r}")
    try:
        w = float(parts[0].strip())
        h = float(parts[1].strip())
    except ValueError as exc:
        raise CliError(f"--bed-mm invalid number: {_trunc(raw, 40)!r}") from exc
    if not (math.isfinite(w) and math.isfinite(h) and 10.0 <= w <= 10_000.0 and 10.0 <= h <= 10_000.0):
        raise CliError(f"--bed-mm values must be finite and in [10, 10000] mm, got {_trunc(raw, 40)!r}")
    return (w, h)


class IssueCollector:
    def __init__(self) -> None:
        self.errors: list[dict[str, Any]] = []
        self.warnings: list[dict[str, Any]] = []
        self.error_count = 0
        self.warning_count = 0
        self.truncated = False

    def err(self, code: str, message: str, where: str | None = None) -> None:
        self.error_count += 1
        if len(self.errors) < MAX_REPORT_ISSUES:
            item: dict[str, Any] = {"code": code, "message": _trunc(message, 240)}
            if where:
                item["where"] = _trunc(where, MAX_LABEL_LEN)
            self.errors.append(item)
        else:
            self.truncated = True

    def warn(self, code: str, message: str, where: str | None = None) -> None:
        self.warning_count += 1
        if len(self.warnings) < MAX_REPORT_ISSUES:
            item: dict[str, Any] = {"code": code, "message": _trunc(message, 240)}
            if where:
                item["where"] = _trunc(where, MAX_LABEL_LEN)
            self.warnings.append(item)
        else:
            self.truncated = True


def _decode_json(raw: bytes, issues: IssueCollector) -> tuple[bool, Any]:
    if b"\x00" in raw:
        issues.err("E_JSON_SYNTAX", "input contains NUL byte")
        return False, None
    try:
        text = raw.decode("utf-8")
    except UnicodeDecodeError as exc:
        issues.err("E_INVALID_UTF8", f"input is not valid UTF-8: {exc}")
        return False, None

    in_str = False
    depth = 0
    for m in DEPTH_SCAN_RE.finditer(text):
        tok = m.group(0)
        if in_str:
            if tok == '"':
                in_str = False
        else:
            if tok == '"':
                in_str = True
            elif tok == "{" or tok == "[":
                depth += 1
                if depth > MAX_JSON_DEPTH:
                    issues.err("E_JSON_DEPTH", f"JSON nesting exceeds limit ({MAX_JSON_DEPTH})")
                    return False, None
            elif tok == "}" or tok == "]":
                if depth > 0:
                    depth -= 1

    def reject_constant(tok: str) -> Any:
        raise NonFiniteError(f"non-finite JSON constant: {_trunc(tok, 32)}")

    def safe_float(tok: str) -> float:
        if len(tok) > 64:
            raise NonFiniteError(f"oversized float token ({len(tok)} chars)")
        val = float(tok)
        if not math.isfinite(val):
            raise NonFiniteError(f"non-finite float token: {_trunc(tok, 32)}")
        return val

    def safe_int(tok: str) -> int:
        digits = tok.lstrip("+-").lstrip("0") or "0"
        if len(digits) > MAX_INT_DIGITS:
            raise OversizedIntError(f"oversized integer token ({len(digits)} digits)")
        return int(tok)

    def no_dup_pairs(pairs: list[tuple[str, Any]]) -> dict[str, Any]:
        obj: dict[str, Any] = {}
        for k, v in pairs:
            if k in obj:
                raise DuplicateKeyError(f"duplicate object key: {_trunc(k, 40)!r}")
            obj[k] = v
        return obj

    try:
        data = json.loads(
            text,
            parse_constant=reject_constant,
            parse_float=safe_float,
            parse_int=safe_int,
            object_pairs_hook=no_dup_pairs,
        )
        return True, data
    except NonFiniteError as exc:
        issues.err("E_NON_FINITE_NUMBER", str(exc))
    except RecursionError:
        issues.err("E_JSON_DEPTH", "JSON nesting exceeds Python recursion limit")
    except (DuplicateKeyError, OversizedIntError, json.JSONDecodeError, ValueError) as exc:
        issues.err("E_JSON_SYNTAX", f"invalid JSON: {exc}")
    return False, None


def _check_keys(
    obj: dict[str, Any],
    allowed: frozenset[str],
    required: tuple[str, ...] | frozenset[str],
    where: str,
    issues: IssueCollector,
    extra_code: str = "E_UNKNOWN_KEY",
    privacy_check: bool = False,
) -> None:
    for req in required:
        if req not in obj:
            issues.err("E_MISSING_KEY", f"missing required key {_trunc(req, 40)!r}", where)
    for key in obj:
        if key not in allowed:
            code = "E_WSPROJ_PRIVACY_LEAK" if (privacy_check and _is_sensitive_key(key)) else extra_code
            issues.err(code, f"disallowed key {_trunc(key, 40)!r}", where)


def _check_bbox4(val: Any, where: str, issues: IssueCollector, allow_neg: bool) -> list[float] | None:
    if not isinstance(val, list) or len(val) != 4 or not all(_is_num(x) for x in val):
        issues.err("E_INVALID_BBOX", "bbox must be a 4-element finite number array", where)
        return None
    nums = [float(x) for x in val]
    for x in nums:
        if _is_neg_zero(x):
            issues.warn("W_NEGATIVE_ZERO", "negative zero (-0.0) in bbox", where)
        if (not allow_neg and x < -1e-6) or abs(x) > 5000.0 + 1e-6:
            issues.err("E_INVALID_COORD", f"bbox coord out of range: {x}", where)
    if nums[2] < nums[0] - 1e-6 or nums[3] < nums[1] - 1e-6:
        issues.err("E_INVALID_BBOX", f"inverted bbox {nums}", where)
    return nums


def _push_hotspot(
    hotspots: list[dict[str, Any]],
    limit: int,
    page_num: int,
    stroke_index_1based: int,
    p_from: list[float],
    p_to: list[float],
    dist: float,
) -> None:
    if limit <= 0 or not math.isfinite(dist) or dist <= 0.0:
        return
    resume = (
        f"--stroke-range {stroke_index_1based}.."
        if page_num == 1
        else f"--stroke-range {stroke_index_1based}.. --page {page_num}"
    )
    entry = {
        "page": page_num,
        "stroke_index": stroke_index_1based,
        "from_mm": [_round4(p_from[0]), _round4(p_from[1])],
        "to_mm": [_round4(p_to[0]), _round4(p_to[1])],
        "air_mm": _round4(dist),
        "resume_flag": resume,
    }
    if len(hotspots) < limit:
        hotspots.append(entry)
        hotspots.sort(key=lambda h: h["air_mm"], reverse=True)
    elif dist > hotspots[-1]["air_mm"]:
        hotspots[-1] = entry
        hotspots.sort(key=lambda h: h["air_mm"], reverse=True)


def _check_point_bounds(
    x: float,
    y: float,
    width_mm: float,
    height_mm: float,
    bed_mm: tuple[float, float] | None,
    allow_negative: bool,
    where: str,
    issues: IssueCollector,
) -> None:
    if not allow_negative and (x < -1e-4 or y < -1e-4):
        issues.err("E_BED_BOUNDS", f"negative coordinate ({x:.4f}, {y:.4f})", where)
    if bed_mm is not None:
        bw, bh = bed_mm
        if x > bw + 1e-3 or y > bh + 1e-3 or (not allow_negative and (x < -1e-3 or y < -1e-3)):
            issues.err("E_BED_BOUNDS", f"coordinate ({x:.4f}, {y:.4f}) exceeds bed {bw}x{bh} mm", where)
    elif width_mm > 0.0 and height_mm > 0.0 and (x > width_mm + 0.05 or y > height_mm + 0.05):
        issues.warn("W_PAGE_BOUNDS", f"coordinate ({x:.4f}, {y:.4f}) exceeds sheet {width_mm}x{height_mm} mm", where)


def _validate_plotter_json(
    data: dict[str, Any],
    bed_mm: tuple[float, float] | None,
    allow_negative: bool,
    hotspot_top: int,
    issues: IssueCollector,
) -> dict[str, Any]:
    _check_keys(data, PLOTTER_ROOT_KEYS, PLOTTER_ROOT_REQ, "root", issues)
    if data.get("format") != "panache-plotter":
        issues.err("E_SCHEMA_HEADER", f"format must be 'panache-plotter', got {_trunc(data.get('format'), 40)!r}", "root")
    if not (_is_int(data.get("version")) and data.get("version") == 1):
        issues.err("E_SCHEMA_HEADER", f"version must be integer 1, got {_trunc(data.get('version'), 40)!r}", "root")
    if data.get("units") != "mm":
        issues.err("E_SCHEMA_HEADER", f"units must be 'mm', got {_trunc(data.get('units'), 40)!r}", "root")
    if data.get("origin") != "top_left":
        issues.err("E_SCHEMA_HEADER", f"origin must be 'top_left', got {_trunc(data.get('origin'), 40)!r}", "root")
    pen_mm = data.get("pen_mm")
    if not (_is_num(pen_mm) and 0.1 <= float(pen_mm) <= 2.0):
        issues.err("E_SCHEMA_HEADER", f"pen_mm must be finite in [0.1, 2.0], got {_trunc(pen_mm, 32)!r}", "root")

    max_seg: float | None = None
    if "max_segment_mm" in data:
        ms = data["max_segment_mm"]
        if not (_is_num(ms) and 0.1 <= float(ms) <= 50.0):
            issues.err("E_SCHEMA_HEADER", f"max_segment_mm must be finite in [0.1, 50.0], got {_trunc(ms, 32)!r}", "root")
        else:
            max_seg = float(ms)
    if "mode" in data and data["mode"] not in ("hybrid", "centerline"):
        issues.err("E_SCHEMA_HEADER", f"invalid mode: {_trunc(data['mode'], 32)!r}", "root")
    if "compensation" in data and data["compensation"] not in ("off", "light", "full", "pressure"):
        issues.err("E_SCHEMA_HEADER", f"invalid compensation: {_trunc(data['compensation'], 32)!r}", "root")
    if "$schema" in data and not isinstance(data["$schema"], str):
        issues.err("E_SCHEMA_HEADER", "$schema must be a string", "root")

    pages = data.get("pages")
    if not isinstance(pages, list) or len(pages) < 1 or len(pages) > MAX_PAGES:
        issues.err("E_INVALID_PAGES", f"pages must be a list of 1..{MAX_PAGES} items", "root")
        return {
            "page_count": 0,
            "stroke_count": 0,
            "vertex_count": 0,
            "pen_down_mm": 0.0,
            "pen_up_mm": 0.0,
            "bbox_mm": None,
            "pens": [],
            "air_hotspots": [],
        }

    total_strokes = 0
    total_verts = 0
    total_down = 0.0
    total_up = 0.0
    gmin_x = gmax_x = gmin_y = gmax_y = None
    hotspots: list[dict[str, Any]] = []
    pen_summary_out: list[dict[str, Any]] = []
    budget_hit = False
    prev_page_num = 0

    for pi, pg in enumerate(pages):
        if budget_hit:
            break
        pw_where = f"pages[{pi}]"
        if not isinstance(pg, dict):
            issues.err("E_INVALID_PAGES", "page entry must be an object", pw_where)
            continue
        _check_keys(pg, PLOTTER_PAGE_KEYS, PLOTTER_PAGE_REQ, pw_where, issues)
        page_num = pg.get("page")
        if not (_is_int(page_num) and 1 <= page_num <= MAX_PAGES):
            issues.err("E_INVALID_PAGES", f"page number must be integer 1..{MAX_PAGES}", pw_where)
            page_num = pi + 1
        elif page_num <= prev_page_num:
            issues.err(
                "E_INVALID_PAGES",
                f"non-increasing page number {page_num} after {prev_page_num}",
                pw_where,
            )
        else:
            prev_page_num = page_num
        width_mm = float(pg["width_mm"]) if _is_num(pg.get("width_mm")) else 0.0
        height_mm = float(pg["height_mm"]) if _is_num(pg.get("height_mm")) else 0.0
        if not (10.0 <= width_mm <= 1000.0):
            issues.err("E_INVALID_PAGE_SIZE", f"width_mm out of [10, 1000]: {width_mm}", pw_where)
        if not (1.0 <= height_mm <= 5000.0):
            issues.err("E_INVALID_PAGE_SIZE", f"height_mm out of [1, 5000]: {height_mm}", pw_where)
        if "preset_name" in pg and not (isinstance(pg["preset_name"], str) and 1 <= len(pg["preset_name"]) <= 32):
            issues.err("E_SCHEMA_HEADER", "preset_name must be a 1..32 char string", pw_where)

        # Guide checks
        guide = pg.get("guide")
        if not isinstance(guide, dict):
            issues.err("E_INVALID_GUIDE", "guide must be an object", f"{pw_where}.guide")
        else:
            _check_keys(guide, PLOTTER_GUIDE_KEYS, PLOTTER_GUIDE_REQ, f"{pw_where}.guide", issues)
            gstyle = guide.get("style")
            if gstyle not in ("none", "lines", "grid", "double_lines"):
                issues.err("E_INVALID_GUIDE", f"invalid guide.style: {_trunc(gstyle, 32)!r}", f"{pw_where}.guide")
            if guide.get("reference_only") is not True:
                issues.err("E_INVALID_GUIDE", "guide.reference_only must be boolean true", f"{pw_where}.guide")
            for k, hi in (
                ("line_spacing_mm", 100.0),
                ("top_margin_mm", 200.0),
                ("bottom_margin_mm", 200.0),
                ("left_margin_mm", 200.0),
                ("right_margin_mm", 200.0),
            ):
                if k in guide and not (_is_num(guide[k]) and 0.0 <= float(guide[k]) <= hi):
                    issues.err("E_INVALID_GUIDE", f"guide.{k} must be finite in [0, {hi}]", f"{pw_where}.guide")
            for rk in ("ruling_y_mm", "ruling_x_mm"):
                if rk in guide:
                    arr = guide[rk]
                    if rk == "ruling_x_mm" and gstyle != "grid":
                        issues.warn("W_UNEXPECTED_RULING_X", "ruling_x_mm present when guide.style != 'grid'", f"{pw_where}.guide")
                    if not isinstance(arr, list) or len(arr) > MAX_RULING_LINES or not all(_is_num(x) and 0.0 <= float(x) <= 5000.0 for x in arr):
                        issues.err("E_INVALID_GUIDE", f"guide.{rk} must be <= {MAX_RULING_LINES} numbers in [0, 5000]", f"{pw_where}.guide")

        # Pens table
        pens_raw = pg.get("pens")
        pen_color_by_idx: dict[int, str] = {}
        pen_declared_counts: dict[int, int] = {}
        pen_actual_counts: dict[int, int] = {}
        seen_colors: set[str] = set()
        if not isinstance(pens_raw, list) or len(pens_raw) > MAX_PAGE_STROKES:
            issues.err("E_INVALID_PEN", "pens must be a list", f"{pw_where}.pens")
        else:
            for p_i, p_ent in enumerate(pens_raw):
                p_where = f"{pw_where}.pens[{p_i}]"
                if not isinstance(p_ent, dict):
                    issues.err("E_INVALID_PEN", "pen entry must be an object", p_where)
                    continue
                _check_keys(p_ent, PLOTTER_PEN_KEYS, ("index", "color", "strokes"), p_where, issues)
                idx = p_ent.get("index")
                col = p_ent.get("color")
                cnt = p_ent.get("strokes")
                if not (_is_int(idx) and idx == p_i + 1):
                    issues.err("E_PEN_INDEX_MISMATCH", f"pen index must be sequential 1-based ({p_i + 1}), got {_trunc(idx, 16)!r}", p_where)
                if not (isinstance(col, str) and HEX_COLOR_RE.match(col)):
                    issues.err("E_INVALID_PEN", f"pen color must match ^#[0-9a-f]{{6}}$, got {_trunc(col, 24)!r}", p_where)
                elif col in seen_colors:
                    issues.err("E_PEN_INDEX_MISMATCH", f"duplicate pen color {col}", p_where)
                else:
                    seen_colors.add(col)
                if not (_is_int(cnt) and 1 <= cnt <= MAX_PAGE_STROKES):
                    issues.err("E_INVALID_PEN", f"pen strokes must be int in [1, {MAX_PAGE_STROKES}]", p_where)
                if _is_int(idx) and isinstance(col, str) and _is_int(cnt):
                    pen_color_by_idx[idx] = col
                    pen_declared_counts[idx] = cnt
                    pen_actual_counts[idx] = 0

        # Blocks & strokes
        blocks = pg.get("blocks")
        p_strokes = 0
        p_native = 0
        p_center = 0
        p_extra = 0
        p_down = 0.0
        p_up = 0.0
        pmin_x = pmax_x = pmin_y = pmax_y = None
        prev_end: list[float] | None = None

        if not isinstance(blocks, list) or len(blocks) > MAX_PAGE_STROKES:
            issues.err("E_INVALID_BLOCK", "blocks must be a list", f"{pw_where}.blocks")
            blocks = []

        for bi, blk in enumerate(blocks):
            if budget_hit:
                break
            b_where = f"{pw_where}.blocks[{bi}]"
            if not isinstance(blk, dict):
                issues.err("E_INVALID_BLOCK", "block must be an object", b_where)
                continue
            _check_keys(blk, PLOTTER_BLOCK_KEYS, ("id", "name", "bbox_mm", "strokes"), b_where, issues)
            bid = blk.get("id")
            bname = blk.get("name")
            if not (isinstance(bid, str) and BLOCK_ID_RE.match(bid)):
                issues.err("E_INVALID_BLOCK", f"invalid block id: {_trunc(bid, 40)!r}", b_where)
            if not (isinstance(bname, str) and BLOCK_NAME_RE.match(bname)):
                issues.err("E_INVALID_BLOCK", f"invalid block name: {_trunc(bname, 40)!r}", b_where)
            declared_bb = _check_bbox4(blk.get("bbox_mm"), f"{b_where}.bbox_mm", issues, allow_negative)
            b_strokes = blk.get("strokes")
            if not isinstance(b_strokes, list) or len(b_strokes) < 1 or len(b_strokes) > MAX_PAGE_STROKES:
                issues.err("E_INVALID_BLOCK", "block.strokes must be a non-empty list", b_where)
                continue

            bmin_x = bmax_x = bmin_y = bmax_y = None
            for si, st in enumerate(b_strokes):
                s_where = f"{b_where}.strokes[{si}]"
                if total_strokes >= MAX_STROKES:
                    issues.err("E_LIMIT_EXCEEDED", f"stroke count exceeds {MAX_STROKES}", s_where)
                    budget_hit = True
                    break
                if not isinstance(st, dict):
                    issues.err("E_INVALID_STROKE", "stroke must be an object", s_where)
                    continue
                _check_keys(st, PLOTTER_STROKE_KEYS, ("kind", "color", "pen_index", "pts", "pressure"), s_where, issues)
                kind = st.get("kind")
                if kind == "native":
                    p_native += 1
                elif kind == "centerline":
                    p_center += 1
                elif kind == "extra":
                    p_extra += 1
                else:
                    issues.err("E_INVALID_STROKE", f"invalid stroke kind: {_trunc(kind, 24)!r}", s_where)
                col = st.get("color")
                pidx = st.get("pen_index")
                if not (isinstance(col, str) and HEX_COLOR_RE.match(col)):
                    issues.err("E_INVALID_STROKE", f"invalid stroke color: {_trunc(col, 24)!r}", s_where)
                if not (_is_int(pidx) and pidx in pen_color_by_idx):
                    issues.err("E_PEN_INDEX_MISMATCH", f"pen_index {_trunc(pidx, 16)!r} not found in page.pens", s_where)
                else:
                    pen_actual_counts[pidx] += 1
                    if isinstance(col, str) and pen_color_by_idx[pidx] != col:
                        issues.err(
                            "E_PEN_INDEX_MISMATCH",
                            f"stroke color {col} mismatches pen {pidx} color {pen_color_by_idx[pidx]}",
                            s_where,
                        )
                pts = st.get("pts")
                press = st.get("pressure")
                if not isinstance(pts, list) or len(pts) < 2:
                    issues.err("E_INVALID_STROKE", "pts must be a list of >= 2 points", s_where)
                    continue
                if total_verts + len(pts) > MAX_VERTICES:
                    issues.err("E_LIMIT_EXCEEDED", f"vertex count exceeds {MAX_VERTICES}", s_where)
                    budget_hit = True
                    break
                if not isinstance(press, list) or len(press) != len(pts):
                    issues.err(
                        "E_PRESSURE_MISMATCH",
                        f"pressure length ({len(press) if isinstance(press, list) else 'invalid'}) != pts length ({len(pts)})",
                        s_where,
                    )
                else:
                    for pri, pv in enumerate(press):
                        if not (_is_num(pv) and 0.0 <= float(pv) <= 1.0):
                            issues.err("E_INVALID_PRESSURE", f"pressure[{pri}] must be finite in [0, 1], got {_trunc(pv, 24)!r}", s_where)
                            break
                if "widths_mm" in st:
                    root_comp = data.get("compensation")
                    if kind != "centerline":
                        issues.err("E_INVALID_STROKE", "widths_mm is only allowed on centerline strokes", s_where)
                    elif root_comp is not None and root_comp != "pressure":
                        issues.err("E_INVALID_STROKE", "widths_mm is only allowed when compensation == 'pressure'", s_where)
                    ws = st["widths_mm"]
                    if not isinstance(ws, list) or len(ws) != len(pts):
                        issues.err(
                            "E_WIDTHS_MISMATCH",
                            f"widths_mm length ({len(ws) if isinstance(ws, list) else 'invalid'}) != pts length ({len(pts)})",
                            s_where,
                        )
                    else:
                        for wi, wv in enumerate(ws):
                            if _is_neg_zero(wv):
                                issues.warn("W_NEGATIVE_ZERO", f"negative zero widths_mm[{wi}]", s_where)
                            if not (_is_num(wv) and 0.05 <= float(wv) <= 20.0):
                                issues.err(
                                    "E_INVALID_WIDTH",
                                    f"widths_mm[{wi}] must be finite in [0.05, 20.0], got {_trunc(wv, 24)!r}",
                                    s_where,
                                )
                                break

                clean_pts: list[list[float]] = []
                for pti, pt in enumerate(pts):
                    if not isinstance(pt, list) or len(pt) != 2 or not _is_num(pt[0]) or not _is_num(pt[1]):
                        issues.err("E_INVALID_COORD", f"invalid vertex at index {pti}", s_where)
                        clean_pts = []
                        break
                    x, y = float(pt[0]), float(pt[1])
                    if _is_neg_zero(x) or _is_neg_zero(y):
                        issues.warn("W_NEGATIVE_ZERO", f"negative zero vertex at index {pti}", s_where)
                    if abs(x) > 5000.0 + 1e-6 or abs(y) > 5000.0 + 1e-6:
                        issues.err("E_INVALID_COORD", f"vertex ({x}, {y}) out of [-5000, 5000]", s_where)
                    _check_point_bounds(x, y, width_mm, height_mm, bed_mm, allow_negative, s_where, issues)
                    clean_pts.append([x, y])
                    bmin_x = x if bmin_x is None else min(bmin_x, x)
                    bmax_x = x if bmax_x is None else max(bmax_x, x)
                    bmin_y = y if bmin_y is None else min(bmin_y, y)
                    bmax_y = y if bmax_y is None else max(bmax_y, y)
                if not clean_pts:
                    continue

                p_strokes += 1
                total_strokes += 1
                total_verts += len(clean_pts)
                if prev_end is not None:
                    air_d = math.hypot(clean_pts[0][0] - prev_end[0], clean_pts[0][1] - prev_end[1])
                    if not math.isfinite(air_d):
                        issues.err("E_INVALID_COORD", "non-finite air travel distance", s_where)
                    else:
                        p_up += air_d
                        _push_hotspot(hotspots, hotspot_top, page_num, p_strokes, prev_end, clean_pts[0], air_d)
                prev_end = clean_pts[-1]
                for a, b in zip(clean_pts, clean_pts[1:]):
                    seg_d = math.hypot(b[0] - a[0], b[1] - a[1])
                    if not math.isfinite(seg_d):
                        issues.err("E_INVALID_COORD", "non-finite segment length", s_where)
                        break
                    p_down += seg_d
                    if max_seg is not None and seg_d > max_seg + SEG_TOL_MM:
                        issues.warn("W_SEGMENT_OVER_MAX", f"segment {seg_d:.4f} mm exceeds max_segment_mm {max_seg}", s_where)

            if bmin_x is not None and bmin_y is not None and bmax_x is not None and bmax_y is not None:
                pmin_x = bmin_x if pmin_x is None else min(pmin_x, bmin_x)
                pmax_x = bmax_x if pmax_x is None else max(pmax_x, bmax_x)
                pmin_y = bmin_y if pmin_y is None else min(pmin_y, bmin_y)
                pmax_y = bmax_y if pmax_y is None else max(pmax_y, bmax_y)
                if declared_bb is not None:
                    actual_bb = [bmin_x, bmin_y, bmax_x, bmax_y]
                    if any(abs(declared_bb[i] - actual_bb[i]) > STATS_TOL_MM for i in range(4)):
                        issues.err("E_STATS_MISMATCH", f"block bbox_mm {declared_bb} differs from geometry {[round(v, 4) for v in actual_bb]}", b_where)

        # Verify declared pen stroke counts
        for idx, dec_cnt in pen_declared_counts.items():
            act_cnt = pen_actual_counts.get(idx, 0)
            if dec_cnt != act_cnt:
                issues.err("E_STATS_MISMATCH", f"pen {idx} declares {dec_cnt} strokes but found {act_cnt}", f"{pw_where}.pens")
            pen_summary_out.append({"page": page_num, "index": idx, "color": pen_color_by_idx[idx], "strokes": act_cnt})

        # Verify stats block
        stats = pg.get("stats")
        if not isinstance(stats, dict):
            issues.err("E_INVALID_STATS", "stats must be an object", f"{pw_where}.stats")
        else:
            _check_keys(stats, PLOTTER_STATS_KEYS, PLOTTER_STATS_KEYS, f"{pw_where}.stats", issues)
            for sk, actual in (
                ("strokes", p_strokes),
                ("native_strokes", p_native),
                ("centerline_strokes", p_center),
                ("extra_strokes", p_extra),
            ):
                dv = stats.get(sk)
                if not _is_int(dv) or dv < 0:
                    issues.err("E_INVALID_STATS", f"stats.{sk} must be a non-negative integer", f"{pw_where}.stats")
                elif not budget_hit and dv != actual:
                    issues.err("E_STATS_MISMATCH", f"stats.{sk}={dv} != recomputed {actual}", f"{pw_where}.stats")
            if _is_int(stats.get("strokes")) and _is_int(stats.get("native_strokes")) and _is_int(stats.get("centerline_strokes")) and _is_int(stats.get("extra_strokes")):
                if stats["strokes"] != stats["native_strokes"] + stats["centerline_strokes"] + stats["extra_strokes"]:
                    issues.err("E_STATS_MISMATCH", "stats.strokes != native + centerline + extra", f"{pw_where}.stats")
            if not _is_num(stats.get("pen_down_mm")) or float(stats["pen_down_mm"]) < 0.0:
                issues.err("E_INVALID_STATS", "stats.pen_down_mm must be finite >= 0", f"{pw_where}.stats")
            elif not budget_hit and abs(float(stats["pen_down_mm"]) - p_down) > STATS_TOL_MM:
                issues.err("E_STATS_MISMATCH", f"stats.pen_down_mm={stats['pen_down_mm']} != recomputed {p_down:.4f}", f"{pw_where}.stats")
            if not _is_num(stats.get("air_travel_mm")) or float(stats["air_travel_mm"]) < 0.0:
                issues.err("E_INVALID_STATS", "stats.air_travel_mm must be finite >= 0", f"{pw_where}.stats")
            elif not budget_hit and abs(float(stats["air_travel_mm"]) - p_up) > STATS_TOL_MM:
                issues.err("E_STATS_MISMATCH", f"stats.air_travel_mm={stats['air_travel_mm']} != recomputed {p_up:.4f}", f"{pw_where}.stats")
            if not _is_num(stats.get("estimated_seconds")) or float(stats["estimated_seconds"]) < 0.0:
                issues.err("E_INVALID_STATS", "stats.estimated_seconds must be finite >= 0", f"{pw_where}.stats")
            ink_bb = _check_bbox4(stats.get("ink_bbox_mm"), f"{pw_where}.stats.ink_bbox_mm", issues, allow_negative)
            if ink_bb is not None and not budget_hit:
                expected_bb = [0.0, 0.0, 0.0, 0.0] if pmin_x is None else [pmin_x, pmin_y, pmax_x, pmax_y]
                if any(abs(ink_bb[i] - expected_bb[i]) > STATS_TOL_MM for i in range(4)):
                    issues.err("E_STATS_MISMATCH", f"stats.ink_bbox_mm {ink_bb} != recomputed {[round(v, 4) for v in expected_bb]}", f"{pw_where}.stats")

        total_down += p_down
        total_up += p_up
        if pmin_x is not None and pmin_y is not None and pmax_x is not None and pmax_y is not None:
            gmin_x = pmin_x if gmin_x is None else min(gmin_x, pmin_x)
            gmax_x = pmax_x if gmax_x is None else max(gmax_x, pmax_x)
            gmin_y = pmin_y if gmin_y is None else min(gmin_y, pmin_y)
            gmax_y = pmax_y if gmax_y is None else max(gmax_y, pmax_y)

    bbox_out = None if gmin_x is None else [_round4(gmin_x), _round4(gmin_y), _round4(gmax_x), _round4(gmax_y)]
    return {
        "page_count": len(pages),
        "stroke_count": total_strokes,
        "vertex_count": total_verts,
        "pen_down_mm": _round4(total_down),
        "pen_up_mm": _round4(total_up),
        "bbox_mm": bbox_out,
        "pens": pen_summary_out,
        "air_hotspots": hotspots,
    }


def _scan_wsproj_privacy(obj: Any, where: str, issues: IssueCollector, depth: int = 0) -> None:
    if depth > 16 or not isinstance(obj, dict):
        return
    for key, val in obj.items():
        if _is_sensitive_key(key):
            issues.err("E_WSPROJ_PRIVACY_LEAK", f"sensitive metadata/data key {_trunc(key, 40)!r}", where)
        else:
            _scan_wsproj_privacy(val, f"{where}.{key}", issues, depth + 1)


def _validate_wsproj(
    data: dict[str, Any],
    bed_mm: tuple[float, float] | None,
    allow_negative: bool,
    hotspot_top: int,
    issues: IssueCollector,
) -> dict[str, Any]:
    _check_keys(
        data,
        WSPROJ_ROOT_KEYS,
        ("format", "version", "doc"),
        "root",
        issues,
        extra_code="E_WSPROJ_SCHEMA_LEAK",
        privacy_check=True,
    )
    if data.get("format") != "writerstudio-project":
        issues.err("E_SCHEMA_HEADER", f"format must be 'writerstudio-project', got {_trunc(data.get('format'), 40)!r}", "root")
    if not (_is_int(data.get("version")) and data.get("version") == 1):
        issues.err("E_SCHEMA_HEADER", f"version must be integer 1, got {_trunc(data.get('version'), 40)!r}", "root")

    doc = data.get("doc")
    sheets: list[tuple[int, dict[str, Any]]] = []
    if not isinstance(doc, dict):
        issues.err("E_INVALID_PAGES", "doc must be an object", "doc")
    elif "pages" in doc:
        _check_keys(
            doc,
            WSPROJ_MULTI_DOC_KEYS,
            ("pages", "current_page_index"),
            "doc",
            issues,
            extra_code="E_WSPROJ_SCHEMA_LEAK",
            privacy_check=True,
        )
        cur = doc.get("current_page_index")
        raw_pages = doc.get("pages")
        if not isinstance(raw_pages, list) or len(raw_pages) < 1 or len(raw_pages) > MAX_PAGES:
            issues.err("E_INVALID_PAGES", f"doc.pages must be a list of 1..{MAX_PAGES} items", "doc")
        else:
            if not (_is_int(cur) and 0 <= cur < len(raw_pages)):
                issues.err("E_INVALID_PAGES", f"current_page_index out of range: {_trunc(cur, 16)!r}", "doc")
            for pi, p in enumerate(raw_pages):
                if not isinstance(p, dict):
                    issues.err("E_INVALID_PAGES", "page entry must be an object", f"doc.pages[{pi}]")
                    continue
                _check_keys(
                    p,
                    WSPROJ_NAMED_PAGE_KEYS,
                    ("id", "name", "page", "objects"),
                    f"doc.pages[{pi}]",
                    issues,
                    extra_code="E_WSPROJ_SCHEMA_LEAK",
                    privacy_check=True,
                )
                sheets.append((pi + 1, p))
    else:
        _check_keys(
            doc,
            WSPROJ_SINGLE_DOC_KEYS,
            ("page", "objects"),
            "doc",
            issues,
            extra_code="E_WSPROJ_SCHEMA_LEAK",
            privacy_check=True,
        )
        sheets.append((1, doc))

    total_strokes = 0
    total_verts = 0
    total_down = 0.0
    total_up = 0.0
    gmin_x = gmax_x = gmin_y = gmax_y = None
    hotspots: list[dict[str, Any]] = []
    page_metrics: dict[int, tuple[int, float]] = {}
    page_width_indices: dict[int, list[int]] = {}
    budget_hit = False

    for page_num, sh in sheets:
        if budget_hit:
            break
        pw_where = f"page[{page_num}]"
        p_info = sh.get("page")
        width_mm = 0.0
        height_mm = 0.0
        if not isinstance(p_info, dict):
            issues.err("E_INVALID_PAGE_SIZE", "page must be an object", pw_where)
        else:
            _check_keys(
                p_info,
                WSPROJ_PAGE_KEYS,
                WSPROJ_PAGE_REQ,
                f"{pw_where}.page",
                issues,
                extra_code="E_WSPROJ_SCHEMA_LEAK",
                privacy_check=True,
            )
            if _is_num(p_info.get("width")) and 10.0 <= float(p_info["width"]) <= 1000.0:
                width_mm = float(p_info["width"])
            else:
                issues.err("E_INVALID_PAGE_SIZE", f"page.width out of [10, 1000]: {_trunc(p_info.get('width'), 24)!r}", f"{pw_where}.page")
            if _is_num(p_info.get("height")) and 1.0 <= float(p_info["height"]) <= 5000.0:
                height_mm = float(p_info["height"])
            else:
                issues.err("E_INVALID_PAGE_SIZE", f"page.height out of [1, 5000]: {_trunc(p_info.get('height'), 24)!r}", f"{pw_where}.page")
            if not _is_num(p_info.get("margin")) or float(p_info["margin"]) < 0.0:
                issues.err("E_INVALID_PAGE_SIZE", "page.margin must be finite >= 0", f"{pw_where}.page")
            if "guide" in p_info:
                g = p_info["guide"]
                g_where = f"{pw_where}.page.guide"
                if not isinstance(g, dict):
                    issues.err("E_INVALID_GUIDE", "guide must be an object", g_where)
                else:
                    _check_keys(
                        g,
                        WSPROJ_GUIDE_KEYS,
                        WSPROJ_GUIDE_KEYS,
                        g_where,
                        issues,
                        extra_code="E_WSPROJ_SCHEMA_LEAK",
                        privacy_check=True,
                    )
                    gstyle = g.get("style")
                    if gstyle not in WSPROJ_GUIDE_STYLES:
                        issues.err(
                            "E_WSPROJ_SCHEMA_LEAK",
                            f"wsproj guide.style must be one of {sorted(WSPROJ_GUIDE_STYLES)}, got {_trunc(gstyle, 32)!r}",
                            g_where,
                        )
                    for gk in WSPROJ_GUIDE_KEYS - {"style", "color", "rotation"}:
                        if gk in g and not _is_num(g[gk]):
                            issues.err("E_INVALID_GUIDE", f"guide.{gk} must be a finite number", g_where)
                    if "color" in g and not isinstance(g["color"], str):
                        issues.err("E_INVALID_GUIDE", "guide.color must be a string", g_where)
                    if "rotation" in g and not (_is_int(g["rotation"]) and 0 <= g["rotation"] < 360):
                        issues.err("E_INVALID_GUIDE", "guide.rotation must be int in [0, 359]", g_where)

        objects = sh.get("objects")
        if not isinstance(objects, list) or len(objects) > MAX_PAGE_STROKES:
            issues.err("E_INVALID_BLOCK", "objects must be a list", pw_where)
            objects = []

        p_strokes = 0
        p_down = 0.0
        p_up = 0.0
        prev_end: list[float] | None = None
        for oi, obj in enumerate(objects):
            if budget_hit:
                break
            o_where = f"{pw_where}.objects[{oi}]"
            if not isinstance(obj, dict):
                issues.err("E_INVALID_BLOCK", "object entry must be a dict", o_where)
                continue
            _check_keys(
                obj,
                WSPROJ_OBJECT_KEYS,
                WSPROJ_OBJECT_KEYS,
                o_where,
                issues,
                extra_code="E_WSPROJ_SCHEMA_LEAK",
                privacy_check=True,
            )
            src = obj.get("source")
            if not isinstance(src, dict) or set(src.keys()) != {"kind", "data"} or src.get("kind") != "static" or not isinstance(src.get("data"), dict):
                issues.err("E_WSPROJ_SCHEMA_LEAK", "object.source must be {'kind': 'static', 'data': {}}", o_where)
            elif src["data"]:
                before_errs = issues.error_count
                _scan_wsproj_privacy(src["data"], f"{o_where}.source.data", issues)
                if issues.error_count == before_errs:
                    issues.err("E_WSPROJ_SCHEMA_LEAK", "object.source.data must be empty", o_where)
            tf = obj.get("transform")
            if not (isinstance(tf, list) and len(tf) == 6 and all(_is_num(x) for x in tf)):
                issues.err("E_INVALID_BLOCK", "object.transform must be 6 finite numbers", o_where)
            if not isinstance(obj.get("visible"), bool) or not isinstance(obj.get("locked"), bool):
                issues.err("E_INVALID_BLOCK", "object.visible and locked must be booleans", o_where)
            if not isinstance(obj.get("name"), str):
                issues.err("E_INVALID_BLOCK", "object.name must be a string", o_where)

            sts = obj.get("strokes")
            if not isinstance(sts, list) or len(sts) > MAX_PAGE_STROKES:
                issues.err("E_INVALID_STROKE", "object.strokes must be a list", o_where)
                continue
            for si, st in enumerate(sts):
                s_where = f"{o_where}.strokes[{si}]"
                if total_strokes >= MAX_STROKES:
                    issues.err("E_LIMIT_EXCEEDED", f"stroke count exceeds {MAX_STROKES}", s_where)
                    budget_hit = True
                    break
                if not isinstance(st, dict):
                    issues.err("E_INVALID_STROKE", "stroke must be an object", s_where)
                    continue
                for sk in st:
                    if sk not in WSPROJ_STROKE_KEYS:
                        if sk in WSPROJ_LEAK_STROKE_KEYS:
                            issues.err("E_WSPROJ_SCHEMA_LEAK", f"disallowed plotter field {_trunc(sk, 32)!r} leaked into .wsproj stroke", s_where)
                        else:
                            code = "E_WSPROJ_PRIVACY_LEAK" if _is_sensitive_key(sk) else "E_WSPROJ_SCHEMA_LEAK"
                            issues.err(code, f"disallowed stroke key {_trunc(sk, 32)!r}", s_where)
                for req in ("pts", "closed"):
                    if req not in st:
                        issues.err("E_MISSING_KEY", f"missing required stroke key {req!r}", s_where)
                if "closed" in st and not isinstance(st["closed"], bool):
                    issues.err("E_INVALID_STROKE", "stroke.closed must be boolean", s_where)
                pts = st.get("pts")
                if not isinstance(pts, list) or len(pts) < 1:
                    issues.err("E_INVALID_STROKE", "stroke.pts must be a non-empty list", s_where)
                    continue
                if total_verts + len(pts) > MAX_VERTICES:
                    issues.err("E_LIMIT_EXCEEDED", f"vertex count exceeds {MAX_VERTICES}", s_where)
                    budget_hit = True
                    break
                if "widths" in st:
                    ws = st["widths"]
                    if not isinstance(ws, list) or len(ws) != len(pts) or any(
                        not (_is_num(v) and 0.0 < float(v) <= 20.0) for v in ws
                    ):
                        issues.err("E_INVALID_STROKE", "stroke.widths must be a finite list in (0, 20] matching pts length", s_where)
                    elif isinstance(data.get("metadata"), dict):
                        pan_meta = data["metadata"].get("panache")
                        if isinstance(pan_meta, dict) and pan_meta.get("compensation") != "pressure":
                            issues.err("E_WSPROJ_SCHEMA_LEAK", "stroke.widths is only allowed when compensation == 'pressure'", s_where)
                clean_pts: list[list[float]] = []
                for pti, pt in enumerate(pts):
                    if not isinstance(pt, list) or len(pt) != 2 or not _is_num(pt[0]) or not _is_num(pt[1]):
                        issues.err("E_INVALID_COORD", f"invalid vertex at index {pti}", s_where)
                        clean_pts = []
                        break
                    x, y = float(pt[0]), float(pt[1])
                    if _is_neg_zero(x) or _is_neg_zero(y):
                        issues.warn("W_NEGATIVE_ZERO", f"negative zero vertex at index {pti}", s_where)
                    if abs(x) > 5000.0 + 1e-6 or abs(y) > 5000.0 + 1e-6:
                        issues.err("E_INVALID_COORD", f"vertex ({x}, {y}) out of [-5000, 5000]", s_where)
                    _check_point_bounds(x, y, width_mm, height_mm, bed_mm, allow_negative, s_where, issues)
                    clean_pts.append([x, y])
                    gmin_x = x if gmin_x is None else min(gmin_x, x)
                    gmax_x = x if gmax_x is None else max(gmax_x, x)
                    gmin_y = y if gmin_y is None else min(gmin_y, y)
                    gmax_y = y if gmax_y is None else max(gmax_y, y)
                if not clean_pts:
                    continue
                if "widths" in st:
                    page_width_indices.setdefault(page_num, []).append(p_strokes)
                p_strokes += 1
                total_strokes += 1
                total_verts += len(clean_pts)
                if prev_end is not None:
                    air_d = math.hypot(clean_pts[0][0] - prev_end[0], clean_pts[0][1] - prev_end[1])
                    if not math.isfinite(air_d):
                        issues.err("E_INVALID_COORD", "non-finite air travel distance", s_where)
                    else:
                        p_up += air_d
                        _push_hotspot(hotspots, hotspot_top, page_num, p_strokes, prev_end, clean_pts[0], air_d)
                prev_end = clean_pts[-1]
                for a, b in zip(clean_pts, clean_pts[1:]):
                    seg_d = math.hypot(b[0] - a[0], b[1] - a[1])
                    if not math.isfinite(seg_d):
                        issues.err("E_INVALID_COORD", "non-finite segment length", s_where)
                        break
                    p_down += seg_d

        total_down += p_down
        total_up += p_up
        page_metrics[page_num] = (p_strokes, p_down)

    # Validate optional metadata.panache
    if "metadata" in data:
        meta = data["metadata"]
        if not isinstance(meta, dict):
            issues.err("E_WSPROJ_SCHEMA_LEAK", "metadata must be an object", "metadata")
        else:
            _check_keys(
                meta,
                frozenset({"panache"}),
                (),
                "metadata",
                issues,
                extra_code="E_WSPROJ_SCHEMA_LEAK",
                privacy_check=True,
            )
            if "panache" in meta:
                pan = meta["panache"]
                if not isinstance(pan, dict):
                    issues.err("E_WSPROJ_SCHEMA_LEAK", "metadata.panache must be an object", "metadata.panache")
                else:
                    _check_keys(
                        pan,
                        WSPROJ_META_PANACHE_KEYS,
                        WSPROJ_META_PANACHE_KEYS,
                        "metadata.panache",
                        issues,
                        extra_code="E_WSPROJ_SCHEMA_LEAK",
                        privacy_check=True,
                    )
                    if pan.get("mode") not in ("hybrid", "centerline"):
                        issues.err("E_SCHEMA_HEADER", f"metadata.panache.mode invalid: {_trunc(pan.get('mode'), 24)!r}", "metadata.panache")
                    if not (_is_num(pan.get("pen_mm")) and 0.1 <= float(pan["pen_mm"]) <= 2.0):
                        issues.err("E_SCHEMA_HEADER", "metadata.panache.pen_mm must be finite in [0.1, 2.0]", "metadata.panache")
                    if pan.get("compensation") not in ("off", "light", "full", "pressure"):
                        issues.err("E_SCHEMA_HEADER", f"metadata.panache.compensation invalid: {_trunc(pan.get('compensation'), 24)!r}", "metadata.panache")
                    mpages = pan.get("pages")
                    if not isinstance(mpages, list) or len(mpages) != len(sheets):
                        issues.err("E_STATS_MISMATCH", f"metadata.panache.pages count mismatch vs {len(sheets)} sheets", "metadata.panache")
                    else:
                        for mi, mp in enumerate(mpages):
                            m_where = f"metadata.panache.pages[{mi}]"
                            if not isinstance(mp, dict):
                                issues.err("E_WSPROJ_SCHEMA_LEAK", "metadata page entry must be an object", m_where)
                                continue
                            _check_keys(
                                mp,
                                WSPROJ_META_PAGE_KEYS,
                                WSPROJ_META_PAGE_KEYS,
                                m_where,
                                issues,
                                extra_code="E_WSPROJ_SCHEMA_LEAK",
                                privacy_check=True,
                            )
                            m_strokes = mp.get("strokes")
                            m_nat = mp.get("native_strokes")
                            m_ext = mp.get("extra_strokes")
                            m_kinds = mp.get("stroke_kinds")
                            m_down = mp.get("pen_down_mm")
                            if not (_is_int(mp.get("page")) and 1 <= mp["page"] <= MAX_PAGES):
                                issues.err("E_INVALID_STATS", "metadata page number must be 1..200", m_where)
                            elif len(sheets) > 1 and mp["page"] != mi + 1:
                                issues.err(
                                    "E_STATS_MISMATCH",
                                    f"metadata page number {mp['page']} != expected {mi + 1}",
                                    m_where,
                                )
                            if not (_is_int(m_strokes) and _is_int(m_nat) and _is_int(m_ext) and m_strokes >= 0 and m_nat >= 0 and m_ext >= 0):
                                issues.err("E_INVALID_STATS", "metadata stroke counts must be non-negative integers", m_where)
                            elif not budget_hit:
                                act_s, act_d = page_metrics.get(mi + 1, (0, 0.0))
                                if m_strokes != act_s:
                                    issues.err("E_STATS_MISMATCH", f"metadata strokes={m_strokes} != actual {act_s}", m_where)
                                if not isinstance(m_kinds, str) or len(m_kinds) != m_strokes or any(c not in "CEN" for c in m_kinds):
                                    issues.err("E_STATS_MISMATCH", "metadata stroke_kinds must match stroke count and contain only C/E/N", m_where)
                                else:
                                    if m_kinds.count("N") != m_nat or m_kinds.count("E") != m_ext:
                                        issues.err("E_STATS_MISMATCH", "metadata native/extra counts mismatch stroke_kinds", m_where)
                                    for wi in page_width_indices.get(mi + 1, ()):
                                        if wi < len(m_kinds) and m_kinds[wi] != "C":
                                            issues.err(
                                                "E_WSPROJ_SCHEMA_LEAK",
                                                f"non-centerline stroke[{wi}] ({m_kinds[wi]}) must not carry widths",
                                                m_where,
                                            )
                                            break
                                if pan.get("compensation") == "pressure" and m_ext != 0:
                                    issues.err("E_STATS_MISMATCH", "pressure mode must not emit extra_strokes", m_where)
                                if not (_is_num(m_down) and float(m_down) >= 0.0) or abs(float(m_down) - act_d) > STATS_TOL_MM:
                                    issues.err("E_STATS_MISMATCH", f"metadata pen_down_mm={_trunc(m_down, 24)} != actual {act_d:.4f}", m_where)

    bbox_out = None if gmin_x is None else [_round4(gmin_x), _round4(gmin_y), _round4(gmax_x), _round4(gmax_y)]
    return {
        "page_count": len(sheets),
        "stroke_count": total_strokes,
        "vertex_count": total_verts,
        "pen_down_mm": _round4(total_down),
        "pen_up_mm": _round4(total_up),
        "bbox_mm": bbox_out,
        "pens": [],
        "air_hotspots": hotspots,
    }


def _format_summary(report: dict[str, Any]) -> str:
    status = "PASS" if report["ok"] else "FAIL"
    lines = [
        f"Status: {status} (kind={report['kind']})",
        f"Pages: {report['page_count']}  Strokes: {report['stroke_count']}  Vertices: {report['vertex_count']}",
        f"Pen-down: {report['pen_down_mm']:.2f} mm  Pen-up: {report['pen_up_mm']:.2f} mm",
        f"BBox (mm): {report['bbox_mm']}",
    ]
    if report["pens"]:
        pstr = ", ".join(f"p{p['page']}#{p['index']}:{p['color']}({p['strokes']})" for p in report["pens"][:8])
        lines.append(f"Pens: {pstr}")
    if report["air_hotspots"]:
        lines.append("Top air-travel hotspots:")
        for h in report["air_hotspots"]:
            lines.append(
                f"  - p{h['page']} stroke #{h['stroke_index']}: {h['air_mm']:.2f} mm "
                f"({h['from_mm']} -> {h['to_mm']}) [{h['resume_flag']}]"
            )
    lines.append(f"Errors: {report['error_count']}  Warnings: {report['warning_count']}")
    for e in report["errors"][:10]:
        loc = f" @ {e['where']}" if "where" in e else ""
        lines.append(f"  [ERROR] {e['code']}{loc}: {e['message']}")
    for w in report["warnings"][:10]:
        loc = f" @ {w['where']}" if "where" in w else ""
        lines.append(f"  [WARN]  {w['code']}{loc}: {w['message']}")
    return "\n".join(lines) + "\n"


def _build_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(
        description="Offline preflight verifier for Panache .plotter.json (v1) and .wsproj (v1) files."
    )
    p.add_argument("input", help="Input JSON path, or '-' for stdin")
    p.add_argument("--kind", choices=("auto", "plotter-json", "wsproj"), default="auto")
    p.add_argument("--bed-mm", default=None, help="Physical bed envelope W,H or WxH in mm")
    p.add_argument("--allow-negative", action="store_true", help="Allow negative coordinates")
    p.add_argument("--hotspot-top", type=int, default=5, help="Report top N air-travel jumps (0..100)")
    p.add_argument("--strict", action="store_true", help="Fail (exit 2) on warnings too")
    p.add_argument("--format", choices=("summary", "json"), default="summary")
    p.add_argument("-o", "--output", default=None, help="Write report to file instead of stdout")
    return p


def analyze_json_bytes(
    raw: bytes,
    *,
    kind: str = "auto",
    bed_mm: tuple[float, float] | None = None,
    allow_negative: bool = False,
    hotspot_top: int = 5,
    strict: bool = False,
) -> dict[str, Any]:
    """Validate raw `.plotter.json` v1 or `.wsproj` v1 bytes offline without raising on input defects."""
    if kind not in ("auto", "plotter-json", "wsproj"):
        raise CliError(f"unsupported kind: {_trunc(kind, 40)}")
    if not (0 <= hotspot_top <= 100):
        raise CliError("--hotspot-top must be in 0..100")

    issues = IssueCollector()
    detected_kind = kind
    metrics: dict[str, Any] = {
        "page_count": 0,
        "stroke_count": 0,
        "vertex_count": 0,
        "pen_down_mm": 0.0,
        "pen_up_mm": 0.0,
        "bbox_mm": None,
        "pens": [],
        "air_hotspots": [],
    }
    if len(raw) > MAX_INPUT_BYTES:
        issues.err("E_FILE_TOO_LARGE", f"input exceeds {MAX_INPUT_BYTES} byte limit", "root")
    else:
        ok_parse, data = _decode_json(raw, issues)
        if ok_parse:
            if not isinstance(data, dict):
                issues.err("E_JSON_SYNTAX", "top-level JSON value must be an object", "root")
            else:
                if detected_kind == "auto":
                    fmt = data.get("format")
                    if fmt == "panache-plotter":
                        detected_kind = "plotter-json"
                    elif fmt == "writerstudio-project":
                        detected_kind = "wsproj"
                    else:
                        issues.err(
                            "E_SCHEMA_HEADER",
                            f"cannot auto-detect format: {_trunc(fmt, 40)!r}",
                            "root",
                        )
                if detected_kind == "plotter-json":
                    metrics = _validate_plotter_json(
                        data, bed_mm, allow_negative, hotspot_top, issues
                    )
                elif detected_kind == "wsproj":
                    metrics = _validate_wsproj(
                        data, bed_mm, allow_negative, hotspot_top, issues
                    )

    is_ok = issues.error_count == 0 and (not strict or issues.warning_count == 0)
    return {
        "ok": is_ok,
        "kind": detected_kind,
        **metrics,
        "error_count": issues.error_count,
        "warning_count": issues.warning_count,
        "issues_truncated": issues.truncated,
        "errors": issues.errors,
        "warnings": issues.warnings,
    }


def main(argv: list[str] | None = None) -> int:
    args = _build_parser().parse_args(argv)
    try:
        if not (0 <= args.hotspot_top <= 100):
            raise CliError("--hotspot-top must be in 0..100")
        bed_mm = _parse_bed(args.bed_mm) if args.bed_mm is not None else None
        if args.input == "-":
            raw = sys.stdin.buffer.read(MAX_INPUT_BYTES + 1)
        else:
            path = Path(args.input)
            if not path.is_file():
                raise CliError(f"input file not found: {_trunc(args.input, 120)}")
            with path.open("rb") as fh:
                raw = fh.read(MAX_INPUT_BYTES + 1)
        if len(raw) > MAX_INPUT_BYTES:
            raise CliError(f"input exceeds {MAX_INPUT_BYTES} byte limit")
    except (CliError, OSError) as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1

    report = analyze_json_bytes(
        raw,
        kind=args.kind,
        bed_mm=bed_mm,
        allow_negative=args.allow_negative,
        hotspot_top=args.hotspot_top,
        strict=args.strict,
    )
    is_ok = bool(report["ok"])
    rendered = (
        json.dumps(report, ensure_ascii=False, indent=2, allow_nan=False) + "\n"
        if args.format == "json"
        else _format_summary(report)
    )
    try:
        if args.output is not None:
            Path(args.output).write_text(rendered, encoding="utf-8")
        else:
            sys.stdout.write(rendered)
    except OSError as exc:
        print(f"error: failed to write output: {exc}", file=sys.stderr)
        return 1
    return 0 if is_ok else 2


if __name__ == "__main__":
    raise SystemExit(main())
