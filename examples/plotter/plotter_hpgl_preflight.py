#!/usr/bin/env python3
"""Offline HP-GL safety, pen-carousel & 40 u/mm bounds preflight verifier.

Zero third-party dependencies (Python 3.10+ stdlib only). Strictly offline:
never opens serial ports, USB devices, or network sockets.

Validates classic HP-GL (`.hpgl`) exports for HP 7475A / 7550A, Roland DXY/DPX,
Chiplotle, Inkcut, and DIY HP-GL bridges:
- Rejects `SP` carousel swaps while pen is down (`E_PEN_SWAP_DOWN`).
- Rejects `PD` / pen-down motion while `SP0` (`E_DRAW_WITHOUT_PEN`).
- Enforces carousel slot bounds (`--max-pens`, default 8; 6 for HP 7475A).
- Rejects floating-point or odd coordinate tuples (`E_FLOAT_COORD`, `E_ODD_COORD_COUNT`).
- Checks `VS` (`1..=120 cm/s`) and `FS` (`1..=8`) ranges (`E_PARAM_RANGE`).
- Checks physical envelope (`--bed-mm W,H`) using `--units-per-mm` (default 40.0).
- Safely skips `LB...ETX` (`\\x03`) label payloads without misparsing commands.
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
MAX_COORD_UNITS = 4_000_000
EPS_MM = 1e-3

INT_RE = re.compile(r"^[+-]?\d+$")
NEG_ZERO_RE = re.compile(r"^-\s*0+$")
FLOAT_LIKE_RE = re.compile(r"^[+-]?(?:\d+\.\d*|\.\d+|\d+[eE][+-]?\d+|\d+\.\d*[eE][+-]?\d+)$")
TOKEN_SPLIT_RE = re.compile(r"[\s,]+")

TRANSFORM_CMDS = {"IP", "SC", "RO", "IW"}
KNOWN_PASSIVE_CMDS = {
    "LT",
    "DT",
    "SI",
    "SR",
    "DI",
    "DR",
    "SL",
    "CP",
    "CS",
    "CA",
    "SS",
    "SA",
    "UC",
    "TL",
    "XT",
    "YT",
    "SM",
    "PT",
    "PG",
    "NR",
    "AF",
    "AH",
    "PS",
    "BP",
    "QL",
    "PE",
    "PM",
    "LO",
    "FT",
    "LA",
    "PW",
    "WU",
    "PC",
    "NP",
    "AC",
    "CT",
    "DL",
    "DP",
    "EA",
    "EP",
    "ER",
    "EW",
    "FP",
    "RA",
    "RR",
    "WG",
    "CI",
    "AA",
    "AR",
}


class CliError(ValueError):
    """Raised when CLI arguments or input bounds are invalid."""


def _parse_bed(raw: str) -> tuple[float, float]:
    parts = raw.split(",")
    if len(parts) != 2:
        raise CliError(f"--bed-mm must be W,H (e.g. 297,210), got {raw!r}")
    try:
        w, h = float(parts[0].strip()), float(parts[1].strip())
    except ValueError as exc:
        raise CliError(f"--bed-mm contains non-numeric value: {raw!r}") from exc
    if not (math.isfinite(w) and math.isfinite(h) and 10.0 <= w <= 10_000.0 and 10.0 <= h <= 10_000.0):
        raise CliError(f"--bed-mm values must be finite in [10, 10000] mm, got {raw!r}")
    return (w, h)


def _trapezoid_seconds(dist_mm: float, speed_mm_s: float, accel_mm_s2: float) -> float:
    if dist_mm <= 0.0 or speed_mm_s <= 0.0:
        return 0.0
    d_ramp = (speed_mm_s * speed_mm_s) / accel_mm_s2
    if dist_mm >= d_ramp:
        return (dist_mm - d_ramp) / speed_mm_s + 2.0 * (speed_mm_s / accel_mm_s2)
    return 2.0 * math.sqrt(dist_mm / accel_mm_s2)


def _round4(val: float) -> float:
    r = round(val, 4)
    return 0.0 if r == 0.0 else r


def _split_commands(text: str) -> list[tuple[int, str, str]]:
    """Parse HP-GL stream into `(line_no, mnemonic, args)` tuples.

    Handles `LB...ETX` (`\\x03`) labels safely so label text is never
    re-interpreted as HP-GL mnemonics.
    """
    cmds: list[tuple[int, str, str]] = []
    n = len(text)
    i = 0
    line_no = 1
    while i < n:
        ch = text[i]
        if ch == "\n":
            line_no += 1
            i += 1
            continue
        if ch.isspace() or ch == ";":
            i += 1
            continue
        # Handle optional Escape device-control sequences (e.g. ESC.I / ESC.N).
        if ch == "\x1b":
            j = i + 1
            while j < n and text[j] not in (":", "\n"):
                j += 1
            if j < n and text[j] == ":":
                j += 1
            i = j
            continue
        if ch.isalpha() and i + 1 < n and text[i + 1].isalpha():
            cmd_line = line_no
            mnem = (ch + text[i + 1]).upper()
            i += 2
            if mnem == "LB":
                start = i
                while i < n and text[i] != "\x03":
                    if text[i] == "\n":
                        line_no += 1
                    i += 1
                label = text[start:i]
                if i < n and text[i] == "\x03":
                    i += 1
                    cmds.append((cmd_line, mnem, label))
                else:
                    cmds.append((cmd_line, "LB_UNTERM", label))
                continue
            start = i
            while i < n and text[i] != ";":
                if text[i] == "\n":
                    # Classic HP-GL allows implicit command end at newline when no `;` is present.
                    nxt = i + 1
                    while nxt < n and text[nxt] in (" ", "\t", "\r"):
                        nxt += 1
                    if nxt < n and text[nxt].isalpha() and nxt + 1 < n and text[nxt + 1].isalpha():
                        break
                    line_no += 1
                elif text[i].isascii() and text[i].isalpha() and i + 1 < n and text[i + 1].isascii() and text[i + 1].isalpha():
                    break
                i += 1
            args = text[start:i].strip()
            if i < n and text[i] == ";":
                i += 1
            cmds.append((cmd_line, mnem, args))
            continue
        # Unexpected stray character: advance until `;` or newline.
        start = i
        cmd_line = line_no
        while i < n and text[i] not in (";", "\n"):
            i += 1
        bad = text[start:i].strip()
        if i < n and text[i] == ";":
            i += 1
        cmds.append((cmd_line, "??", bad))
    return cmds


def _parse_arg_tokens(raw_args: str) -> list[str]:
    stripped = raw_args.strip()
    if not stripped:
        return []
    return [tok for tok in TOKEN_SPLIT_RE.split(stripped) if tok]


def _safe_int(tok: str) -> int | None:
    """Parse an integer token without triggering Python's 4300-digit `int()` limit."""
    digits = tok.lstrip("+-0")
    if not digits:
        return 0
    if len(digits) > 18:
        return None
    return -int(digits) if tok.lstrip().startswith("-") else int(digits)


