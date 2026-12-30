#!/usr/bin/env python3
"""Offline bundle verifier for `panache-plot --out-dir` (and `--pen-layers`) exports.

Zero third-party dependencies (Python 3.10+ stdlib only). Strictly offline:
never opens serial ports, USB devices, or network sockets.

Validates:
- `manifest.json` schema/whitelists, limits, and optional `profile` metadata.
- Flat single-segment filename confinement against path traversal, symlinks
  (`lstat` + `O_NOFOLLOW`), missing/empty/oversized files, duplicates, and
  unlisted extra files (`W_UNLISTED_FILE` unless `--allow-extra-files`).
- In-process delegation to sibling preflight verifiers (`gcode`, `hpgl`, `svg`,
  `dxf`, `plotter_json_preflight`) with profile-aware defaults (`hp7475a` ->
  6-pen carousel, `corexy-marlin` -> `marlin`, `klipper-pen` -> `klipper`,
  default bed = `(manifest.width_mm, manifest.height_mm)`).
- `book.preview.html` strict offline CSP (`default-src 'none'`), zero external
  asset URLs outside `#panache-plotter-data`, and embedded `plotter` v1 payload.
- Cross-checks manifest stroke counts, `pen_layers` sums, and `pen_down_mm`.

Exit codes: `0` pass (or warnings without `--strict`), `2` validation failure
(or warnings with `--strict`), `1` CLI / unreadable bundle root / output IO error.
"""
from __future__ import annotations

import argparse
import json
import math
import os
import re
import stat
import sys
from html.parser import HTMLParser
from pathlib import Path
from typing import Any

_SCRIPT_DIR = str(Path(__file__).resolve().parent)
if _SCRIPT_DIR not in sys.path:
    sys.path.insert(0, _SCRIPT_DIR)

import plotter_dxf_preflight as dxf_pf  # noqa: E402
import plotter_gcode_preflight as gcode_pf  # noqa: E402
import plotter_hpgl_preflight as hpgl_pf  # noqa: E402
import plotter_json_preflight as json_pf  # noqa: E402
import plotter_svg_preflight as svg_pf  # noqa: E402

MAX_MANIFEST_BYTES = 4 * 1024 * 1024
MAX_FILE_BYTES = 24 * 1024 * 1024
MAX_BUNDLE_BYTES = 128 * 1024 * 1024
MAX_PAGES = 200
MAX_PEN_FILES = 64
MAX_LABEL_LEN = 120
MAX_REPORT_ISSUES = 200

VALID_FORMATS = frozenset(
    {
        "json",
        "wsproj",
        "html",
        "svg",
        "dxf",
        "gcode",
        "frame-gcode",
        "frame-pause-gcode",
        "hpgl",
        "frame-hpgl",
    }
)
SINGLE_BOOK_FORMATS = frozenset({"json", "wsproj", "html"})
PEN_LAYER_FORMATS = frozenset({"svg", "dxf", "gcode", "hpgl"})
VALID_PROFILES = frozenset(
    {
        "writerstudio-z",
        "eleksdraw-servo",
        "idraw-grbl",
        "corexy-marlin",
        "klipper-pen",
        "axidraw-svg",
        "hp7475a",
    }
)
GCODE_DIALECTS = ("auto", "grbl-1.1", "grblhal", "marlin", "klipper")

MANIFEST_REQ_KEYS = frozenset(
    {"format", "width_mm", "height_mm", "pen_mm", "pages", "pen_layers", "files"}
)
MANIFEST_OPT_KEYS = frozenset({"profile"})
MANIFEST_ALL_KEYS = MANIFEST_REQ_KEYS | MANIFEST_OPT_KEYS

BOOK_ENTRY_KEYS = frozenset(
    {
        "file",
        "pages",
        "strokes",
        "native_strokes",
        "pen_down_mm",
        "air_travel_mm",
        "estimated_seconds",
    }
)
PAGE_ENTRY_KEYS = frozenset(
    {
        "page",
        "file",
        "strokes",
        "native_strokes",
        "pen_down_mm",
        "air_travel_mm",
        "estimated_seconds",
    }
)
PEN_PAGE_ENTRY_KEYS = frozenset({"page", "pen_layers", "strokes", "pen_files"})
PEN_FILE_ENTRY_KEYS = frozenset(
    {
        "pen_index",
        "color",
        "file",
        "strokes",
        "native_strokes",
        "pen_down_mm",
        "air_travel_mm",
        "estimated_seconds",
    }
)

HEX_COLOR_RE = re.compile(r"\A#[0-9a-fA-F]{6}\Z")
HTML_EXT_ATTRS = frozenset({"src", "href", "action", "data", "srcset", "poster", "formaction", "ping"})
HTML_EXT_ATTR_VAL_RE = re.compile(r"(?:^|[\s,])(?:https?:|wss?:|ftp:|file:|//)", re.IGNORECASE)
HTML_EXT_URL_RE = re.compile(
    r"""(?:\burl\s*\(\s*["']?\s*(?:https?:|wss?:|ftp:|file:|//)|@import\s+(?:url\s*\(\s*)?["']?\s*(?:https?:|//)|\bfetch\s*\(\s*["'`]\s*(?:https?:|//)|\b(?:XMLHttpRequest|WebSocket|EventSource|sendBeacon)\b|\bimport\s*\(\s*["'`]\s*(?:https?:|//)|\b(?:wss?|ftp)://|https?&#)""",
    re.IGNORECASE,
)
HTML_EXT_SCHEME_IN_CSP_RE = re.compile(r"(?:https?:|wss?:|ftp:|file:|blob:|//|\*)", re.IGNORECASE)


