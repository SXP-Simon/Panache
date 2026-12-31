"""使用 WriterStudio 的项目和回放模块，在本机检查 Panache 导出的静态 .wsproj。"""
import argparse
import json
import math
from pathlib import Path
from tempfile import TemporaryDirectory

try:
    import fontTools  # noqa: F401  Missing fontTools silently drops objects in 0.4.5.
    from writerstudio.machine.config import GCodeConfig
    from writerstudio.machine.gcode_gen import collect_strokes, generate_from_document
    from writerstudio.machine.gcode_parser import parse_gcode
    from writerstudio.project import load_project, save_project
except ModuleNotFoundError as exc:
    raise SystemExit(f"缺少 {exc.name}，请使用含 fontTools 的 Python 环境并将 WriterStudio 源码根目录加入 PYTHONPATH") from exc


def require(condition, message):
    if not condition:
        raise ValueError(message)


def unique(items):
    obj = dict(items)
    require(len(obj) == len(items), "JSON 包含重复字段")
    return obj


def fields(obj, names):
    require(isinstance(obj, dict) and obj.keys() == set(names.split()),
            f"仅接受 Panache 原始工程，预期字段为 {names}")


def number(value):
    return type(value) in (int, float) and math.isfinite(value)


GUIDE_KEYS = set(
    "style grid_x grid_y line_spacing double_gap top_margin bottom_margin "
    "left_margin right_margin baseline_offset line_width color rotation".split()
)


def validate_guide(guide, n):
    fields(guide, " ".join(sorted(GUIDE_KEYS)))
    require(guide["style"] in ("grid", "lines", "double_lines", "none"), f"第 {n} 页辅助线样式无效")
    for key, lo, hi in (
        ("grid_x", 1, 500), ("grid_y", 1, 500), ("line_spacing", 2, 100),
        ("double_gap", 0.5, 20), ("top_margin", 0, 200), ("bottom_margin", 0, 200),
        ("left_margin", 0, 200), ("right_margin", 0, 200), ("baseline_offset", -20, 20),
        ("line_width", 0.5, 6),
    ):
        require(number(guide[key]) and lo <= guide[key] <= hi, f"第 {n} 页辅助线参数 {key} 无效")
    color = guide["color"]
    require(isinstance(color, str) and (
        color == "" or (color.startswith("#") and len(color) in (4, 7)
                        and all(c in "0123456789abcdefABCDEF" for c in color[1:]))
    ), f"第 {n} 页辅助线颜色无效")
    require(type(guide["rotation"]) is int and guide["rotation"] in (0, 90, 180, 270),
            f"第 {n} 页辅助线旋转角度无效")


