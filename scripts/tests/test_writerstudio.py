"""Small synthetic projects exercise the offline checker without network, UI or a device."""
import importlib.util
import io
import json
import unittest
from contextlib import ExitStack, redirect_stdout
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

# The checker is optional. Ordinary Panache builds need no WriterStudio install.
installed = all(importlib.util.find_spec(name) for name in ("writerstudio", "fontTools"))
if installed:
    spec = importlib.util.spec_from_file_location("checker", Path(__file__).parents[1] / "check-writerstudio.py")
    checker = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(checker)


def sample(selected=False):
    def sheet(n):
        return {
            "page": {"width": 148, "height": 190 + n * 10, "margin": 0},
            "objects": [{
                "name": "Panache", "source": {"kind": "static", "data": {}},
                "transform": [1, 0, 0, 1, 0, 0], "visible": True, "locked": False,
                "strokes": [{"pts": [[1, n], [4, n + 4]], "closed": False}],
            }],
        }
    doc = sheet(2) if selected else {
        "pages": [dict(sheet(n), id=f"panache-{n}", name=f"Panache {n}") for n in (1, 2)],
        "current_page_index": 0,
    }
    rows = [dict(page=n, strokes=1, native_strokes=0, extra_strokes=0, pen_down_mm=5)
            for n in ([2] if selected else [1, 2])]
    return {
        "format": "writerstudio-project", "version": 1, "doc": doc,
        "metadata": {"panache": dict(mode="hybrid", pen_mm=0.35, compensation="off", pages=rows)},
    }