class _PreviewHtmlScanner(HTMLParser):
    """Linear-time, comment-safe scanner for Panache offline HTML previews."""

    def __init__(self) -> None:
        super().__init__(convert_charrefs=True)
        self.csp_contents: list[str] = []
        self.payloads: list[str] = []
        self.attr_hits: list[str] = []
        self.shell_chunks: list[str] = []
        self._in_payload = False
        self._payload_buf: list[str] = []
        self._in_code_tag = False

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        t = tag.lower()
        attr_map = {k.lower(): (v or "") for k, v in attrs}
        if t == "meta" and attr_map.get("http-equiv", "").strip().lower() == "content-security-policy":
            self.csp_contents.append(attr_map.get("content", ""))
        for k, v in attr_map.items():
            if k in HTML_EXT_ATTRS and HTML_EXT_ATTR_VAL_RE.search(v.strip()):
                self.attr_hits.append(f"{k}={_trunc(v.strip(), 50)}")
            elif k == "style":
                self.shell_chunks.append(v)
        if t == "script":
            if (
                attr_map.get("id") == "panache-plotter-data"
                and attr_map.get("type", "").strip().lower() == "application/json"
            ):
                self._in_payload = True
                self._payload_buf = []
                self._in_code_tag = False
            else:
                self._in_code_tag = True
        elif t == "style":
            self._in_code_tag = True

    def handle_startendtag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        t = tag.lower()
        attr_map = {k.lower(): (v or "") for k, v in attrs}
        if t == "meta" and attr_map.get("http-equiv", "").strip().lower() == "content-security-policy":
            self.csp_contents.append(attr_map.get("content", ""))
        for k, v in attr_map.items():
            if k in HTML_EXT_ATTRS and HTML_EXT_ATTR_VAL_RE.search(v.strip()):
                self.attr_hits.append(f"{k}={_trunc(v.strip(), 50)}")
            elif k == "style":
                self.shell_chunks.append(v)

    def handle_data(self, data: str) -> None:
        if self._in_payload:
            self._payload_buf.append(data)
        elif self._in_code_tag:
            self.shell_chunks.append(data)

    def handle_endtag(self, tag: str) -> None:
        t = tag.lower()
        if t == "script":
            if self._in_payload:
                self.payloads.append("".join(self._payload_buf))
                self._in_payload = False
                self._payload_buf = []
            self._in_code_tag = False
        elif t == "style":
            self._in_code_tag = False


class CliError(ValueError):
    """Raised on invalid CLI arguments or unreadable bundle root."""


def _trunc(val: Any, limit: int = MAX_LABEL_LEN) -> str:
    raw = str(val)
    clean = "".join(ch if ch.isprintable() else "?" for ch in raw)
    return clean if len(clean) <= limit else clean[: limit - 3] + "..."


def _is_int(v: Any) -> bool:
    return isinstance(v, int) and not isinstance(v, bool)


def _is_num(v: Any) -> bool:
    return (isinstance(v, (int, float)) and not isinstance(v, bool)) and math.isfinite(float(v))


def _round4(v: float) -> float:
    return round(float(v), 4)


def _parse_bed(raw: str) -> tuple[float, float]:
    parts = re.split(r"[,xX]", raw.strip())
    if len(parts) != 2:
        raise CliError(f"--bed-mm must be WxH or W,H in mm, got {_trunc(raw, 40)!r}")
    try:
        w, h = float(parts[0]), float(parts[1])
    except ValueError as exc:
        raise CliError(f"--bed-mm contains non-numeric value: {_trunc(raw, 40)!r}") from exc
    if not (math.isfinite(w) and math.isfinite(h) and 1.0 <= w <= 5000.0 and 1.0 <= h <= 5000.0):
        raise CliError("--bed-mm dimensions must be finite numbers in [1, 5000]")
    return w, h


class BundleIssues:
    def __init__(self) -> None:
        self.error_count = 0
        self.warning_count = 0
        self.truncated = False
        self.errors: list[dict[str, Any]] = []
        self.warnings: list[dict[str, Any]] = []

    def err(self, code: str, message: str, *, where: str = "", file: str = "") -> None:
        self.error_count += 1
        if len(self.errors) < MAX_REPORT_ISSUES:
            item: dict[str, Any] = {"code": code, "message": _trunc(message, 240)}
            if file:
                item["file"] = _trunc(file, MAX_LABEL_LEN)
            if where:
                item["where"] = _trunc(where, MAX_LABEL_LEN)
            self.errors.append(item)
        else:
            self.truncated = True

    def warn(self, code: str, message: str, *, where: str = "", file: str = "") -> None:
        self.warning_count += 1
        if len(self.warnings) < MAX_REPORT_ISSUES:
            item: dict[str, Any] = {"code": code, "message": _trunc(message, 240)}
            if file:
                item["file"] = _trunc(file, MAX_LABEL_LEN)
            if where:
                item["where"] = _trunc(where, MAX_LABEL_LEN)
            self.warnings.append(item)
        else:
            self.truncated = True

    def merge_child(self, child: dict[str, Any], rel_name: str) -> None:
        if child.get("issues_truncated"):
            self.truncated = True
        for e in child.get("errors", []):
            code = str(e.get("code", "E_CHILD"))
            msg = str(e.get("message", "child validation error"))
            where = str(e.get("where", ""))
            if not where and "line" in e:
                where = f"line {e['line']}"
            self.err(code, msg, where=where, file=rel_name)
        for w in child.get("warnings", []):
            code = str(w.get("code", "W_CHILD"))
            msg = str(w.get("message", "child validation warning"))
            where = str(w.get("where", ""))
            if not where and "line" in w:
                where = f"line {w['line']}"
            self.warn(code, msg, where=where, file=rel_name)


def _is_safe_flat_name(name: Any) -> bool:
    if not isinstance(name, str) or not name or len(name) > 200:
        return False
    if name != name.strip() or name in (".", ".."):
        return False
    if any(ch in name for ch in ("/", "\\", ":", "\x00")) or not all(ch.isprintable() for ch in name):
        return False
    return Path(name).name == name