def validate(data):
    """Whitelist the Panache subset before handing even a temporary copy to WriterStudio."""
    has_meta = isinstance(data, dict) and "metadata" in data
    fields(data, "format version doc metadata" if has_meta else "format version doc")
    require(data["format"] == "writerstudio-project" and type(data["version"]) is int
            and data["version"] == 1, "需要 WriterStudio v1 工程")
    doc = data["doc"]
    multi = isinstance(doc, dict) and "pages" in doc
    if multi:
        fields(doc, "pages current_page_index")
        require(has_meta and type(doc["current_page_index"]) is int and doc["current_page_index"] == 0
                and isinstance(doc["pages"], list)
                and 2 <= len(doc["pages"]) <= 200, "多页工程结构错误")
    pages = doc["pages"] if multi else [doc]
    meta = None
    if has_meta:
        fields(data["metadata"], "panache")
        meta = data["metadata"]["panache"]
        fields(meta, "mode pen_mm compensation pages")
        require(meta["mode"] in ("hybrid", "centerline") and number(meta["pen_mm"])
                and 0.1 <= meta["pen_mm"] <= 2
                and meta["compensation"] in ("off", "light", "full", "pressure")
                and isinstance(meta["pages"], list) and len(meta["pages"]) == len(pages),
                "Panache 导出参数或页数有误")

    total_strokes = total_points = 0
    for n, sheet in enumerate(pages, 1):
        fields(sheet, "id name page objects" if multi else "page objects")
        if multi:
            require(sheet["id"] == f"panache-{n}" and sheet["name"] == f"Panache {n}", "页序错误")
        spec = sheet["page"]
        require(isinstance(spec, dict)
                and {"width", "height", "margin"} <= spec.keys()
                <= {"width", "height", "margin", "preset_name", "guide"},
                f"第 {n} 页字段无效")
        w, h = spec["width"], spec["height"]
        require(all(number(v) and 10 <= v <= 1000 for v in (w, h))
                and number(spec["margin"]) and spec["margin"] == 0,
                f"第 {n} 页尺寸无效")
        if "preset_name" in spec:
            require(isinstance(spec["preset_name"], str), f"第 {n} 页纸张预设名无效")
        if "guide" in spec:
            validate_guide(spec["guide"], n)
        objs = sheet["objects"]
        require(isinstance(objs, list) and 1 <= len(objs) <= 128,
                f"第 {n} 页对象数量无效")
        expected_names = ["Panache"] if len(objs) == 1 else [f"Panache {k}" for k in range(1, len(objs) + 1)]
        require(all(isinstance(o, dict) for o in objs), f"第 {n} 页对象格式无效")
        strokes = []
        prev_min_y = math.inf
        for obj, expected_name in zip(objs, expected_names):
            fields(obj, "name source strokes transform visible locked")
            require(obj["name"] == expected_name and obj["source"] == {"kind": "static", "data": {}}
                    and obj["transform"] == [1, 0, 0, 1, 0, 0] and all(map(number, obj["transform"]))
                    and obj["visible"] is True and obj["locked"] is False, "仅接受未编辑的 Panache 静态对象")
            part = obj["strokes"]
            require(isinstance(part, list) and 1 <= len(part) <= 25_000, f"第 {n} 页对象笔画数无效")
            min_y = math.inf
            max_y = -math.inf
            for stroke in part:
                if isinstance(stroke, dict) and "widths" in stroke:
                    fields(stroke, "pts closed widths")
                else:
                    fields(stroke, "pts closed")
                pts = stroke["pts"]
                require(stroke["closed"] is False and isinstance(pts, list) and len(pts) >= 2
                        and all(isinstance(p, list) and len(p) == 2 and all(map(number, p))
                                and 0 <= p[0] <= w and 0 <= p[1] <= h for p in pts)
                        and all(a != b for a, b in zip(pts, pts[1:])),
                        f"第 {n} 页笔路无效或坐标越界")
                if "widths" in stroke:
                    require(not meta or meta["compensation"] == "pressure",
                            f"第 {n} 页仅笔压模式允许包含 widths")
                    ws = stroke["widths"]
                    require(isinstance(ws, list) and len(ws) == len(pts)
                            and all(number(v) and 0 < v <= 20 for v in ws),
                            f"第 {n} 页 widths 无效或与 pts 长度不匹配")
                for _, y in pts:
                    min_y = min(min_y, y)
                    max_y = max(max_y, y)
            if len(objs) > 1:
                require(prev_min_y > max_y + 2.0, f"第 {n} 页对象纵向间距不足或重叠")
                prev_min_y = min_y
            strokes.extend(part)
        require(1 <= len(strokes) <= 25_000, f"第 {n} 页笔画数无效")
        count = sum(len(stroke["pts"]) for stroke in strokes)
        total_strokes += len(strokes)
        total_points += count
        require(count <= 500_000 and total_strokes <= 60_000 and total_points <= 800_000,
                "路径超过 Panache 工程上限")
        if meta:
            row = meta["pages"][n - 1]
            names = "page strokes native_strokes extra_strokes pen_down_mm"
            if isinstance(row, dict) and "stroke_kinds" in row:
                names += " stroke_kinds"
            fields(row, names)
            length = math.fsum(math.dist(a, b) for s in strokes for a, b in zip(s["pts"], s["pts"][1:]))
            require(all(type(row[k]) is int and row[k] >= 0
                        for k in ("page", "strokes", "native_strokes", "extra_strokes"))
                    and 1 <= row["page"] <= 200 and (not multi or row["page"] == n)
                    and row["strokes"] == len(strokes) >= row["native_strokes"] + row["extra_strokes"]
                    and number(row["pen_down_mm"]) and math.isclose(row["pen_down_mm"], length)
                    and (meta["mode"] == "hybrid" or not row["native_strokes"])
                    and (meta["compensation"] not in ("off", "pressure") or not row["extra_strokes"]),
                    f"第 {n} 页导出统计与笔路不符")
            if "stroke_kinds" in row:
                kinds = row["stroke_kinds"]
                require(isinstance(kinds, str) and len(kinds) == len(strokes)
                        and set(kinds) <= set("CEN")
                        and kinds.count("N") == row["native_strokes"]
                        and kinds.count("E") == row["extra_strokes"],
                        f"第 {n} 页来源标记与笔路不符")
                require(
                    all("widths" not in s for s, k in zip(strokes, kinds) if k != "C"),
                    f"第 {n} 页非中心线笔画不得包含 widths",
                )
    return pages, meta