@unittest.skipUnless(installed, "requires WriterStudio and fontTools")
class OfflineTests(unittest.TestCase):
    def setUp(self):
        stack = ExitStack()
        self.addCleanup(stack.close)
        self.root = Path(stack.enter_context(TemporaryDirectory()))
        self.book = self.root / "整稿.wsproj"
        self.single = self.root / "选页.wsproj"
        self.book.write_text(json.dumps(sample()), encoding="utf-8")
        self.single.write_text(json.dumps(sample(True)), encoding="utf-8")
        self.output = stack.enter_context(redirect_stdout(io.StringIO()))

    def test_real_save_reload_and_selection_leave_sources_untouched(self):
        def snapshot():
            return {p.name: (p.stat().st_mtime_ns, p.read_bytes()) for p in self.root.iterdir()}

        before = snapshot()
        with patch.object(checker, "load_project", wraps=checker.load_project) as load, \
                patch.object(checker, "save_project", wraps=checker.save_project) as save:
            checker.check(self.book, self.single)
        self.assertEqual(snapshot(), before)
        self.assertEqual((load.call_count, save.call_count), (4, 2))
        for call in load.call_args_list + save.call_args_list:
            path = call.args[0]
            self.assertNotEqual(path.parent, self.root)
            self.assertFalse(path.exists())
        for text in ("148 × 200", "148 × 210", "与整稿第 2 页", "落笔 5.0 mm"):
            self.assertIn(text, self.output.getvalue())

    def test_legacy_png_export_without_metadata(self):
        data = sample(True)
        del data["metadata"]
        self.single.write_text(json.dumps(data), encoding="utf-8")
        checker.check(self.single)

    def test_rejects_unsafe_and_invalid_data_before_upstream(self):
        cases = [
            ("machine", {}), ("fonts", {"search_dirs": ["/other"]}), ("history_pool", []),
            ("version", True), ("doc.references", [{"path": "/other"}]),
            ("doc.objects.0.source", {"kind": "svg", "data": {"path": "/other"}}),
            ("doc.objects.0.source.data", {"path": "/other"}), ("doc.objects.0.visible", False),
            ("doc.objects.0.transform", [1, 0, 0, 1, 2, 0]), ("doc.page.height", 1001),
            ("doc.objects.0.strokes.0.pts.0", [0, -1]),
            ("doc.objects.0.strokes.0.pts.0", [True, 2]),
            ("doc.objects.0.strokes.0.pts.0", [float("nan"), 2]),
            ("doc.objects.0.strokes.0.pts", [[1, 1], [1, 1]]),
            ("metadata.panache.pages.0.pen_down_mm", 1), ("metadata.panache.path", "/other"),
        ]
        with patch.object(checker, "load_project") as load:
            for key, replacement in cases:
                with self.subTest(key=key):
                    data = sample(True)
                    parts = [int(x) if x.isdigit() else x for x in key.split(".")]
                    target = data
                    for part in parts[:-1]:
                        target = target[part]
                    target[parts[-1]] = replacement
                    self.single.write_text(json.dumps(data), encoding="utf-8")
                    with self.assertRaises(ValueError):
                        checker.check(self.single)
            self.single.write_text('{"version": 1, "version": 1}', encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "重复"):
                checker.check(self.single)
            load.assert_not_called()

    def test_only_explicit_book_page_can_override_the_section_local_number(self):
        data = sample(True)
        data["metadata"]["panache"]["pages"][0]["page"] = 1
        self.single.write_text(json.dumps(data), encoding="utf-8")
        with self.assertRaises(ValueError):
            checker.check(self.book, self.single)
        checker.check(self.book, self.single, 2)
        for invalid in (0, -1, 3):
            with self.assertRaises(ValueError):
                checker.check(self.book, self.single, invalid)
        with self.assertRaises(ValueError):
            checker.check(self.book, book_page=2)

    def test_optional_sources_must_match_existing_geometry(self):
        data = sample(True)
        meta = data["metadata"]["panache"]["pages"][0]
        meta["stroke_kinds"] = "C"
        self.single.write_text(json.dumps(data), encoding="utf-8")
        checker.check(self.single)
        for invalid in ("N", "E", "CC", "?", None):
            meta["stroke_kinds"] = invalid
            self.single.write_text(json.dumps(data), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "来源标记"):
                checker.check(self.single)

    def test_preset_and_guide_roundtrip_and_reject_invalid(self):
        guide = dict(
            style="lines", grid_x=10.0, grid_y=10.0, line_spacing=8.5, double_gap=2.0,
            top_margin=20.0, bottom_margin=15.0, left_margin=10.0, right_margin=10.0,
            baseline_offset=0.0, line_width=1.2, color="", rotation=0,
        )
        data = sample(True)
        data["doc"]["page"]["preset_name"] = "A5"
        data["doc"]["page"]["guide"] = guide
        self.single.write_text(json.dumps(data), encoding="utf-8")
        checker.check(self.single)
        for bad_guide in (
            {**guide, "style": "dots"},
            {**guide, "line_spacing": 1.0},
            {**guide, "rotation": 45},
            {**guide, "color": "blue"},
            {**guide, "extra": 1},
        ):
            bad = sample(True)
            bad["doc"]["page"]["guide"] = bad_guide
            self.single.write_text(json.dumps(bad), encoding="utf-8")
            with self.assertRaises(ValueError):
                checker.check(self.single)

    def test_multi_object_layout_bands_roundtrip_and_reject_overlap(self):
        def multi_obj(top_y, bottom_y, names=("Panache 1", "Panache 2")):
            data = sample(True)
            data["doc"]["objects"] = [
                {
                    "name": names[0], "source": {"kind": "static", "data": {}},
                    "transform": [1, 0, 0, 1, 0, 0], "visible": True, "locked": False,
                    "strokes": [{"pts": [[10, top_y], [14, top_y]], "closed": False}],
                },
                {
                    "name": names[1], "source": {"kind": "static", "data": {}},
                    "transform": [1, 0, 0, 1, 0, 0], "visible": True, "locked": False,
                    "strokes": [{"pts": [[10, bottom_y], [14, bottom_y]], "closed": False}],
                },
            ]
            data["metadata"]["panache"]["pages"][0].update(strokes=2, pen_down_mm=8)
            return data

        self.single.write_text(json.dumps(multi_obj(120, 100)), encoding="utf-8")
        checker.check(self.single)
        self.assertIn("工程 2 笔", self.output.getvalue())
        for bad in (
            multi_obj(120, 118.5),
            multi_obj(120, 100, names=("Panache", "Panache 2")),
            multi_obj(120, 100, names=("Panache 2", "Panache 1")),
        ):
            self.single.write_text(json.dumps(bad), encoding="utf-8")
            with self.assertRaises(ValueError):
                checker.check(self.single)

    def test_moved_same_length_single_page_fails(self):
        data = sample(True)
        data["doc"]["objects"][0]["strokes"][0]["pts"] = [[2, 2], [5, 6]]
        self.single.write_text(json.dumps(data), encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "单页笔路"):
            checker.check(self.book, self.single)

    def test_wrong_coordinate_origin_fails_even_with_identical_lengths(self):
        def flip_y(lines):
            parsed = original(lines)
            for stroke in parsed.strokes:
                stroke.points = [(x, 210 - y) for x, y in stroke.points]
            return parsed

        original = checker.parse_gcode
        with patch.object(checker, "parse_gcode", flip_y), self.assertRaisesRegex(ValueError, "逐点回放"):
            checker.check(self.single)

    def test_upstream_precision_loss_is_detected(self):
        data = sample(True)
        data["doc"]["objects"][0]["strokes"][0]["pts"] = [[2.00001, 2], [5.00001, 6]]
        self.single.write_text(json.dumps(data), encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "坐标改变"):
            checker.check(self.single)

    def test_pressure_mode_widths_roundtrip_and_reject_invalid(self):
        data = sample(True)
        data["metadata"]["panache"]["compensation"] = "pressure"
        data["doc"]["objects"][0]["strokes"][0]["widths"] = [0.25, 0.72]
        self.single.write_text(json.dumps(data), encoding="utf-8")
        checker.check(self.single)

        # 非 pressure 模式不得携带 widths，pressure 模式不得包含 extra_strokes。
        bad_mode = sample(True)
        bad_mode["doc"]["objects"][0]["strokes"][0]["widths"] = [0.25, 0.72]
        self.single.write_text(json.dumps(bad_mode), encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "widths"):
            checker.check(self.single)

        bad_extra = sample(True)
        bad_extra["metadata"]["panache"]["compensation"] = "pressure"
        bad_extra["metadata"]["panache"]["pages"][0]["extra_strokes"] = 1
        self.single.write_text(json.dumps(bad_extra), encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "统计"):
            checker.check(self.single)

        # 非中心线笔画（'N'）不得携带 widths。
        bad_native = sample(True)
        bad_native["metadata"]["panache"]["compensation"] = "pressure"
        bad_native["metadata"]["panache"]["pages"][0]["native_strokes"] = 1
        bad_native["metadata"]["panache"]["pages"][0]["stroke_kinds"] = "N"
        bad_native["doc"]["objects"][0]["strokes"][0]["widths"] = [0.25, 0.72]
        self.single.write_text(json.dumps(bad_native), encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "非中心线"):
            checker.check(self.single)

        for bad_w in ([0.3], [0.3, 0.0], [0.3, -0.2], [0.3, 21.0], [0.3, True], "0.3"):
            bad = sample(True)
            bad["metadata"]["panache"]["compensation"] = "pressure"
            bad["doc"]["objects"][0]["strokes"][0]["widths"] = bad_w
            self.single.write_text(json.dumps(bad), encoding="utf-8")
            with self.assertRaises(ValueError):
                checker.check(self.single)


if __name__ == "__main__":
    unittest.main()