def _read_confined_file(
    bundle_root: Path,
    root_resolved: Path,
    rel_name: Any,
    max_bytes: int,
    issues: BundleIssues,
    where: str,
) -> tuple[bool, bytes]:
    if not _is_safe_flat_name(rel_name):
        issues.err(
            "E_UNSAFE_PATH",
            f"unsafe or non-flat filename: {_trunc(rel_name, 80)!r}",
            where=where,
        )
        return False, b""

    cand = bundle_root / rel_name
    try:
        st = os.lstat(cand)
    except FileNotFoundError:
        issues.err("E_MISSING_FILE", f"listed file does not exist: {_trunc(rel_name)}", where=where, file=rel_name)
        return False, b""
    except OSError as exc:
        issues.err("E_UNSAFE_PATH", f"cannot stat file: {exc}", where=where, file=rel_name)
        return False, b""

    if stat.S_ISLNK(st.st_mode):
        issues.err("E_UNSAFE_PATH", "symlink entries are forbidden inside bundle", where=where, file=rel_name)
        return False, b""
    if not stat.S_ISREG(st.st_mode):
        issues.err("E_UNSAFE_PATH", "listed entry is not a regular file", where=where, file=rel_name)
        return False, b""

    try:
        if cand.resolve(strict=True).parent != root_resolved:
            issues.err("E_UNSAFE_PATH", "resolved path escapes bundle root", where=where, file=rel_name)
            return False, b""
    except OSError as exc:
        issues.err("E_UNSAFE_PATH", f"cannot resolve file path: {exc}", where=where, file=rel_name)
        return False, b""

    if st.st_size == 0:
        issues.err("E_EMPTY_FILE", "listed file is empty (0 bytes)", where=where, file=rel_name)
        return False, b""
    if st.st_size > max_bytes:
        issues.err(
            "E_FILE_TOO_LARGE",
            f"file size {st.st_size} exceeds {max_bytes} byte limit",
            where=where,
            file=rel_name,
        )
        return False, b""

    flags = os.O_RDONLY | getattr(os, "O_NOFOLLOW", 0) | getattr(os, "O_NONBLOCK", 0)
    try:
        fd = os.open(cand, flags)
    except OSError as exc:
        issues.err("E_UNSAFE_PATH", f"refusing to open file safely: {exc}", where=where, file=rel_name)
        return False, b""

    try:
        with os.fdopen(fd, "rb") as fh:
            fst = os.fstat(fh.fileno())
            if not stat.S_ISREG(fst.st_mode):
                issues.err("E_UNSAFE_PATH", "opened descriptor is not a regular file", where=where, file=rel_name)
                return False, b""
            raw = fh.read(max_bytes + 1)
    except OSError as exc:
        issues.err("E_MISSING_FILE", f"failed reading file: {exc}", where=where, file=rel_name)
        return False, b""

    if not raw:
        issues.err("E_EMPTY_FILE", "listed file is empty (0 bytes)", where=where, file=rel_name)
        return False, b""
    if len(raw) > max_bytes:
        issues.err("E_FILE_TOO_LARGE", f"file exceeds {max_bytes} byte limit", where=where, file=rel_name)
        return False, b""
    return True, raw


def _check_exact_keys(
    obj: dict[str, Any],
    expected: frozenset[str],
    where: str,
    issues: BundleIssues,
    file: str = "manifest.json",
) -> bool:
    keys = set(obj.keys())
    ok = True
    missing = sorted(expected - keys)
    extra = sorted(keys - expected)
    if missing:
        issues.err(
            "E_MANIFEST_SCHEMA",
            f"missing required keys: {', '.join(_trunc(k, 40) for k in missing[:6])}",
            where=where,
            file=file,
        )
        ok = False
    if extra:
        issues.err(
            "E_MANIFEST_SCHEMA",
            f"unexpected keys: {', '.join(_trunc(k, 40) for k in extra[:6])}",
            where=where,
            file=file,
        )
        ok = False
    return ok


def _check_stats_nums(
    entry: dict[str, Any], where: str, issues: BundleIssues
) -> tuple[bool, int, int, float, float, float]:
    strokes = entry.get("strokes")
    native = entry.get("native_strokes")
    pdown = entry.get("pen_down_mm")
    air = entry.get("air_travel_mm")
    est = entry.get("estimated_seconds")
    ok = True
    if not (_is_int(strokes) and strokes >= 0):
        issues.err("E_MANIFEST_SCHEMA", "strokes must be a non-negative integer", where=where, file="manifest.json")
        ok = False
        strokes = 0
    if not (_is_int(native) and 0 <= native <= strokes):
        issues.err(
            "E_MANIFEST_SCHEMA",
            "native_strokes must be an integer in 0..strokes",
            where=where,
            file="manifest.json",
        )
        ok = False
        native = 0
    parsed_floats: dict[str, float] = {}
    for name, val in (("pen_down_mm", pdown), ("air_travel_mm", air), ("estimated_seconds", est)):
        if not (_is_num(val) and float(val) >= 0.0):
            issues.err(
                "E_MANIFEST_SCHEMA",
                f"{name} must be a finite non-negative number",
                where=where,
                file="manifest.json",
            )
            ok = False
            parsed_floats[name] = 0.0
        else:
            parsed_floats[name] = float(val)
    return (
        ok,
        int(strokes),
        int(native),
        parsed_floats["pen_down_mm"],
        parsed_floats["air_travel_mm"],
        parsed_floats["estimated_seconds"],
    )


def _format_ext(fmt: str) -> str:
    if fmt == "svg":
        return "svg"
    if fmt == "dxf":
        return "dxf"
    if fmt in ("hpgl", "frame-hpgl"):
        return "hpgl"
    return "gcode"