def analyze_hpgl(
    text: str,
    *,
    bed_mm: tuple[float, float] | None = None,
    allow_negative: bool = False,
    max_pens: int = 8,
    units_per_mm: float = 40.0,
    default_velocity_cm_s: float = 38.0,
    accel_mm_s2: float = 500.0,
    max_line_len: int = 80,
) -> dict[str, Any]:
    if not (1 <= max_pens <= 32):
        raise CliError("--max-pens must be an integer in [1, 32]")
    if not (math.isfinite(units_per_mm) and 0.1 <= units_per_mm <= 1000.0):
        raise CliError("--units-per-mm must be finite in [0.1, 1000.0]")
    if not (math.isfinite(default_velocity_cm_s) and 1.0 <= default_velocity_cm_s <= 120.0):
        raise CliError("--default-velocity-cm-s must be finite in [1, 120]")
    if not (math.isfinite(accel_mm_s2) and 10.0 <= accel_mm_s2 <= 50_000.0):
        raise CliError("--accel-mm-s2 must be finite in [10, 50000]")
    if not (32 <= max_line_len <= 4096):
        raise CliError("--max-line-len must be an integer in [32, 4096]")

    errors: list[dict[str, Any]] = []
    warnings: list[dict[str, Any]] = []

    def err(line: int, code: str, message: str) -> None:
        errors.append({"line": line, "code": code, "message": message})

    def warn(line: int, code: str, message: str) -> None:
        warnings.append({"line": line, "code": code, "message": message})

    raw_lines = text.splitlines()
    raw_max_line_chars = 0
    for idx, line in enumerate(raw_lines, start=1):
        line_no_cr = line.rstrip("\r")
        if len(line_no_cr) > raw_max_line_chars:
            raw_max_line_chars = len(line_no_cr)
        if len(line_no_cr) > max_line_len:
            warn(
                idx,
                "W_LINE_LEN",
                f"Line length {len(line_no_cr)} exceeds --max-line-len {max_line_len} (RS-232 FIFO risk)",
            )
        if any(ord(c) > 127 for c in line_no_cr):
            err(idx, "E_NON_ASCII", "Non-ASCII byte found in HP-GL stream")

    initialized = False
    pen_down = False
    active_pen = 0
    abs_mode = True
    pos_x = 0
    pos_y = 0
    velocity_cm_s = default_velocity_cm_s
    force: int | None = None
    pen_swaps = 0
    pen_lifts = 0
    draw_strokes = 0
    in_stroke = False
    pen_down_mm = 0.0
    air_travel_mm = 0.0
    est_seconds = 0.0
    down_bbox: list[float] | None = None
    all_bbox: list[float] | None = None
    pens_stats: dict[int, dict[str, Any]] = {}
    missing_init_warned = False
    rel_warned = False
    neg_warned = False
    transform_warned: set[str] = set()
    unknown_warned: set[str] = set()

    def ensure_init(line: int, mnem: str) -> None:
        nonlocal missing_init_warned
        if not initialized and not missing_init_warned:
            warn(line, "W_MISSING_INIT", f"Command {mnem} appears before IN/DF initialization")
            missing_init_warned = True

    def touch_bbox(bbox: list[float] | None, x_mm: float, y_mm: float) -> list[float]:
        if bbox is None:
            return [_round4(x_mm), _round4(y_mm), _round4(x_mm), _round4(y_mm)]
        return [
            _round4(min(bbox[0], x_mm)),
            _round4(min(bbox[1], y_mm)),
            _round4(max(bbox[2], x_mm)),
            _round4(max(bbox[3], y_mm)),
        ]

    def ensure_pen_entry(slot: int) -> dict[str, Any]:
        entry = pens_stats.get(slot)
        if entry is None:
            entry = {
                "slot": slot,
                "strokes": 0,
                "pen_down_mm": 0.0,
                "velocity_cm_s": round(velocity_cm_s, 1),
                "force": force,
            }
            pens_stats[slot] = entry
        return entry

    def check_target_bounds(line: int, x_u: int, y_u: int) -> None:
        nonlocal neg_warned
        x_mm = x_u / units_per_mm
        y_mm = y_u / units_per_mm
        if bed_mm is not None:
            bw, bh = bed_mm
            min_x = -math.inf if allow_negative else -EPS_MM
            min_y = -math.inf if allow_negative else -EPS_MM
            if x_mm < min_x or y_mm < min_y or x_mm > bw + EPS_MM or y_mm > bh + EPS_MM:
                err(
                    line,
                    "E_BED_BOUNDS",
                    f"Target ({x_mm:.2f}, {y_mm:.2f}) mm ({x_u},{y_u} u) outside bed {bw}x{bh} mm",
                )
        elif not allow_negative and (x_u < 0 or y_u < 0) and not neg_warned:
            warn(
                line,
                "W_NEGATIVE_COORD",
                f"Negative coordinate ({x_u},{y_u} u) without --allow-negative",
            )
            neg_warned = True

    def parse_coord_pairs(line: int, mnem: str, raw_args: str) -> list[tuple[int, int]] | None:
        tokens = _parse_arg_tokens(raw_args)
        if not tokens:
            return []
        vals: list[int] = []
        had_bad = False
        for tok in tokens:
            if NEG_ZERO_RE.match(tok):
                warn(line, "W_NEG_ZERO", f"Negative zero token {tok!r} in {mnem}")
                vals.append(0)
                continue
            if INT_RE.match(tok):
                v = _safe_int(tok)
                if v is None or abs(v) > MAX_COORD_UNITS:
                    err(
                        line,
                        "E_COORD_OVERFLOW",
                        f"Coordinate in {mnem} exceeds safety limit ±{MAX_COORD_UNITS} units",
                    )
                    had_bad = True
                    continue
                vals.append(v)
                continue
            if FLOAT_LIKE_RE.match(tok):
                err(
                    line,
                    "E_FLOAT_COORD",
                    f"Non-integer coordinate {tok!r} in classic HP-GL {mnem} (use integer units)",
                )
                had_bad = True
                continue
            err(line, "E_BAD_NUMBER", f"Malformed coordinate token {tok!r} in {mnem}")
            had_bad = True
        if len(tokens) % 2 != 0:
            err(
                line,
                "E_ODD_COORD_COUNT",
                f"{mnem} has odd coordinate count ({len(tokens)}); expected X,Y pairs",
            )
            return None
        if had_bad:
            return None
        return [(vals[i], vals[i + 1]) for i in range(0, len(vals), 2)]

    def move_to(line: int, x_u: int, y_u: int) -> None:
        nonlocal pos_x, pos_y, pen_down_mm, air_travel_mm, est_seconds
        nonlocal draw_strokes, in_stroke, down_bbox, all_bbox
        check_target_bounds(line, x_u, y_u)
        x0_mm, y0_mm = pos_x / units_per_mm, pos_y / units_per_mm
        x1_mm, y1_mm = x_u / units_per_mm, y_u / units_per_mm
        dist_mm = math.hypot(x1_mm - x0_mm, y1_mm - y0_mm)
        all_bbox = touch_bbox(all_bbox, x1_mm, y1_mm)
        if pen_down:
            if not in_stroke:
                draw_strokes += 1
                in_stroke = True
                if active_pen > 0:
                    entry = ensure_pen_entry(active_pen)
                    entry["strokes"] += 1
            pen_down_mm += dist_mm
            if active_pen > 0:
                entry = ensure_pen_entry(active_pen)
                entry["pen_down_mm"] += dist_mm
            est_seconds += _trapezoid_seconds(dist_mm, velocity_cm_s * 10.0, accel_mm_s2)
            down_bbox = touch_bbox(down_bbox, x0_mm, y0_mm)
            down_bbox = touch_bbox(down_bbox, x1_mm, y1_mm)
        else:
            air_travel_mm += dist_mm
            est_seconds += _trapezoid_seconds(dist_mm, default_velocity_cm_s * 10.0, accel_mm_s2)
        pos_x, pos_y = x_u, y_u

    commands = _split_commands(text)
    for line_no, mnem, raw_args in commands:
        if mnem in ("IN", "DF"):
            initialized = True
            pen_down = False
            in_stroke = False
            abs_mode = True
            velocity_cm_s = default_velocity_cm_s
            force = None
            if mnem == "IN":
                active_pen = 0
                pos_x = 0
                pos_y = 0
            continue

        if mnem == "SP":
            ensure_init(line_no, mnem)
            if pen_down:
                err(
                    line_no,
                    "E_PEN_SWAP_DOWN",
                    f"Pen carousel command SP issued while pen is down (issue PU; before SP)",
                )
            tokens = _parse_arg_tokens(raw_args)
            if not tokens:
                slot = 0
            elif len(tokens) != 1:
                err(line_no, "E_BAD_NUMBER", f"SP expects at most 1 integer slot, got {raw_args!r}")
                continue
            elif NEG_ZERO_RE.match(tokens[0]):
                warn(line_no, "W_NEG_ZERO", f"Negative zero token {tokens[0]!r} in SP")
                slot = 0
            elif INT_RE.match(tokens[0]):
                parsed = _safe_int(tokens[0])
                if parsed is None:
                    err(
                        line_no,
                        "E_INVALID_CAROUSEL_SLOT",
                        f"SP slot exceeds carousel range 0..={max_pens}",
                    )
                    continue
                slot = parsed
            else:
                err(line_no, "E_BAD_NUMBER", f"SP slot must be an integer, got {tokens[0]!r}")
                continue
            if slot < 0 or slot > max_pens:
                err(
                    line_no,
                    "E_INVALID_CAROUSEL_SLOT",
                    f"SP{slot} outside carousel range 0..={max_pens}",
                )
                continue
            if slot != active_pen:
                if active_pen != 0 or slot != 0:
                    pen_swaps += 1
                    est_seconds += 1.2
                active_pen = slot
            continue

        if mnem == "VS":
            ensure_init(line_no, mnem)
            tokens = _parse_arg_tokens(raw_args)
            if not tokens:
                velocity_cm_s = default_velocity_cm_s
                continue
            try:
                v = float(tokens[0])
            except ValueError:
                err(line_no, "E_BAD_NUMBER", f"VS speed is not numeric: {tokens[0]!r}")
                continue
            if not (math.isfinite(v) and 1.0 <= v <= 120.0):
                err(line_no, "E_PARAM_RANGE", f"VS speed {tokens[0]!r} outside 1..=120 cm/s")
                continue
            velocity_cm_s = v
            continue

        if mnem == "FS":
            ensure_init(line_no, mnem)
            tokens = _parse_arg_tokens(raw_args)
            if not tokens:
                force = None
                continue
            if not INT_RE.match(tokens[0]):
                err(line_no, "E_BAD_NUMBER", f"FS force must be an integer, got {tokens[0]!r}")
                continue
            fval = _safe_int(tokens[0])
            if fval is None or not (1 <= fval <= 8):
                err(line_no, "E_PARAM_RANGE", "FS force outside 1..=8")
                continue
            force = fval
            continue

        if mnem == "PU":
            ensure_init(line_no, mnem)
            if pen_down:
                pen_lifts += 1
                est_seconds += 0.08
            pen_down = False
            in_stroke = False
            pairs = parse_coord_pairs(line_no, mnem, raw_args)
            if pairs is None:
                continue
            for dx, dy in pairs:
                tx, ty = (dx, dy) if abs_mode else (pos_x + dx, pos_y + dy)
                move_to(line_no, tx, ty)
            continue

        if mnem == "PD":
            ensure_init(line_no, mnem)
            if active_pen == 0:
                err(line_no, "E_DRAW_WITHOUT_PEN", "PD issued while SP0 (no pen selected)")
            if not pen_down:
                est_seconds += 0.08
            pen_down = True
            pairs = parse_coord_pairs(line_no, mnem, raw_args)
            if pairs is None:
                continue
            if not pairs:
                # Bare `PD;` lowers the pen in place.
                x_mm, y_mm = pos_x / units_per_mm, pos_y / units_per_mm
                all_bbox = touch_bbox(all_bbox, x_mm, y_mm)
                down_bbox = touch_bbox(down_bbox, x_mm, y_mm)
                if not in_stroke:
                    draw_strokes += 1
                    in_stroke = True
                    if active_pen > 0:
                        ensure_pen_entry(active_pen)["strokes"] += 1
            else:
                for dx, dy in pairs:
                    tx, ty = (dx, dy) if abs_mode else (pos_x + dx, pos_y + dy)
                    move_to(line_no, tx, ty)
            continue

        if mnem in ("PA", "PR"):
            ensure_init(line_no, mnem)
            if mnem == "PA":
                abs_mode = True
            else:
                abs_mode = False
                if not rel_warned:
                    warn(
                        line_no,
                        "W_RELATIVE_MODE",
                        "Relative PR mode encountered; verify physical origin before plotting",
                    )
                    rel_warned = True
            if pen_down and active_pen == 0 and raw_args.strip():
                err(line_no, "E_DRAW_WITHOUT_PEN", f"{mnem} moving with pen down while SP0")
            pairs = parse_coord_pairs(line_no, mnem, raw_args)
            if pairs is None:
                continue
            for dx, dy in pairs:
                tx, ty = (dx, dy) if abs_mode else (pos_x + dx, pos_y + dy)
                move_to(line_no, tx, ty)
            continue

        if mnem in TRANSFORM_CMDS:
            if mnem not in transform_warned:
                warn(
                    line_no,
                    "W_TRANSFORM_CMD",
                    f"Scaling/window command {mnem} is not simulated in bed-bounds preflight",
                )
                transform_warned.add(mnem)
            continue

        if mnem == "LB_UNTERM":
            ensure_init(line_no, "LB")
            err(
                line_no,
                "E_UNTERMINATED_LABEL",
                "LB label missing ETX (\\x03) terminator before EOF; trailing commands may be swallowed",
            )
            continue

        if mnem == "LB":
            ensure_init(line_no, "LB")
            continue

        if mnem in KNOWN_PASSIVE_CMDS:
            continue

        if mnem not in unknown_warned:
            warn(line_no, "W_UNKNOWN_CMD", f"Unrecognized HP-GL token {mnem!r}")
            unknown_warned.add(mnem)

    if pen_down:
        err(len(raw_lines) or 1, "E_END_PEN_DOWN", "Job ends with pen down (missing trailing PU;)")
    if active_pen != 0:
        warn(
            len(raw_lines) or 1,
            "W_END_PEN_UNCAPPED",
            f"Job ends with SP{active_pen} still selected (missing trailing SP0; to cap pen)",
        )

    pens_used = []
    for slot in sorted(pens_stats):
        item = dict(pens_stats[slot])
        item["pen_down_mm"] = _round4(item["pen_down_mm"])
        pens_used.append(item)

    is_framing_only = draw_strokes == 0 and air_travel_mm > 0.0
    return {
        "ok": len(errors) == 0,
        "error_count": len(errors),
        "warning_count": len(warnings),
        "commands": len(commands),
        "lines": len(raw_lines),
        "max_line_len": raw_max_line_chars,
        "units_per_mm": units_per_mm,
        "max_pens": max_pens,
        "is_framing_only": is_framing_only,
        "strokes": draw_strokes,
        "pen_lifts": pen_lifts,
        "pen_swaps": pen_swaps,
        "pens_used": pens_used,
        "pen_down_mm": _round4(pen_down_mm),
        "air_travel_mm": _round4(air_travel_mm),
        "pen_down_bbox_mm": down_bbox,
        "all_xy_bbox_mm": all_bbox,
        "final_xy_mm": [_round4(pos_x / units_per_mm), _round4(pos_y / units_per_mm)],
        "final_pen_slot": active_pen,
        "final_pen_state": "down" if pen_down else "up",
        "estimated_seconds": round(est_seconds, 1),
        "errors": errors,
        "warnings": warnings,
    }


