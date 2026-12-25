"""只用上游文档模型、无窗口的方法和内存设置检查 WriterStudio 0.4.5。"""
import json
import math
import os
import sys
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

root = Path(__file__).resolve().parent
os.environ.update(HOME=str(root), XDG_CONFIG_HOME=str(root), XDG_CACHE_HOME=str(root),
                  QT_QPA_PLATFORM="offscreen", WRITERSTUDIO_LANG="zh")
sys.dont_write_bytecode = True


def offline(event, args):
    if event.startswith("socket.") or event in {"subprocess.Popen", "os.system"}:
        raise RuntimeError(event)
    if event == "import" and str(args[0]).split(".")[0] == "serial":
        raise RuntimeError("serial")
    if event == "open" and isinstance(args[0], str):
        if args[0].startswith(("/dev/tty", "/dev/serial/")):
            raise RuntimeError("device")
        if (args[2] & (os.O_CREAT | os.O_APPEND | os.O_TRUNC | os.O_WRONLY | os.O_RDWR)):
            raise RuntimeError("unexpected write")


sys.addaudithook(offline)
from PySide6.QtWidgets import QApplication
from writerstudio import _native, __version__
from writerstudio.ai.tools import AiTools
from writerstudio.core.document import Document, DocumentObject, PageData, PageSpec
from writerstudio.core.strokes import Stroke
from writerstudio.machine.config import GCodeConfig
from writerstudio.machine.gcode_gen import collect_strokes, generate_from_document
from writerstudio.machine.gcode_parser import parse_gcode
from writerstudio.machine.start_point import StartPoint
from writerstudio.project import load_project, project_to_data
from writerstudio.settings import Settings, _MemoryBackend
from writerstudio.ui.main_window import MainWindow

# No Qt or machine objects. Use real MainWindow methods against an isolated
# host with inert panel controls, no serial link and no service.
class Panel:
    def __init__(self, settings):
        self.settings = settings
        self.config = GCodeConfig(draw_feed=1234, invert_x=True)
        self.start_point = StartPoint(mode="registered", point=(7, 8), pen_marker=(1, 2))

    def current_config(self):
        return self.config.clone()

    def current_start_point(self):
        return self.start_point.clone()

    def param_load_mode(self):
        return self.settings.param_load_mode()

    def set_has_file_params(self, value):
        self.has_file_params = value

    def _apply_config_to_ui(self):
        pass

    def panel_state(self):
        return {}

    def baud(self):
        return 115200

    def card_indices(self):
        return (0, 0)


class Host:
    _machine_config = MainWindow._machine_config
    _axis_opts = MainWindow._axis_opts
    _start_anchor = MainWindow._start_anchor
    _check_bounds = MainWindow._check_bounds
    _warn_bounds = MainWindow._warn_bounds
    _warn_stale_marker = MainWindow._warn_stale_marker
    _build_gcode = MainWindow._build_gcode
    _generate_preview = MainWindow._generate_preview
    _machine_to_page = MainWindow._machine_to_page
    _is_active_page_rotated_180 = MainWindow._is_active_page_rotated_180
    _machine_to_canvas_page = MainWindow._machine_to_canvas_page
    _apply_project = MainWindow._apply_project
    _apply_loaded_file_machine_params = MainWindow._apply_loaded_file_machine_params
    _collect_project = MainWindow._collect_project
    _persist_settings = MainWindow._persist_settings

    def __init__(self):
        self.settings = Settings(_MemoryBackend())
        self.machine_panel = Panel(self.settings)
        self.controller = SimpleNamespace(
            set_document=self.set_doc,
            rebuild_history=lambda *a, **kw: None,
            saved_history=lambda: [], saved_history_pool=lambda: [])
        self.font_manager = SimpleNamespace(
            _extra_dirs=["example-font-path"], pinned_names=lambda: [], hidden_names=lambda: [])
        self.canvas = SimpleNamespace(fit_page=lambda: None)
        self._session_only_overrides = {}
        self.global_perturb = SimpleNamespace(flush=lambda: None)

    def _send_raw_gcode(self, *args, **kwargs):
        raise AssertionError("sending is forbidden")

    def _on_machine_config_changed(self):
        pass

    def set_doc(self, doc):
        self.controller.doc = doc

    def statusBar(self):
        return SimpleNamespace(showMessage=lambda *args: None)

    def saveState(self):
        return b""