def _analyze_html_preview(
    raw: bytes,
    rel_name: str,
    entry_pages: int,
    entry_strokes: int,
    entry_pen_down: float,
    eff_bed_mm: tuple[float, float],
    allow_negative: bool,
    issues: BundleIssues,
) -> dict[str, Any]:
    try:
        text = raw.decode("utf-8")
    except UnicodeDecodeError as exc:
        issues.err("E_HTML_PAYLOAD", f"HTML preview is not valid UTF-8: {exc}", file=rel_name)
        return {"ok": False, "kind": "html", "error_count": 1, "warning_count": 0}

    sub = json_pf.IssueCollector()
    scanner = _PreviewHtmlScanner()
    scanner.feed(text)
    scanner.close()

    if not scanner.csp_contents:
        sub.err("E_HTML_CSP_MISSING", "missing Content-Security-Policy meta tag", "head")
    else:
        has_default_none = False
        for csp_val in scanner.csp_contents:
            if "default-src 'none'" in csp_val.lower():
                has_default_none = True
            if HTML_EXT_SCHEME_IN_CSP_RE.search(csp_val):
                sub.err("E_HTML_EXTERNAL_ASSET", "CSP allows external or wildcard origin", "head")
        if not has_default_none:
            sub.err("E_HTML_CSP_MISSING", "CSP must include default-src 'none'", "head")

    if scanner.attr_hits:
        sub.err(
            "E_HTML_EXTERNAL_ASSET",
            f"forbidden external URL attribute in HTML shell: {scanner.attr_hits[0]}",
            "html",
        )
    else:
        shell_code = "\n".join(scanner.shell_chunks)
        ext_m = HTML_EXT_URL_RE.search(shell_code)
        if ext_m is not None:
            sub.err(
                "E_HTML_EXTERNAL_ASSET",
                f"forbidden external URL or network API in HTML shell: {_trunc(ext_m.group(0), 60)!r}",
                "html",
            )

    payload_text: str | None = None
    if len(scanner.payloads) != 1:
        sub.err(
            "E_HTML_PAYLOAD",
            f"expected exactly 1 #panache-plotter-data JSON script, found {len(scanner.payloads)}",
            "body",
        )
    else:
        payload_text = scanner.payloads[0]

    p_metrics: dict[str, Any] = {"page_count": 0, "stroke_count": 0, "pen_down_mm": 0.0}
    if payload_text is not None:
        ok_parse, payload = json_pf._decode_json(payload_text.encode("utf-8"), sub)
        if ok_parse:
            if not isinstance(payload, dict) or not isinstance(payload.get("plotter"), dict) or not isinstance(payload.get("viewer"), dict):
                sub.err("E_HTML_PAYLOAD", "embedded payload must contain object keys 'plotter' and 'viewer'", "script")
            else:
                p_metrics = json_pf._validate_plotter_json(
                    payload["plotter"], eff_bed_mm, allow_negative, 3, sub
                )
                if p_metrics["page_count"] != entry_pages:
                    sub.err(
                        "E_STATS_MISMATCH",
                        f"embedded HTML page_count={p_metrics['page_count']} != manifest {entry_pages}",
                        "plotter",
                    )
                if p_metrics["stroke_count"] != entry_strokes:
                    sub.err(
                        "E_STATS_MISMATCH",
                        f"embedded HTML stroke_count={p_metrics['stroke_count']} != manifest {entry_strokes}",
                        "plotter",
                    )
                # Without merge gap HTML plotter pen_down_mm matches closely; allow upper margin for merge/frame
                if p_metrics["pen_down_mm"] > entry_pen_down + max(0.15, 0.01 * entry_pen_down):
                    sub.err(
                        "E_STATS_MISMATCH",
                        f"embedded HTML pen_down_mm={p_metrics['pen_down_mm']:.4f} exceeds manifest {entry_pen_down:.4f}",
                        "plotter",
                    )

    child_dict = {
        "ok": sub.error_count == 0,
        "kind": "html",
        "page_count": p_metrics.get("page_count", 0),
        "stroke_count": p_metrics.get("stroke_count", 0),
        "pen_down_mm": p_metrics.get("pen_down_mm", 0.0),
        "error_count": sub.error_count,
        "warning_count": sub.warning_count,
        "errors": sub.errors,
        "warnings": sub.warnings,
    }
    issues.merge_child(child_dict, rel_name)
    return child_dict