def _format_summary(report: dict[str, Any]) -> str:
    status = "PASS" if report["ok"] else "FAIL"
    mode = "framing-only" if report["is_framing_only"] else "plot"
    out = [
        f"HP-GL Preflight: {status} (mode={mode}, max_pens={report['max_pens']}, scale={report['units_per_mm']:g} u/mm)",
        f"Commands: {report['commands']}, lines={report['lines']} (max line={report['max_line_len']} chars)",
        f"Strokes: {report['strokes']}, lifts={report['pen_lifts']}, pen_swaps={report['pen_swaps']}",
        f"Travel: pen_down={report['pen_down_mm']:.2f} mm, air={report['air_travel_mm']:.2f} mm, est={report['estimated_seconds']:.1f} s",
        f"Final: xy=({report['final_xy_mm'][0]:.3f}, {report['final_xy_mm'][1]:.3f}) mm, pen={report['final_pen_state']} (SP{report['final_pen_slot']})",
    ]
    if report["pen_down_bbox_mm"] is not None:
        b = report["pen_down_bbox_mm"]
        out.append(f"Pen-down bbox: [{b[0]:.3f}..{b[2]:.3f}, {b[1]:.3f}..{b[3]:.3f}] mm")
    if report["pens_used"]:
        parts = [
            f"SP{p['slot']}({p['strokes']}st/{p['pen_down_mm']:.1f}mm)" for p in report["pens_used"]
        ]
        out.append("Pens: " + ", ".join(parts))
    if report["errors"]:
        out.append(f"Errors ({len(report['errors'])}):")
        for item in report["errors"][:20]:
            out.append(f"  L{item['line']} [{item['code']}] {item['message']}")
        if len(report["errors"]) > 20:
            out.append(f"  ... ({len(report['errors']) - 20} more)")
    if report["warnings"]:
        out.append(f"Warnings ({len(report['warnings'])}):")
        for item in report["warnings"][:20]:
            out.append(f"  L{item['line']} [{item['code']}] {item['message']}")
        if len(report["warnings"]) > 20:
            out.append(f"  ... ({len(report['warnings']) - 20} more)")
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
        description="Offline HP-GL safety, pen-carousel & 40 u/mm bounds preflight verifier."
    )
    parser.add_argument("input", nargs="?", default="-", help="HP-GL file path or '-' for stdin")
    parser.add_argument("--bed-mm", default=None, help="Optional machine bed W,H in mm")
    parser.add_argument(
        "--allow-negative",
        action="store_true",
        help="Allow negative HP-GL coordinates (center-origin plots)",
    )
    parser.add_argument(
        "--max-pens",
        type=int,
        default=8,
        help="Carousel pen slot count 1..=32 (default: 8; use 6 for HP 7475A)",
    )
    parser.add_argument(
        "--units-per-mm",
        type=float,
        default=40.0,
        help="Plotter units per mm (default: 40.0)",
    )
    parser.add_argument(
        "--default-velocity-cm-s",
        type=float,
        default=38.0,
        help="Default pen speed in cm/s when VS is omitted (default: 38.0)",
    )
    parser.add_argument(
        "--accel-mm-s2",
        type=float,
        default=500.0,
        help="Acceleration (mm/s^2) used for duration estimate (default: 500)",
    )
    parser.add_argument(
        "--max-line-len",
        type=int,
        default=80,
        help="Physical line-length warning threshold for RS-232 safety (default: 80)",
    )
    parser.add_argument(
        "--strict",
        action="store_true",
        help="Treat warnings as failures (exit code 2)",
    )
    parser.add_argument(
        "--format",
        choices=("summary", "json"),
        default="summary",
        help="Output report format (default: summary)",
    )
    parser.add_argument("-o", "--output", default=None, help="Optional output file path")
    args = parser.parse_args(argv)

    try:
        bed_mm = _parse_bed(args.bed_mm) if args.bed_mm is not None else None
        raw_bytes = _read_bounded_bytes(args.input)
        try:
            text = raw_bytes.decode("utf-8")
        except UnicodeDecodeError as exc:
            raise CliError(f"Input is not valid UTF-8: {exc}") from exc
        report = analyze_hpgl(
            text,
            bed_mm=bed_mm,
            allow_negative=args.allow_negative,
            max_pens=args.max_pens,
            units_per_mm=args.units_per_mm,
            default_velocity_cm_s=args.default_velocity_cm_s,
            accel_mm_s2=args.accel_mm_s2,
            max_line_len=args.max_line_len,
        )
    except CliError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 2
    except OSError as exc:
        print(f"error: failed to read input: {exc}", file=sys.stderr)
        return 1

    if args.format == "json":
        rendered = json.dumps(report, ensure_ascii=False, indent=2) + "\n"
    else:
        rendered = _format_summary(report)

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