def settings_test(project):
    defaults = GCodeConfig(), StartPoint()
    assert (project.machine_config, project.start_point) == defaults
    for choice in ("last_used", "from_file", "manual"):
        host = Host()
        st = host.settings
        assert st.param_load_mode() == "last_used"
        panel = host.machine_panel
        original = panel.current_config(), panel.current_start_point()
        st.save_machine(*original)
        if choice == "from_file":
            st.set_param_load_mode(choice)
        assert host._apply_project(project) == 0 and panel.has_file_params
        if choice == "manual":
            host._apply_loaded_file_machine_params()
        after = panel.current_config(), panel.current_start_point()
        assert after == (original if choice == "last_used" else defaults)
        previous = GCodeConfig(), StartPoint()
        st.load_machine_into(*previous)
        assert previous == original
        host._persist_settings()
        persisted = GCodeConfig(), StartPoint()
        st.load_machine_into(*persisted)
        assert persisted == after
        saved = project_to_data(host._collect_project())
        assert saved["metadata"] == {} and saved["fonts"]["search_dirs"] == ["example-font-path"]
        assert saved["machine"]["config"]["invert_x"] == after[0].invert_x
        print(f"{choice:10} panel and memory on close  feed={after[0].draw_feed:g} "
              f"invert_x={after[0].invert_x} marker={after[1].pen_marker} "
              f"metadata={saved['metadata']} hasMachine={'machine' in saved}")


def page(*paths):
    obj = DocumentObject(name="Panache", local_strokes=[Stroke(s) for s in paths])
    return PageData(page=PageSpec(width=148, height=210, margin=0), objects=[obj])


def synth(*paths):
    return Document(pages=[page(*paths)])


def replay(doc, config=None, **options):
    job = generate_from_document(doc, config, **options)
    back = parse_gcode(job.lines)
    return job, back


def coords_test():
    host = Host()
    first = [(10, 190), (20, 160)]
    second = [(10, 190), (20, 110)]
    doc = Document(pages=[page(first), page(second)])
    host.set_doc(doc)
    panel = host.machine_panel
    panel.config = GCodeConfig()
    assert panel.config.header[:2] == ["G21", "G90"]
    for sp in [StartPoint(), StartPoint(mode="canvas", pen_marker=(12, 5)),
               StartPoint(mode="registered", point=(17, 13), pen_marker=(12, 5))]:
        panel.start_point = sp
        for i in (0, 1):
            doc.switch_page(i)
            assert not host._check_bounds() and AiTools(host).call("check_layout", {})["ok"]
            anchor = host._start_anchor(page_index=i)
            start, offset = anchor if anchor is not None else (None, (0, 0))
            job, back = replay(doc, panel.config, page_index=i, start_point=start, start_offset=offset)
            coords = back.strokes[0].points
            assert host._warn_stale_marker()
            seen = []
            def capture_preview(result, paths, *args, **kwargs):
                seen.append((paths[0].points[0], parse_gcode(result.lines).strokes[0].points[0]))
                return SimpleNamespace(exec=lambda: None)
            with patch("writerstudio.ui.main_window.GCodePreviewDialog", capture_preview):
                host._generate_preview()
            assert seen == [((10, 190), coords[0])]
            print(f"page {i+1} marker={sp.pen_marker} {sp.mode:10} anchor={start} "
                  f"offset={offset} preview={seen[0][0]} first={coords[0]} last={coords[-1]}")
            if not sp.pen_marker:
                assert coords[0] == (10, 20) and coords[-1] == (20, 50 + 50*i)
            elif sp.mode == "registered":
                assert coords[0] == (15, 28)
            else:
                assert coords[0] == (12, -25 - i*50)
    for cfg, rotation, expected in [
        (GCodeConfig(swap_xy=True, invert_x=True), False, (-20, 10)),
        (GCodeConfig(), True, (138, 190)),
    ]:
        _, back = replay(doc, cfg, page_index=0, rotate_180=rotation)
        assert back.strokes[0].points[0] == expected
        print(f"swap and invert X={cfg.swap_xy}, rotate={rotation}, first={expected}")
    for x in (0.1, 0, -0.25, -0.5, -0.51):
        host.set_doc(synth([(x, 50), (10, 55)]))
        issues = AiTools(host).call("check_layout", {})["issues"]
        strict = bool(host._check_bounds())
        _, back = replay(host.controller.doc)
        assert strict == (x < 0) and bool(issues) == (x < -0.5)
        assert back.strokes[0].points[0][0] == x
        print(f"x={x:5g} GUI_out={strict}, AI={[v['type'] for v in issues]}, "
              f"ink_edge(0.35mm)={x - 0.175:.3f}, output_x={back.strokes[0].points[0][0]:g}")