def _run_per_file_analyzer(
    fmt: str,
    raw: bytes,
    rel_name: str,
    entry_strokes: int,
    entry_pen_down: float,
    eff_bed_mm: tuple[float, float],
    allow_negative: bool,
    max_pens: int,
    gcode_dialect: str,
    issues: BundleIssues,
) -> dict[str, Any]:
    if fmt == "svg":
        try:
            text = raw.decode("utf-8")
        except UnicodeDecodeError as exc:
            issues.err("E_INVALID_UTF8", f"SVG is not valid UTF-8: {exc}", file=rel_name)
            return {"ok": False, "kind": "svg", "error_count": 1, "warning_count": 0}
        before_errs = issues.error_count
        res = svg_pf.analyze_svg(
            text,
            bed_mm=eff_bed_mm,
            allow_negative=allow_negative,
            require_physical_units=True,
            axidraw_layers=True,
        )
        issues.merge_child(res, rel_name)
        sc = int(res.get("stroke_count", 0))
        pd = float(res.get("pen_down_mm", 0.0))
        if sc != entry_strokes:
            issues.err("E_STATS_MISMATCH", f"SVG stroke_count={sc} != manifest {entry_strokes}", file=rel_name)
        tol = max(0.05, 0.002 * entry_pen_down)
        if abs(pd - entry_pen_down) > tol:
            issues.err("E_STATS_MISMATCH", f"SVG pen_down_mm={pd:.4f} != manifest {entry_pen_down:.4f}", file=rel_name)
        return {
            "ok": bool(res.get("ok")) and sc == entry_strokes and abs(pd - entry_pen_down) <= tol,
            "file": rel_name,
            "kind": "svg",
            "strokes": sc,
            "pen_down_mm": _round4(pd),
            "error_count": issues.error_count - before_errs,
            "warning_count": len(res.get("warnings", [])),
        }

    if fmt == "dxf":
        try:
            text = raw.decode("ascii")
        except UnicodeDecodeError as exc:
            issues.err("E_BINARY_DXF", f"DXF must be ASCII: {exc}", file=rel_name)
            return {"ok": False, "kind": "dxf", "error_count": 1, "warning_count": 0}
        before_errs = issues.error_count
        res = dxf_pf.analyze_dxf(
            text,
            bed_mm=eff_bed_mm,
            allow_negative=allow_negative,
            require_r12=True,
            require_mm_units=True,
            include_guide_layer=False,
        )
        issues.merge_child(res, rel_name)
        sc = int(res.get("stroke_count", 0))
        pd = float(res.get("pen_down_mm", 0.0))
        if sc != entry_strokes:
            issues.err("E_STATS_MISMATCH", f"DXF stroke_count={sc} != manifest {entry_strokes}", file=rel_name)
        tol = max(0.05, 0.002 * entry_pen_down)
        if abs(pd - entry_pen_down) > tol:
            issues.err("E_STATS_MISMATCH", f"DXF pen_down_mm={pd:.4f} != manifest {entry_pen_down:.4f}", file=rel_name)
        return {
            "ok": bool(res.get("ok")) and sc == entry_strokes and abs(pd - entry_pen_down) <= tol,
            "file": rel_name,
            "kind": "dxf",
            "strokes": sc,
            "pen_down_mm": _round4(pd),
            "error_count": issues.error_count - before_errs,
            "warning_count": len(res.get("warnings", [])),
        }

    if fmt in ("hpgl", "frame-hpgl"):
        try:
            text = raw.decode("ascii")
        except UnicodeDecodeError as exc:
            issues.err("E_INVALID_UTF8", f"HP-GL must be ASCII: {exc}", file=rel_name)
            return {"ok": False, "kind": fmt, "error_count": 1, "warning_count": 0}
        before_errs = issues.error_count
        res = hpgl_pf.analyze_hpgl(
            text,
            bed_mm=eff_bed_mm,
            allow_negative=allow_negative,
            max_pens=max_pens,
        )
        issues.merge_child(res, rel_name)
        sc = int(res.get("strokes", 0))
        pd = float(res.get("pen_down_mm", 0.0))
        stats_ok = True
        if fmt == "frame-hpgl":
            if not res.get("is_framing_only") or sc != 0:
                issues.err(
                    "E_STATS_MISMATCH",
                    f"frame-hpgl must be framing-only with 0 strokes (got framing={res.get('is_framing_only')}, strokes={sc})",
                    file=rel_name,
                )
                stats_ok = False
        else:
            if sc > entry_strokes or (entry_strokes > 0 and sc < 1):
                issues.err(
                    "E_STATS_MISMATCH",
                    f"HP-GL strokes={sc} incompatible with manifest strokes={entry_strokes}",
                    file=rel_name,
                )
                stats_ok = False
            tol = max(0.15, 0.01 * entry_pen_down)
            if abs(pd - entry_pen_down) > tol:
                issues.err(
                    "E_STATS_MISMATCH",
                    f"HP-GL pen_down_mm={pd:.4f} != manifest {entry_pen_down:.4f}",
                    file=rel_name,
                )
                stats_ok = False
        return {
            "ok": bool(res.get("ok")) and stats_ok,
            "file": rel_name,
            "kind": fmt,
            "strokes": sc,
            "pen_down_mm": _round4(pd),
            "error_count": issues.error_count - before_errs,
            "warning_count": int(res.get("warning_count", len(res.get("warnings", [])))),
        }

    # gcode / frame-gcode / frame-pause-gcode
    try:
        text = raw.decode("ascii")
    except UnicodeDecodeError as exc:
        issues.err("E_INVALID_UTF8", f"G-code must be ASCII: {exc}", file=rel_name)
        return {"ok": False, "kind": fmt, "error_count": 1, "warning_count": 0}
    before_errs = issues.error_count
    res = gcode_pf.analyze_gcode(text, dialect=gcode_dialect, bed_mm=eff_bed_mm)
    issues.merge_child(res, rel_name)
    sc = int(res.get("strokes", 0))
    pd = float(res.get("pen_down_mm", 0.0))
    stats_ok = True
    if fmt == "frame-gcode":
        if sc != 0:
            issues.err("E_STATS_MISMATCH", f"frame-gcode must have 0 strokes, got {sc}", file=rel_name)
            stats_ok = False
    else:
        if sc > entry_strokes or (entry_strokes > 0 and sc < 1):
            issues.err(
                "E_STATS_MISMATCH",
                f"G-code strokes={sc} incompatible with manifest strokes={entry_strokes}",
                file=rel_name,
            )
            stats_ok = False
        tol = max(0.15, 0.01 * entry_pen_down)
        if abs(pd - entry_pen_down) > tol:
            issues.err(
                "E_STATS_MISMATCH",
                f"G-code pen_down_mm={pd:.4f} != manifest {entry_pen_down:.4f}",
                file=rel_name,
            )
            stats_ok = False
    return {
        "ok": bool(res.get("ok")) and stats_ok,
        "file": rel_name,
        "kind": fmt,
        "strokes": sc,
        "pen_down_mm": _round4(pd),
        "error_count": issues.error_count - before_errs,
        "warning_count": len(res.get("warnings", [])),
    }