def check_geometry(project, pages):
    doc = project.document
    require(len(doc.pages) == len(pages) and doc.current_page_index == 0, "加载后页数或当前页改变")
    for n, (page, sheet) in enumerate(zip(doc.pages, pages), 1):
        spec = sheet["page"]
        require((page.page.width, page.page.height, page.page.margin) ==
                (spec["width"], spec["height"], 0)
                and len(page.objects) == len(sheet["objects"])
                and [o.name for o in page.objects] == [o["name"] for o in sheet["objects"]]
                and not page.references,
                f"第 {n} 页加载后尺寸或对象数量改变")
        if "preset_name" in spec:
            require(page.page.preset_name == spec["preset_name"], f"第 {n} 页纸张预设名改变")
        if "guide" in spec:
            require(page.page.guide == spec["guide"], f"第 {n} 页辅助线配置改变")
        strokes = collect_strokes(page.objects)
        expected = [s for o in sheet["objects"] for s in o["strokes"]]
        require(len(strokes) == len(expected) and all(
            not s.closed and s.points == list(map(tuple, raw["pts"]))
            for s, raw in zip(strokes, expected)
        ), f"第 {n} 页加载后笔画或坐标改变")
        if strokes and hasattr(strokes[0], "widths"):
            require(all(
                list(s.widths or ()) == (raw["widths"] if "widths" in raw else [])
                for s, raw in zip(strokes, expected)
            ), f"第 {n} 页加载后笔宽改变")


def roundtrip(path):
    require(path.suffix.lower() == ".wsproj" and path.is_file(), "请指定本地 .wsproj 文件")
    limit = 24 * 1024 * 1024
    with path.open("rb") as handle:
        raw = handle.read(limit + 1)
    require(len(raw) <= limit, "工程超过 24 MiB")
    pages, meta = validate(json.loads(raw.decode("utf-8"), object_pairs_hook=unique))
    # Stage the exact bytes checked above. Never save beside or reopen the original.
    with TemporaryDirectory() as directory:
        source = Path(directory) / "input.wsproj"
        saved = Path(directory) / "saved.wsproj"
        source.write_bytes(raw)
        project = load_project(source)
        check_geometry(project, pages)
        save_project(saved, project)
        restored = load_project(saved)
        check_geometry(restored, pages)
        require(restored.metadata == project.metadata == ({"panache": meta} if meta else {}),
                "保存后导出统计改变")
        return restored.document, meta


