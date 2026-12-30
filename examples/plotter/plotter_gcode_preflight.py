#!/usr/bin/env python3
"""Offline G-code safety & firmware preflight verifier for DIY pen plotters.

Zero third-party dependencies (Python 3.10+ stdlib only). Strictly offline:
never opens serial ports, USB devices, or network sockets.

Supports Z-axis lift and all 5 Panache servo/analog lift dialects:
- GRBL 1.1 (`M3 S..` / `M5`)
- Marlin (`M280 P<pin> S<angle>`)
- Klipper (`SET_SERVO SERVO=<name> ANGLE=<angle>`, `PAUSE`)
- grblHAL (`M68 E<port> Q<pct>` / `M67` alias)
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
MAX_COORD_ABS = 100_000.0
MAX_FEED_MM_MIN = 100_000.0
GRBL_LINE_LIMIT = 80
EPS_MM = 1e-3

WORD_RE = re.compile(r"([A-Za-z])([+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?)")
KV_RE = re.compile(r"\b([A-Za-z_][A-Za-z0-9_]*)=([^\s]+)")
LIFT_HINT_RE = re.compile(r";\s*Lift:\s*([A-Za-z0-9_:-]+)")


class CliError(ValueError):
    """Raised when CLI arguments or input bounds are invalid."""


def _parse_bed(raw: str) -> tuple[float, float]:
    parts = raw.split(",")
    if len(parts) != 2:
        raise CliError(f"--bed-mm must be W,H (e.g. 210,297), got {raw!r}")
    try:
        w, h = float(parts[0].strip()), float(parts[1].strip())
    except ValueError as exc:
        raise CliError(f"--bed-mm contains non-numeric value: {raw!r}") from exc
    if not (math.isfinite(w) and math.isfinite(h) and 10.0 <= w <= 10_000.0 and 10.0 <= h <= 10_000.0):
        raise CliError(f"--bed-mm values must be finite in [10, 10000] mm, got {raw!r}")
    return (w, h)


def _trapezoid_seconds(dist_mm: float, feed_mm_min: float, accel_mm_s2: float) -> float:
    if dist_mm <= 0.0 or feed_mm_min <= 0.0:
        return 0.0
    v = feed_mm_min / 60.0
    d_ramp = (v * v) / accel_mm_s2
    if dist_mm >= d_ramp:
        return (dist_mm - d_ramp) / v + 2.0 * (v / accel_mm_s2)
    return 2.0 * math.sqrt(dist_mm / accel_mm_s2)


def _strip_comments(raw_line: str) -> tuple[str, str | None, bool]:
    """Return `(active_command, semicolon_comment, unclosed_paren)`."""
    out: list[str] = []
    semi_comment: str | None = None
    unclosed = False
    i = 0
    n = len(raw_line)
    while i < n:
        ch = raw_line[i]
        if ch == ";":
            semi_comment = raw_line[i + 1 :]
            break
        if ch == "(":
            close = raw_line.find(")", i + 1)
            if close == -1:
                unclosed = True
                break
            i = close + 1
            continue
        if ch == ")":
            unclosed = True
            i += 1
            continue
        out.append(ch)
        i += 1
    return "".join(out).strip(), semi_comment, unclosed


def _round4(val: float) -> float:
    r = round(val, 4)
    return 0.0 if r == 0.0 else r


def _detect_dialect(requested: str, lift_hint: str | None, has_m73: bool, has_m117: bool,
                    has_m280: bool, has_set_servo: bool, has_pause: bool, has_m68: bool) -> str:
    if requested != "auto":
        return requested
    if has_set_servo or has_pause or (lift_hint and "klipper" in lift_hint):
        return "klipper"
    if has_m280 or (lift_hint and "marlin" in lift_hint):
        return "marlin"
    if has_m68 or (lift_hint and "grblhal" in lift_hint):
        return "grblhal"
    if lift_hint and ("grbl" in lift_hint or "laser" in lift_hint or "z" == lift_hint):
        return "grbl-1.1"
    if has_m73 or has_m117:
        return "marlin"
    return "grbl-1.1"


def analyze_gcode(
    text: str,
    dialect: str = "auto",
    bed_mm: tuple[float, float] | None = None,
    z_down_max_mm: float = 0.05,
    accel_mm_s2: float = 500.0,
) -> dict[str, Any]:
    if not (math.isfinite(z_down_max_mm) and -1000.0 <= z_down_max_mm <= 1000.0):
        raise CliError(f"--z-down-max-mm must be finite in [-1000, 1000], got {z_down_max_mm!r}")
    if not (math.isfinite(accel_mm_s2) and 10.0 <= accel_mm_s2 <= 50_000.0):
        raise CliError(f"--accel-mm-s2 must be finite in [10, 50000], got {accel_mm_s2!r}")

    lines = text.splitlines()
    errors: list[dict[str, Any]] = []
    warnings: list[dict[str, Any]] = []

    def add_err(line_no: int, code: str, message: str) -> None:
        errors.append({"line": line_no, "code": code, "message": message})

    def add_warn(line_no: int, code: str, message: str) -> None:
        warnings.append({"line": line_no, "code": code, "message": message})

    # Pre-scan firmware markers for `auto` dialect inference.
    lift_hint: str | None = None
    has_m73 = has_m117 = has_m280 = has_set_servo = has_pause = has_m68 = False
    for raw in lines:
        active, semi, _ = _strip_comments(raw)
        if semi and lift_hint is None:
            m = LIFT_HINT_RE.search(";" + semi)
            if m:
                lift_hint = m.group(1).lower()
        if not active:
            continue
        upper = active.upper()
        head = upper.split()[0]
        if re.match(r"^M73(?![0-9.])", upper):
            has_m73 = True
        elif upper == "M117" or upper.startswith("M117 "):
            has_m117 = True
        elif re.match(r"^M280(?![0-9.])", upper):
            has_m280 = True
        elif head == "SET_SERVO":
            has_set_servo = True
        elif head == "PAUSE":
            has_pause = True
        elif re.match(r"^M6[78](?![0-9.])", upper):
            has_m68 = True

    eff_dialect = _detect_dialect(
        dialect, lift_hint, has_m73, has_m117, has_m280, has_set_servo, has_pause, has_m68
    )

    abs_mode = True
    units_mm = True
    motion_mode: str | None = None
    cur_x = cur_y = 0.0
    cur_z: float | None = None
    feed_mm_min: float | None = None
    pen_down: bool | None = None
    seen_xy_move = False
    lift_mode = "unknown"
    servo_up_val: float | None = None
    servo_kind: str | None = None

    strokes = 0
    pen_lifts = 0
    pen_swaps = 0
    pen_down_mm = 0.0
    air_travel_mm = 0.0
    est_seconds = 0.0
    max_line_chars = 0
    raw_max_line_chars = 0
    seen_program_end = False

    down_min = [math.inf, math.inf]
    down_max = [-math.inf, -math.inf]
    all_min = [math.inf, math.inf]
    all_max = [-math.inf, -math.inf]

    def touch(lo: list[float], hi: list[float], x: float, y: float) -> None:
        if x < lo[0]:
            lo[0] = x
        if y < lo[1]:
            lo[1] = y
        if x > hi[0]:
            hi[0] = x
        if y > hi[1]:
            hi[1] = y

    def set_pen(line_no: int, down: bool) -> None:
        nonlocal pen_down, strokes, pen_lifts
        if pen_down is True and not down:
            pen_lifts += 1
            strokes += 1
        pen_down = down

    def handle_servo_val(line_no: int, kind: str, val: float) -> None:
        nonlocal lift_mode, servo_kind, servo_up_val
        if kind == "marlin_m280":
            lo, hi = 0.0, 180.0
        elif kind == "klipper_set_servo":
            lo, hi = 0.0, 180.0
        elif kind == "grblhal_m68":
            lo, hi = 0.0, 100.0
        else:
            lo, hi = 0.0, 10_000.0
        if not (math.isfinite(val) and lo <= val <= hi):
            add_err(line_no, "E_BAD_NUMBER", f"Servo value {val!r} out of [{lo:g}, {hi:g}] for {kind}")
            return
        if lift_mode == "unknown":
            lift_mode = f"servo:{kind}"
        if servo_kind is None:
            servo_kind = kind
        if kind == "laser_m3":
            set_pen(line_no, val > 1e-6)
            return
        if servo_up_val is None:
            if not seen_xy_move:
                servo_up_val = val
                set_pen(line_no, False)
            else:
                # No pre-XY lift seen; treat first command conservatively as pen down.
                add_warn(line_no, "W_NO_INITIAL_LIFT", f"{kind} set after XY move with no prior pen-up reference")
                set_pen(line_no, True)
        else:
            is_down = abs(val - servo_up_val) > 1e-6
            set_pen(line_no, is_down)

    def check_bed(line_no: int, x: float, y: float) -> None:
        if bed_mm is None:
            return
        bw, bh = bed_mm
        if x < -EPS_MM or y < -EPS_MM or x > bw + EPS_MM or y > bh + EPS_MM:
            add_err(
                line_no,
                "E_BED_BOUNDS",
                f"XY ({x:.3f}, {y:.3f}) mm exceeds bed [0..{bw:g}, 0..{bh:g}] mm",
            )

    for line_no, raw_line in enumerate(lines, start=1):
        raw_max_line_chars = max(raw_max_line_chars, len(raw_line))
        active, _, unclosed = _strip_comments(raw_line)
        if unclosed:
            add_warn(line_no, "W_UNCLOSED_COMMENT", "Unclosed '(' inline comment")
        if not active:
            continue

        max_line_chars = max(max_line_chars, len(active))
        if eff_dialect == "grbl-1.1" and len(active) > GRBL_LINE_LIMIT:
            add_err(
                line_no,
                "E_DIALECT_INCOMPAT",
                f"Active command length {len(active)} exceeds GRBL 1.1 {GRBL_LINE_LIMIT}-char limit",
            )

        upper = active.upper()
        tokens = upper.split()
        head = tokens[0]

        # Handle Klipper extended commands before generic G/M word parsing.
        if head == "SET_SERVO":
            if eff_dialect in ("grbl-1.1", "grblhal", "marlin"):
                add_err(line_no, "E_DIALECT_INCOMPAT", f"SET_SERVO is incompatible with dialect {eff_dialect}")
            kv = {m.group(1): m.group(2) for m in KV_RE.finditer(upper)}
            is_width = "ANGLE" not in kv and "WIDTH" in kv
            raw_ang = kv.get("ANGLE") or kv.get("WIDTH")
            if raw_ang is not None:
                try:
                    ang_val = float(raw_ang)
                except ValueError:
                    add_err(line_no, "E_BAD_NUMBER", f"Invalid SET_SERVO angle: {raw_ang!r}")
                else:
                    if is_width:
                        if not (math.isfinite(ang_val) and 0.0 <= ang_val <= 0.01):
                            add_err(line_no, "E_BAD_NUMBER", f"SET_SERVO WIDTH={ang_val!r} out of [0, 0.01] s")
                        else:
                            if lift_mode == "unknown":
                                lift_mode = "servo:klipper_set_servo"
                            if servo_kind is None:
                                servo_kind = "klipper_set_servo"
                            if servo_up_val is None:
                                if not seen_xy_move:
                                    servo_up_val = ang_val
                                    set_pen(line_no, False)
                                else:
                                    add_warn(line_no, "W_NO_INITIAL_LIFT", "klipper_set_servo set after XY move with no prior pen-up reference")
                                    set_pen(line_no, True)
                            else:
                                set_pen(line_no, abs(ang_val - servo_up_val) > 1e-9)
                    else:
                        handle_servo_val(line_no, "klipper_set_servo", ang_val)
            else:
                add_warn(line_no, "W_INCOMPLETE_SERVO", "SET_SERVO missing ANGLE=/WIDTH= parameter")
            continue

        if head == "PAUSE":
            if eff_dialect in ("grbl-1.1", "grblhal", "marlin"):
                add_err(line_no, "E_DIALECT_INCOMPAT", f"PAUSE is incompatible with dialect {eff_dialect}")
            pen_swaps += 1
            continue

        if upper == "M117" or upper.startswith("M117 "):
            if eff_dialect == "grbl-1.1":
                add_err(line_no, "E_DIALECT_INCOMPAT", "M117 LCD message is incompatible with grbl-1.1")
            continue

        if head == "%":
            continue

        # Generic RS-274 word parsing (G/M/X/Y/Z/F/S/P/E/Q/...).
        words: list[tuple[str, float, str]] = []
        bad_num = False
        pos = 0
        stripped_ws = re.sub(r"\s+", "", upper)
        while pos < len(stripped_ws):
            m = WORD_RE.match(stripped_ws, pos)
            if not m:
                ch = stripped_ws[pos]
                tail = stripped_ws[pos:pos + 16]
                if ch in "XYZFSPQRIEJK.+-0123456789":
                    add_err(line_no, "E_BAD_NUMBER", f"Malformed numeric word near {tail!r}")
                    bad_num = True
                else:
                    add_warn(line_no, "W_UNKNOWN_TOKEN", f"Unparsed token near {tail!r}")
                break
            letter = m.group(1)
            val_str = m.group(2)
            pos = m.end()
            try:
                val = float(val_str)
            except ValueError:
                add_err(line_no, "E_BAD_NUMBER", f"Invalid numeric value for {letter}: {val_str!r}")
                bad_num = True
                continue
            if not math.isfinite(val):
                add_err(line_no, "E_BAD_NUMBER", f"Non-finite value for {letter}: {val_str!r}")
                bad_num = True
                continue
            words.append((letter, val, val_str))

        if bad_num or not words:
            continue

        g_codes: list[int] = []
        m_codes: list[int] = []
        params: dict[str, float] = {}
        for letter, val, val_str in words:
            if letter == "G":
                if abs(val - round(val)) > 1e-9:
                    add_warn(line_no, "W_UNKNOWN_TOKEN", f"Unsupported fractional G-code G{val_str}")
                else:
                    g_codes.append(int(round(val)))
            elif letter == "M":
                if abs(val - round(val)) > 1e-9:
                    add_err(line_no, "E_BAD_NUMBER", f"Non-integer M-code M{val_str}")
                    bad_num = True
                else:
                    m_codes.append(int(round(val)))
            else:
                if letter in params and letter in "XYZFSPQER":
                    add_err(line_no, "E_BAD_NUMBER", f"Duplicate parameter {letter} on the same line")
                    bad_num = True
                params[letter] = val

        # Validate numeric bounds on motion/feed words.
        for axis in ("X", "Y", "Z"):
            if axis in params and abs(params[axis]) > MAX_COORD_ABS:
                add_err(line_no, "E_BAD_NUMBER", f"{axis}{params[axis]} exceeds safe limit ±{MAX_COORD_ABS:g} mm")
                bad_num = True
        if "F" in params:
            f_val = params["F"]
            if f_val <= 0.0 or f_val > MAX_FEED_MM_MIN:
                add_err(line_no, "E_BAD_NUMBER", f"Feedrate F{f_val} must be in (0, {MAX_FEED_MM_MIN:g}] mm/min")
                bad_num = True
            else:
                feed_mm_min = f_val
        if bad_num:
            continue

        for gc in g_codes:
            if gc == 20:
                units_mm = False
                add_err(line_no, "E_NON_METRIC", "G20 inch mode is not supported for metric mm preflight")
            elif gc == 21:
                units_mm = True
            elif gc == 90:
                abs_mode = True
            elif gc == 91:
                abs_mode = False
            elif gc in (0, 1):
                motion_mode = "G0" if gc == 0 else "G1"
            elif gc in (2, 3):
                motion_mode = f"G{gc}"
                add_warn(line_no, "W_ARC_APPROX", f"Arc motion G{gc} approximated as chord for travel/bounds check")
            elif gc == 4:
                p_val = params.get("P", 0.0)
                s_val = params.get("S", 0.0)
                if p_val < 0.0 or s_val < 0.0:
                    add_err(line_no, "E_BAD_NUMBER", f"G4 dwell must be non-negative (P={p_val}, S={s_val})")
                elif s_val > 0.0:
                    est_seconds += s_val
                elif p_val > 0.0:
                    if eff_dialect in ("marlin", "klipper"):
                        est_seconds += p_val / 1000.0
                    else:
                        est_seconds += p_val

        for mc in m_codes:
            if mc in (0, 1, 6):
                pen_swaps += 1
            elif mc in (2, 30):
                seen_program_end = True
            elif mc == 73:
                if eff_dialect == "grbl-1.1":
                    add_err(line_no, "E_DIALECT_INCOMPAT", "M73 progress command is incompatible with grbl-1.1")
                if "P" in params and not (0.0 <= params["P"] <= 100.0):
                    add_err(line_no, "E_BAD_NUMBER", f"M73 P{params['P']} must be in [0, 100]")
                if "R" in params and params["R"] < 0.0:
                    add_err(line_no, "E_BAD_NUMBER", f"M73 R{params['R']} must be non-negative")
            elif mc == 5:
                if lift_mode == "unknown":
                    lift_mode = "servo:laser_m3_m5"
                if servo_kind is None:
                    servo_kind = "laser_m3"
                set_pen(line_no, False)
            elif mc == 3:
                if "S" in params:
                    kind = "laser_m3" if servo_kind == "laser_m3" else "grbl_m3"
                    handle_servo_val(line_no, kind, params["S"])
                else:
                    set_pen(line_no, True)
            elif mc == 280:
                if eff_dialect in ("grbl-1.1", "grblhal", "klipper"):
                    add_err(line_no, "E_DIALECT_INCOMPAT", f"M280 is incompatible with dialect {eff_dialect}")
                if "S" in params:
                    handle_servo_val(line_no, "marlin_m280", params["S"])
                else:
                    add_warn(line_no, "W_INCOMPLETE_SERVO", "M280 missing S parameter")
            elif mc in (68, 67):
                if eff_dialect in ("grbl-1.1", "marlin", "klipper"):
                    add_err(line_no, "E_DIALECT_INCOMPAT", f"M{mc} is incompatible with dialect {eff_dialect}")
                if "Q" in params:
                    handle_servo_val(line_no, "grblhal_m68", params["Q"])
                else:
                    add_warn(line_no, "W_INCOMPLETE_SERVO", f"M{mc} missing Q parameter")

        # Handle coordinate motion if X/Y/Z present with an active G0/G1/G2/G3 mode.
        has_xyz = any(ax in params for ax in ("X", "Y", "Z"))
        if not has_xyz:
            continue
        if motion_mode is None:
            add_warn(line_no, "W_NO_MOTION_MODE", "Axis coordinates emitted without prior G0/G1")
            continue

        scale = 1.0 if units_mm else 25.4
        nx = (params["X"] * scale if abs_mode else cur_x + params["X"] * scale) if "X" in params else cur_x
        ny = (params["Y"] * scale if abs_mode else cur_y + params["Y"] * scale) if "Y" in params else cur_y
        prev_pen_down = pen_down
        if "Z" in params:
            nz = params["Z"] * scale if abs_mode else (cur_z or 0.0) + params["Z"] * scale
            if lift_mode == "unknown":
                lift_mode = "z_axis"
            dz = 0.0 if cur_z is None else abs(nz - cur_z)
            if motion_mode != "G0" and feed_mm_min is None and (dz > 0.0 or cur_z is None):
                add_err(line_no, "E_NO_FEEDRATE", f"{motion_mode} Z move executed before positive F feedrate was set")
            cur_z = nz
            if dz > 0.0:
                z_feed = 3000.0 if motion_mode == "G0" else (feed_mm_min or 600.0)
                est_seconds += _trapezoid_seconds(dz, z_feed, accel_mm_s2)
            set_pen(line_no, nz <= z_down_max_mm)

        xy_dist = math.hypot(nx - cur_x, ny - cur_y)
        if "X" in params or "Y" in params:
            seen_xy_move = True
            check_bed(line_no, nx, ny)
            touch(all_min, all_max, cur_x, cur_y)
            touch(all_min, all_max, nx, ny)

            if motion_mode == "G0":
                if xy_dist > EPS_MM:
                    if prev_pen_down is True:
                        add_err(
                            line_no,
                            "E_DRAG_RAPID",
                            f"Rapid G0 move of {xy_dist:.3f} mm while pen is down",
                        )
                    elif pen_down is None:
                        add_warn(
                            line_no,
                            "W_UNLIFTED_RAPID",
                            f"Rapid G0 move of {xy_dist:.3f} mm before initial pen lift state is established",
                        )
                air_travel_mm += xy_dist
                est_seconds += _trapezoid_seconds(xy_dist, 3600.0, accel_mm_s2)
            else:
                if feed_mm_min is None:
                    add_err(line_no, "E_NO_FEEDRATE", f"{motion_mode} XY move executed before positive F feedrate was set")
                if pen_down is True:
                    pen_down_mm += xy_dist
                    touch(down_min, down_max, cur_x, cur_y)
                    touch(down_min, down_max, nx, ny)
                elif pen_down is False:
                    air_travel_mm += xy_dist
                else:
                    add_warn(line_no, "W_UNKNOWN_PEN_STATE", f"{motion_mode} XY move with unknown pen state")
                est_seconds += _trapezoid_seconds(xy_dist, feed_mm_min or 1800.0, accel_mm_s2)

            cur_x, cur_y = nx, ny

    if pen_down is True:
        add_err(len(lines), "E_END_PEN_DOWN", "Program ends with pen still down")
        strokes += 1
    elif not seen_program_end and eff_dialect in ("grbl-1.1", "grblhal", "marlin") and strokes > 0:
        add_warn(len(lines), "W_NO_PROGRAM_END", "No M2/M30 program-end command found")

    down_bbox = (
        [_round4(down_min[0]), _round4(down_min[1]), _round4(down_max[0]), _round4(down_max[1])]
        if math.isfinite(down_min[0])
        else None
    )
    all_bbox = (
        [_round4(all_min[0]), _round4(all_min[1]), _round4(all_max[0]), _round4(all_max[1])]
        if math.isfinite(all_min[0])
        else None
    )
    final_pen = "down" if pen_down is True else ("up" if pen_down is False else "unknown")

    return {
        "ok": len(errors) == 0,
        "dialect": eff_dialect,
        "lift_mode": lift_mode,
        "lines": len(lines),
        "strokes": strokes,
        "pen_lifts": pen_lifts,
        "pen_swaps": pen_swaps,
        "pen_down_mm": _round4(pen_down_mm),
        "air_travel_mm": _round4(air_travel_mm),
        "pen_down_bbox_mm": down_bbox,
        "all_xy_bbox_mm": all_bbox,
        "final_xy_mm": [_round4(cur_x), _round4(cur_y)],
        "final_pen_state": final_pen,
        "max_line_chars": max_line_chars,
        "raw_max_line_chars": raw_max_line_chars,
        "estimated_seconds": round(est_seconds, 1),
        "errors": errors,
        "warnings": warnings,
    }


def _format_summary(report: dict[str, Any]) -> str:
    status = "PASS" if report["ok"] else "FAIL"
    out = [
        f"Preflight: {status} (dialect={report['dialect']}, lift={report['lift_mode']})",
        f"Lines: {report['lines']} (max active={report['max_line_chars']}, max raw={report['raw_max_line_chars']})",
        f"Strokes: {report['strokes']}, lifts={report['pen_lifts']}, pen_swaps={report['pen_swaps']}",
        f"Travel: pen_down={report['pen_down_mm']:.2f} mm, air={report['air_travel_mm']:.2f} mm, est={report['estimated_seconds']:.1f} s",
        f"Final: xy=({report['final_xy_mm'][0]:.3f}, {report['final_xy_mm'][1]:.3f}) mm, pen={report['final_pen_state']}",
    ]
    if report["pen_down_bbox_mm"] is not None:
        b = report["pen_down_bbox_mm"]
        out.append(f"Pen-down bbox: [{b[0]:.3f}..{b[2]:.3f}, {b[1]:.3f}..{b[3]:.3f}] mm")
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
        description="Offline G-code safety & firmware preflight verifier for DIY pen plotters."
    )
    parser.add_argument("input", nargs="?", default="-", help="G-code file path or '-' for stdin")
    parser.add_argument(
        "--dialect",
        choices=("auto", "grbl-1.1", "grblhal", "marlin", "klipper"),
        default="auto",
        help="Target firmware dialect (default: auto)",
    )
    parser.add_argument("--bed-mm", default=None, help="Optional machine envelope W,H in mm")
    parser.add_argument(
        "--z-down-max-mm",
        type=float,
        default=0.05,
        help="Z threshold (mm) at or below which pen is considered down (default: 0.05)",
    )
    parser.add_argument(
        "--accel-mm-s2",
        type=float,
        default=500.0,
        help="Acceleration (mm/s^2) used for duration estimate (default: 500)",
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
        report = analyze_gcode(
            text,
            dialect=args.dialect,
            bed_mm=bed_mm,
            z_down_max_mm=args.z_down_max_mm,
            accel_mm_s2=args.accel_mm_s2,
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