def analyze_bundle(
    bundle_dir: Path,
    *,
    bed_mm: tuple[float, float] | None = None,
    allow_negative: bool = False,
    max_pens: int | None = None,
    gcode_dialect: str = "auto",
    allow_extra_files: bool = False,
    strict: bool = False,
) -> dict[str, Any]:
    """Validate a `panache-plot --out-dir` bundle directory offline."""
    if not bundle_dir.exists() or not bundle_dir.is_dir():
        raise CliError(f"bundle directory not found: {_trunc(bundle_dir)}")
    if gcode_dialect not in GCODE_DIALECTS:
        raise CliError(f"unsupported --gcode-dialect: {_trunc(gcode_dialect, 40)}")
    if max_pens is not None and not (1 <= max_pens <= 256):
        raise CliError("--max-pens must be in 1..256")

    root_resolved = bundle_dir.resolve(strict=True)
    issues = BundleIssues()
    file_reports: list[dict[str, Any]] = []
    listed_names: set[str] = set()
    total_bytes = 0
    manifest_format: str | None = None
    manifest_profile: str | None = None
    manifest_pages = 0
    manifest_pen_layers = False
    eff_bed_mm = bed_mm

    ok_m, m_raw = _read_confined_file(
        bundle_dir, root_resolved, "manifest.json", MAX_MANIFEST_BYTES, issues, "manifest.json"
    )
    manifest: Any = None
    if ok_m:
        total_bytes += len(m_raw)
        sub = json_pf.IssueCollector()
        ok_parse, manifest = json_pf._decode_json(m_raw, sub)
        if not ok_parse:
            issues.merge_child({"errors": sub.errors, "warnings": sub.warnings}, "manifest.json")
            manifest = None

    if manifest is not None:
        if not isinstance(manifest, dict):
            issues.err("E_MANIFEST_SCHEMA", "manifest.json root must be a JSON object", file="manifest.json")
        else:
            m_keys = set(manifest.keys())
            missing = sorted(MANIFEST_REQ_KEYS - m_keys)
            extra = sorted(m_keys - MANIFEST_ALL_KEYS)
            if missing:
                issues.err(
                    "E_MANIFEST_SCHEMA",
                    f"manifest missing required keys: {', '.join(missing)}",
                    file="manifest.json",
                )
            if extra:
                issues.err(
                    "E_MANIFEST_SCHEMA",
                    f"manifest unexpected keys: {', '.join(_trunc(k, 40) for k in extra[:6])}",
                    file="manifest.json",
                )

            fmt = manifest.get("format")
            if not isinstance(fmt, str) or fmt not in VALID_FORMATS:
                issues.err("E_MANIFEST_SCHEMA", f"invalid format: {_trunc(fmt, 40)!r}", file="manifest.json")
            else:
                manifest_format = fmt

            w_mm, h_mm, p_mm = manifest.get("width_mm"), manifest.get("height_mm"), manifest.get("pen_mm")
            dims_ok = True
            if not (_is_num(w_mm) and 0.0 < float(w_mm) <= 5000.0):
                issues.err("E_MANIFEST_SCHEMA", "width_mm must be finite in (0, 5000]", file="manifest.json")
                dims_ok = False
            if not (_is_num(h_mm) and 0.0 < float(h_mm) <= 5000.0):
                issues.err("E_MANIFEST_SCHEMA", "height_mm must be finite in (0, 5000]", file="manifest.json")
                dims_ok = False
            if not (_is_num(p_mm) and 0.0 < float(p_mm) <= 50.0):
                issues.err("E_MANIFEST_SCHEMA", "pen_mm must be finite in (0, 50]", file="manifest.json")
            if eff_bed_mm is None and dims_ok:
                eff_bed_mm = (float(w_mm), float(h_mm))

            pages = manifest.get("pages")
            if not (_is_int(pages) and 1 <= pages <= MAX_PAGES):
                issues.err("E_MANIFEST_SCHEMA", f"pages must be integer in 1..{MAX_PAGES}", file="manifest.json")
            else:
                manifest_pages = int(pages)

            pen_layers = manifest.get("pen_layers")
            if not isinstance(pen_layers, bool):
                issues.err("E_MANIFEST_SCHEMA", "pen_layers must be a boolean", file="manifest.json")
            else:
                manifest_pen_layers = pen_layers
                if manifest_pen_layers and manifest_format is not None and manifest_format not in PEN_LAYER_FORMATS:
                    issues.err(
                        "E_MANIFEST_SCHEMA",
                        f"pen_layers=true is not supported for format {manifest_format!r}",
                        file="manifest.json",
                    )

            if "profile" in manifest:
                prof = manifest["profile"]
                if not isinstance(prof, str) or prof not in VALID_PROFILES:
                    issues.err("E_MANIFEST_SCHEMA", f"unknown profile: {_trunc(prof, 40)!r}", file="manifest.json")
                else:
                    manifest_profile = prof

            eff_max_pens = max_pens if max_pens is not None else (6 if manifest_profile == "hp7475a" else 8)
            eff_dialect = gcode_dialect
            if eff_dialect == "auto":
                if manifest_profile == "corexy-marlin":
                    eff_dialect = "marlin"
                elif manifest_profile == "klipper-pen":
                    eff_dialect = "klipper"

            files = manifest.get("files")
            if not isinstance(files, list):
                issues.err("E_MANIFEST_SCHEMA", "files must be an array", file="manifest.json")
            elif manifest_format is not None and manifest_pages > 0 and eff_bed_mm is not None:
                bundle_cap_hit = False

                def consume_file(rel: Any, where: str) -> tuple[bool, bytes]:
                    nonlocal total_bytes, bundle_cap_hit
                    if isinstance(rel, str) and rel in listed_names:
                        issues.err("E_DUPLICATE_FILE", f"duplicate file entry: {_trunc(rel)}", where=where, file=rel)
                        return False, b""
                    if _is_safe_flat_name(rel):
                        listed_names.add(rel)
                    remaining = MAX_BUNDLE_BYTES - total_bytes
                    if bundle_cap_hit or remaining <= 0:
                        if not bundle_cap_hit:
                            issues.err(
                                "E_BUNDLE_TOO_LARGE",
                                f"bundle exceeds {MAX_BUNDLE_BYTES} byte total cap",
                                where=where,
                                file=rel if isinstance(rel, str) else "",
                            )
                            bundle_cap_hit = True
                        return False, b""
                    ok_f, data = _read_confined_file(
                        bundle_dir,
                        root_resolved,
                        rel,
                        min(MAX_FILE_BYTES, remaining),
                        issues,
                        where,
                    )
                    if not ok_f:
                        return False, b""
                    if total_bytes + len(data) > MAX_BUNDLE_BYTES:
                        issues.err(
                            "E_BUNDLE_TOO_LARGE",
                            f"bundle exceeds {MAX_BUNDLE_BYTES} byte total cap",
                            where=where,
                            file=rel,
                        )
                        bundle_cap_hit = True
                        return False, b""
                    total_bytes += len(data)
                    return True, data

                if manifest_format in SINGLE_BOOK_FORMATS:
                    if len(files) != 1:
                        issues.err(
                            "E_MANIFEST_SCHEMA",
                            f"single-book format {manifest_format!r} must have exactly 1 file entry, got {len(files)}",
                            file="manifest.json",
                        )
                    else:
                        entry = files[0]
                        if not isinstance(entry, dict):
                            issues.err("E_MANIFEST_SCHEMA", "files[0] must be an object", where="files[0]", file="manifest.json")
                        else:
                            _check_exact_keys(entry, BOOK_ENTRY_KEYS, "files[0]", issues)
                            _, e_strokes, _, e_down, e_air, _ = _check_stats_nums(entry, "files[0]", issues)
                            e_pages = entry.get("pages")
                            if not _is_int(e_pages) or e_pages != manifest_pages:
                                issues.err(
                                    "E_STATS_MISMATCH",
                                    f"files[0].pages={_trunc(e_pages, 20)} != manifest pages={manifest_pages}",
                                    where="files[0]",
                                    file="manifest.json",
                                )
                            expected_name = {
                                "json": "book.plotter.json",
                                "wsproj": "book.wsproj",
                                "html": "book.preview.html",
                            }[manifest_format]
                            rel = entry.get("file")
                            ok_f, raw = consume_file(rel, "files[0].file")
                            if isinstance(rel, str) and _is_safe_flat_name(rel) and rel != expected_name:
                                issues.err(
                                    "E_MANIFEST_SCHEMA",
                                    f"expected filename {expected_name!r}, got {_trunc(rel, 80)!r}",
                                    where="files[0].file",
                                    file="manifest.json",
                                )
                            if ok_f:
                                if manifest_format in ("json", "wsproj"):
                                    kind = "plotter-json" if manifest_format == "json" else "wsproj"
                                    res = json_pf.analyze_json_bytes(
                                        raw,
                                        kind=kind,
                                        bed_mm=eff_bed_mm,
                                        allow_negative=allow_negative,
                                        hotspot_top=3,
                                    )
                                    issues.merge_child(res, rel)
                                    stats_ok = True
                                    if res["page_count"] != e_pages:
                                        issues.err("E_STATS_MISMATCH", f"page_count={res['page_count']} != manifest {e_pages}", file=rel)
                                        stats_ok = False
                                    if res["stroke_count"] != e_strokes:
                                        issues.err("E_STATS_MISMATCH", f"stroke_count={res['stroke_count']} != manifest {e_strokes}", file=rel)
                                        stats_ok = False
                                    if abs(res["pen_down_mm"] - e_down) > json_pf.STATS_TOL_MM:
                                        issues.err("E_STATS_MISMATCH", f"pen_down_mm={res['pen_down_mm']:.4f} != manifest {e_down:.4f}", file=rel)
                                        stats_ok = False
                                    if abs(res["pen_up_mm"] - e_air) > json_pf.STATS_TOL_MM:
                                        issues.err("E_STATS_MISMATCH", f"air_travel_mm={res['pen_up_mm']:.4f} != manifest {e_air:.4f}", file=rel)
                                        stats_ok = False
                                    file_reports.append(
                                        {
                                            "ok": bool(res["ok"]) and stats_ok,
                                            "file": rel,
                                            "kind": kind,
                                            "pages": res["page_count"],
                                            "strokes": res["stroke_count"],
                                            "pen_down_mm": res["pen_down_mm"],
                                            "error_count": res["error_count"],
                                            "warning_count": res["warning_count"],
                                        }
                                    )
                                else:
                                    res = _analyze_html_preview(
                                        raw,
                                        rel,
                                        manifest_pages,
                                        e_strokes,
                                        e_down,
                                        eff_bed_mm,
                                        allow_negative,
                                        issues,
                                    )
                                    file_reports.append(
                                        {
                                            "ok": bool(res["ok"]),
                                            "file": rel,
                                            "kind": "html",
                                            "pages": res.get("page_count", 0),
                                            "strokes": res.get("stroke_count", 0),
                                            "pen_down_mm": res.get("pen_down_mm", 0.0),
                                            "error_count": res["error_count"],
                                            "warning_count": res["warning_count"],
                                        }
                                    )
                else:
                    ext = _format_ext(manifest_format)
                    if len(files) != manifest_pages:
                        issues.err(
                            "E_MANIFEST_SCHEMA",
                            f"files length {len(files)} != manifest pages {manifest_pages}",
                            file="manifest.json",
                        )
                    for idx, entry in enumerate(files):
                        where = f"files[{idx}]"
                        if not isinstance(entry, dict):
                            issues.err("E_MANIFEST_SCHEMA", f"{where} must be an object", where=where, file="manifest.json")
                            continue
                        p_num = entry.get("page")
                        if not _is_int(p_num) or p_num != idx + 1:
                            issues.err(
                                "E_STATS_MISMATCH",
                                f"{where}.page={_trunc(p_num, 20)} != expected {idx + 1}",
                                where=where,
                                file="manifest.json",
                            )
                        if manifest_pen_layers:
                            _check_exact_keys(entry, PEN_PAGE_ENTRY_KEYS, where, issues)
                            if entry.get("pen_layers") is not True:
                                issues.err("E_MANIFEST_SCHEMA", f"{where}.pen_layers must be true", where=where, file="manifest.json")
                            p_strokes = entry.get("strokes")
                            if not (_is_int(p_strokes) and p_strokes >= 0):
                                issues.err("E_MANIFEST_SCHEMA", f"{where}.strokes must be non-negative int", where=where, file="manifest.json")
                                p_strokes = 0
                            p_files = entry.get("pen_files")
                            if not isinstance(p_files, list) or len(p_files) > MAX_PEN_FILES:
                                issues.err("E_MANIFEST_SCHEMA", f"{where}.pen_files must be an array (<= {MAX_PEN_FILES})", where=where, file="manifest.json")
                                continue
                            if not p_files and p_strokes > 0:
                                issues.err("E_STATS_MISMATCH", f"{where}.pen_files empty despite strokes={p_strokes}", where=where, file="manifest.json")
                            pen_sum = 0
                            for pi, pf in enumerate(p_files):
                                p_where = f"{where}.pen_files[{pi}]"
                                if not isinstance(pf, dict):
                                    issues.err("E_MANIFEST_SCHEMA", f"{p_where} must be an object", where=p_where, file="manifest.json")
                                    continue
                                _check_exact_keys(pf, PEN_FILE_ENTRY_KEYS, p_where, issues)
                                _, pf_strokes, _, pf_down, _, _ = _check_stats_nums(pf, p_where, issues)
                                pen_sum += pf_strokes
                                pidx = pf.get("pen_index")
                                pcol = pf.get("color")
                                if not _is_int(pidx) or pidx != pi + 1:
                                    issues.err("E_MANIFEST_SCHEMA", f"{p_where}.pen_index={_trunc(pidx, 20)} != {pi + 1}", where=p_where, file="manifest.json")
                                if not (isinstance(pcol, str) and HEX_COLOR_RE.match(pcol)):
                                    issues.err("E_MANIFEST_SCHEMA", f"{p_where}.color invalid: {_trunc(pcol, 24)!r}", where=p_where, file="manifest.json")
                                    pcol_hex = ""
                                else:
                                    pcol_hex = pcol[1:].lower()
                                rel = pf.get("file")
                                ok_f, raw = consume_file(rel, f"{p_where}.file")
                                if isinstance(rel, str) and _is_safe_flat_name(rel) and pcol_hex and _is_int(pidx):
                                    expected_pf = f"page-{idx + 1:03d}-pen{pidx}-{pcol_hex}.{ext}"
                                    if rel != expected_pf:
                                        issues.err(
                                            "E_MANIFEST_SCHEMA",
                                            f"expected pen-layer filename {expected_pf!r}, got {_trunc(rel, 80)!r}",
                                            where=f"{p_where}.file",
                                            file="manifest.json",
                                        )
                                if ok_f:
                                    file_reports.append(
                                        _run_per_file_analyzer(
                                            manifest_format,
                                            raw,
                                            rel,
                                            pf_strokes,
                                            pf_down,
                                            eff_bed_mm,
                                            allow_negative,
                                            eff_max_pens,
                                            eff_dialect,
                                            issues,
                                        )
                                    )
                            if pen_sum != p_strokes:
                                issues.err(
                                    "E_STATS_MISMATCH",
                                    f"{where} pen_files strokes sum ({pen_sum}) != page strokes ({p_strokes})",
                                    where=where,
                                    file="manifest.json",
                                )
                        else:
                            _check_exact_keys(entry, PAGE_ENTRY_KEYS, where, issues)
                            _, e_strokes, _, e_down, _, _ = _check_stats_nums(entry, where, issues)
                            rel = entry.get("file")
                            ok_f, raw = consume_file(rel, f"{where}.file")
                            expected_name = f"page-{idx + 1:03d}.{ext}"
                            if isinstance(rel, str) and _is_safe_flat_name(rel) and rel != expected_name:
                                issues.err(
                                    "E_MANIFEST_SCHEMA",
                                    f"expected filename {expected_name!r}, got {_trunc(rel, 80)!r}",
                                    where=f"{where}.file",
                                    file="manifest.json",
                                )
                            if ok_f:
                                file_reports.append(
                                    _run_per_file_analyzer(
                                        manifest_format,
                                        raw,
                                        rel,
                                        e_strokes,
                                        e_down,
                                        eff_bed_mm,
                                        allow_negative,
                                        eff_max_pens,
                                        eff_dialect,
                                        issues,
                                    )
                                )

    # Check for unlisted files/symlinks inside bundle root.
    if not allow_extra_files:
        try:
            with os.scandir(bundle_dir) as it:
                for de in sorted(it, key=lambda e: e.name):
                    if de.name == "manifest.json" or de.name in listed_names:
                        continue
                    try:
                        dst = os.lstat(de.path)
                        if stat.S_ISLNK(dst.st_mode):
                            target = Path(de.path).resolve(strict=False)
                            if target.parent != root_resolved:
                                issues.err(
                                    "E_UNSAFE_PATH",
                                    "unlisted symlink escapes bundle root",
                                    file=de.name,
                                )
                                continue
                    except OSError:
                        pass
                    issues.warn("W_UNLISTED_FILE", "file or directory is not listed in manifest.json", file=de.name)
        except OSError as exc:
            issues.warn("W_UNLISTED_FILE", f"could not scan bundle directory: {exc}")

    is_ok = issues.error_count == 0 and (not strict or issues.warning_count == 0)
    return {
        "ok": is_ok,
        "bundle_dir": _trunc(bundle_dir, 240),
        "format": manifest_format,
        "profile": manifest_profile,
        "pages": manifest_pages,
        "pen_layers": manifest_pen_layers,
        "bed_mm": [round(eff_bed_mm[0], 4), round(eff_bed_mm[1], 4)] if eff_bed_mm else None,
        "files_checked": len(file_reports),
        "total_bytes": total_bytes,
        "file_reports": file_reports,
        "error_count": issues.error_count,
        "warning_count": issues.warning_count,
        "issues_truncated": issues.truncated,
        "errors": issues.errors,
        "warnings": issues.warnings,
    }