def replay(doc, index):
    page = doc.pages[index]
    w, h = page.page.width, page.page.height
    # First isolate page selection and the conversion from bottom-left to top-left.
    exact = GCodeConfig(decimals=4, entry_taper_mm=0, stroke_taper_mm=0)
    raw = generate_from_document(doc, exact, optimize=False, page_index=index)
    back = parse_gcode(raw.lines)
    expected = collect_strokes(page.objects)
    require(back.stroke_count == raw.stroke_count == len(expected) and all(
        len(a.points) == len(b.points)
        and all(math.dist((x, h - y), p) < 0.0001 for (x, y), p in zip(a.points, b.points))
        for a, b in zip(expected, back.strokes)
    ), f"第 {index + 1} 页逐点回放不符")
    del raw, back
    # Then use WriterStudio's defaults, which may join strokes and add taper points.
    job = generate_from_document(doc, page_index=index)
    played = parse_gcode(job.lines)
    require(0 < job.stroke_count == played.stroke_count <= len(expected)
            and math.isclose(job.draw_length, played.draw_length, rel_tol=0.00005, abs_tol=0.05)
            and all(0 <= x <= w + 0.0005 and 0 <= y <= h + 0.0005
                    for s in played.strokes for x, y in s.points), f"第 {index + 1} 页默认回放不符")
    # 若工程含逐点笔宽且 WriterStudio 支持动态笔压，额外验证一次步进 Z 轴笔压回放。
    if any(getattr(s, "widths", None) for s in expected) and "pressure_enabled" in GCodeConfig.__dataclass_fields__:
        p_cfg = GCodeConfig(pressure_enabled=True, pressure_depth_mm=0.6)
        p_job = generate_from_document(doc, p_cfg, page_index=index)
        p_played = parse_gcode(p_job.lines)
        require(0 < p_job.stroke_count == p_played.stroke_count <= len(expected)
                and math.isclose(p_job.draw_length, p_played.draw_length, rel_tol=0.00005, abs_tol=0.05)
                and all(0 <= x <= w + 0.0005 and 0 <= y <= h + 0.0005
                        for s in p_played.strokes for x, y in s.points), f"第 {index + 1} 页笔压回放不符")
    return job


def check(path, selected=None, book_page=None):
    require(book_page is None or selected is not None, "--book-page 需要同时指定 --selected")
    doc, meta = roundtrip(path)
    if selected:
        single, one = roundtrip(selected)
        require(doc.page_count > 1 and single.page_count == 1 and one, "需提供整稿与单独选页")
        # A section-local page number may differ from the absolute book page.
        # Accept a different number only when explicitly supplied by the caller.
        source = one["pages"][0]["page"]
        target = (book_page if book_page is not None else source) - 1
        require(0 <= target < doc.page_count, "单页对应的整稿页码越界")
        expected = {**meta["pages"][target], "page": source}
        require(one == {**meta, "pages": [expected]}, "单页的源页码或导出参数与整稿不符")
    for i, pg in enumerate(doc.pages):
        job = replay(doc, i)
        if selected and i == target:
            require(pg.page == single.page and collect_strokes(pg.objects) == collect_strokes(single.objects)
                    and job.lines == replay(single, 0).lines, "单页笔路或回放与整稿不符")
        n = meta["pages"][i]["page"] if meta else i + 1
        print(f"{path.name} 原稿第 {n} 页  {pg.page.width:g} × {pg.page.height:g} mm  "
              f"工程 {sum(len(o.local_strokes) for o in pg.objects)} 笔  默认回放 {job.stroke_count} 笔  "
              f"落笔 {job.draw_length:.1f} mm  空程 {job.travel_length:.1f} mm")
    if selected:
        print(f"{selected.name} 与整稿第 {target + 1} 页的笔路和回放一致")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("project", type=Path, help="Panache 原始工程")
    parser.add_argument("--selected", type=Path, help="另行导出的单页工程，与整稿对应页比对")
    parser.add_argument("--book-page", type=int, help="跨节时指定单选页位于整稿第几页，从 1 开始")
    args = parser.parse_args()
    try:
        check(args.project, args.selected, args.book_page)
    except (ValueError, OSError, OverflowError, RecursionError) as exc:
        parser.error(str(exc))