def short_test():
    baseline = [(10, 110), (11, 110)]
    dot = [(11.1, 110), (11.15, 110)]
    ring = [(20, 100), (20.05, 100.05), (20.1, 100), (20.05, 99.95), (20, 100)]
    for label, paths, optimize, tol, want in [
        ("singleton", [[(10, 110)]], True, 0, (0, 0)),
        ("ordinary dot", [dot], True, 0, (1, 1)),
        ("ordinary dot + simplify", [dot], True, 0.25, (1, 1)),
        ("dot after pen-up gap", [baseline, dot], False, 0, (2, 2)),
        ("dot after pen-up gap", [baseline, dot], True, 0, (1, 1)),
        ("short touching reversal", [baseline, [(11.05, 110), (11, 110)]], True, 0, (1, 1)),
        ("short same-cell endpoints", [[(11.0001, 110), (11.0004, 110)]], True, 0, (1, 0)),
        ("ring", [ring], True, 0, (1, 1)),
        ("ring + simplify", [ring], True, 0.15, (1, 0)),
    ]:
        job, parsed = replay(synth(*paths), GCodeConfig(simplify_mm=tol), optimize=optimize)
        print(f"{label:26} opt={int(optimize)}, tol={tol:.2f} "
              f"count={len(paths)}->{job.stroke_count}->{parsed.stroke_count} "
              f"length={job.draw_length:.4f}->{parsed.draw_length:.4f}")
        assert (job.stroke_count, parsed.stroke_count) == want
    # Absolute scale floor for Panache's isolated half-pixel stroke. Allow for
    # the 4-decimal project rounding on sheet height and both endpoints.
    minimum = math.sqrt(10 * (10 - .00005) / 20_000_000) / 2 - .0001
    assert minimum > .001
    print(f"minimum half-pixel dot span after 4-decimal formatting > {minimum:.7f} mm")


def sample_test(project):
    for index, pg in enumerate(project.document.pages):
        raw = collect_strokes(pg.objects)
        lengths = [s.length() for s in raw]
        for tol in (0, 0.1, 0.25, 0.5):
            job, back = replay(project.document, GCodeConfig(simplify_mm=tol), page_index=index)
            print(f"sample {index+1}  shortest={min(lengths):.4f} mm  "
                  f"<=0.2mm={sum(x <= .2+1e-12 for x in lengths)} tol={tol:.2f} "
                  f"count={len(raw)}->{job.stroke_count}->{back.stroke_count} "
                  f"draw={job.draw_length:.1f}->{back.draw_length:.1f} mm")
            if not tol:
                assert job.stroke_count == back.stroke_count > 0


if __name__ == "__main__":
    print("WriterStudio", __version__, "native", _native.is_available())
    assert __version__ == "0.4.5"
    assert QApplication.instance() is None
    example = root.parent / "hybrid/both.wsproj"
    sample = json.loads(example.read_bytes())
    assert set(sample) == {"format", "version", "doc", "metadata"}
    assert all(s["objects"][0]["source"] == {"kind": "static", "data": {}}
               and "references" not in s for s in sample["doc"]["pages"])
    proj = load_project(example)
    settings_test(proj)
    coords_test()
    short_test()
    sample_test(proj)
    assert QApplication.instance() is None and "serial" not in sys.modules
    print("No QApplication, no pyserial, no connection, no persistent settings.")