def _format_summary(report: dict[str, Any]) -> str:
    status = "PASS" if report["ok"] else "FAIL"
    prof = report["profile"] or "-"
    lines = [
        f"Status: {status} (format={report['format']}, profile={prof}, pen_layers={report['pen_layers']})",
        f"Pages: {report['pages']}  Files checked: {report['files_checked']}  Bytes: {report['total_bytes']}",
        f"Bed (mm): {report['bed_mm']}",
        f"Errors: {report['error_count']}  Warnings: {report['warning_count']}",
    ]
    for e in report["errors"][:15]:
        f = f"[{e['file']}] " if "file" in e else ""
        w = f" @ {e['where']}" if "where" in e else ""
        lines.append(f"  [ERROR] {f}{e['code']}{w}: {e['message']}")
    for w in report["warnings"][:10]:
        f = f"[{w['file']}] " if "file" in w else ""
        loc = f" @ {w['where']}" if "where" in w else ""
        lines.append(f"  [WARN]  {f}{w['code']}{loc}: {w['message']}")
    return "\n".join(lines) + "\n"


def _build_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(
        description="Offline preflight verifier for `panache-plot --out-dir` export bundles."
    )
    p.add_argument("bundle_dir", help="Path to the `--out-dir` bundle directory")
    p.add_argument("--bed-mm", default=None, help="Physical bed envelope WxH or W,H in mm")
    p.add_argument("--allow-negative", action="store_true", help="Allow negative coordinates")
    p.add_argument("--max-pens", type=int, default=None, help="Override HP-GL carousel slot limit (default: 6 for hp7475a, else 8)")
    p.add_argument("--gcode-dialect", choices=GCODE_DIALECTS, default="auto", help="Override G-code dialect check")
    p.add_argument("--allow-extra-files", action="store_true", help="Do not warn on unlisted files in bundle directory")
    p.add_argument("--strict", action="store_true", help="Fail (exit 2) on warnings too")
    p.add_argument("--format", choices=("summary", "json"), default="summary")
    p.add_argument("-o", "--output", default=None, help="Write report to file instead of stdout")
    return p


def main(argv: list[str] | None = None) -> int:
    args = _build_parser().parse_args(argv)
    try:
        bed_mm = _parse_bed(args.bed_mm) if args.bed_mm is not None else None
        report = analyze_bundle(
            Path(args.bundle_dir),
            bed_mm=bed_mm,
            allow_negative=args.allow_negative,
            max_pens=args.max_pens,
            gcode_dialect=args.gcode_dialect,
            allow_extra_files=args.allow_extra_files,
            strict=args.strict,
        )
    except (CliError, OSError) as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1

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
    return 0 if report["ok"] else 2


if __name__ == "__main__":
    raise SystemExit(main())
