#!/usr/bin/env python3
"""Open the three A5 fixtures in WriterStudio 0.4.5 using the Qt File menu.

Linux only. The Qt process refuses networking and serial devices before loading
WriterStudio. All dialog selections and lock files live in a temporary home.
"""
from __future__ import annotations

import argparse
from contextlib import chdir
import ctypes as C
import errno
from hashlib import sha256
import json
import math
import os
from pathlib import Path
import sys
import tempfile

SAMPLES = {
    "off": ("179a5020d670f14a39c3c69c830a28c850b2ecc1d2a0812568c781066dd1df75", 317, 216),
    "light": ("4357cd2f4fa315b3281e63a8a150c301aacf53a4768e9c8149f4248545d0e02a", 532, 310),
    "full": ("dab48e1b2ebe816b71a6efe1c5af356141eb75925ce8dafd98328493bdd8d83a", 597, 411),
}


def need(test, message):
    if not test:
        raise RuntimeError(message)


def offline():
    need(sys.platform == "linux", "Run this isolated check on Linux with libseccomp.")
    need(not any(k in sys.modules for k in ("serial", "writerstudio", "PySide6")),
         "Start in a fresh Python interpreter.")
    lib = C.CDLL("libseccomp.so.2")
    lib.seccomp_init.argtypes, lib.seccomp_init.restype = [C.c_uint32], C.c_void_p
    lib.seccomp_rule_add.argtypes = [C.c_void_p, C.c_uint32, C.c_int, C.c_uint]
    lib.seccomp_syscall_resolve_name.argtypes = [C.c_char_p]
    lib.seccomp_load.argtypes = [C.c_void_p]
    lib.seccomp_release.argtypes = [C.c_void_p]
    policy = lib.seccomp_init(0x7FFF0000)  # SCMP_ACT_ALLOW
    need(policy, "Cannot allocate an offline network policy.")
    try:
        for name in (b"socket", b"bind", b"listen", b"connect", b"accept", b"accept4"):
            number = lib.seccomp_syscall_resolve_name(name)
            need(number >= 0 and lib.seccomp_rule_add(policy, 0x50000 | errno.EPERM, number, 0) == 0,
                 "Cannot lock down network sockets.")
        need(lib.seccomp_load(policy) == 0, "Cannot install the offline network policy.")
    finally:
        lib.seccomp_release(policy)

    def deny_devices(event, args):
        if event == "import" and str(args[0]).split(".")[0] == "serial":
            raise ImportError("No serial package in this check.")
        if event == "open" and str(args[0]).startswith(("/dev/tty", "/dev/serial", "/dev/cu.")):
            raise PermissionError("No serial devices.")
        if event in ("socket.connect", "socket.bind", "socket.getaddrinfo", "subprocess.Popen", "os.system"):
            raise PermissionError("No network access or extra processes.")

    sys.addaudithook(deny_devices)


def private_home(root):
    root.chmod(0o700)
    os.environ.clear()
    os.environ.update(PATH=os.defpath, LANG="C.UTF-8", PYTHONNOUSERSITE="1",
                      PYTHONDONTWRITEBYTECODE="1", WRITERSTUDIO_LANG="zh",
                      WRITERSTUDIO_HOME=str(root / "writerstudio"),
                      QT_QPA_PLATFORM="offscreen", QT_QPA_OFFSCREEN_NO_GLX="1",
                      QT_API="pyside6", QT_SCALE_FACTOR="1", NO_AT_BRIDGE="1",
                      **dict.fromkeys(("HOME", "USERPROFILE", "TMPDIR", "APPDATA",
                          "LOCALAPPDATA", "XDG_CONFIG_HOME", "XDG_CACHE_HOME",
                          "XDG_DATA_HOME", "XDG_STATE_HOME", "XDG_RUNTIME_DIR"), str(root)))
    tempfile.tempdir = str(root)


def check(root, source, out, gallery):
    import PySide6
    from PySide6.QtCore import Qt, QTimer, QPointF
    from PySide6.QtGui import QFont, QImage
    from PySide6.QtWidgets import QApplication, QFileDialog, QLineEdit
    from PySide6.QtTest import QTest

    import writerstudio
    from writerstudio import _native
    from writerstudio.i18n import update
    from writerstudio.machine import serial_link
    from writerstudio.machine.gcode_parser import parse_gcode
    from writerstudio.settings import Settings, _MemoryBackend, PARAM_MODE_LAST
    need(writerstudio.__version__ == "0.4.5" and
         Path(writerstudio.__file__).resolve().is_relative_to(source),
         "Select an unmodified WriterStudio 0.4.5 checkout.")

    def blocked(*args, **kwargs):
        raise AssertionError("No devices or local servers.")

    serial_link.list_ports = lambda: []
    serial_link.GrblLink.connect = blocked
    serial_link.GrblLink.connect_backend = blocked
    serial_link.GrblLink._write_raw = blocked
    QApplication.setAttribute(Qt.AA_DontUseNativeDialogs)
    app = QApplication([])
    app.setApplicationName("WriterStudio")
    app.setFont(QFont("Noto Sans CJK SC", 10))
    update("zh")
    from writerstudio.ui import machine_panel
    from writerstudio.ui.gcode_preview import GCodePreviewDialog
    from writerstudio.ui.main_window import MainWindow
    from writerstudio.ui.theme import apply_theme
    machine_panel.list_ports = lambda: []
    MainWindow.start_ai_server = blocked
    MainWindow._send_raw_gcode = blocked
    settings = Settings(_MemoryBackend())
    settings.set_ai_service_enabled(False)
    settings.set_last_dir(str(root))
    settings.set_ui_theme("light")
    need(settings.param_load_mode() == PARAM_MODE_LAST, "Expected last used parameters.")
    need(apply_theme(app, settings.ui_theme()), "Install the upstream Qt theme.")
    win = MainWindow(settings)
    win.confirm_on_close = False

    def drain(ms=60):
        app.processEvents()
        QTest.qWait(ms)
        app.processEvents()

    def capture(widget):
        result = widget.grab().toImage().convertToFormat(QImage.Format_RGBA8888)
        need(not result.isNull() and not result.textKeys(), "Unexpected image metadata.")
        return result

    def png(image, name):
        need(image.save(str(out / name), "PNG"), "Cannot save screenshot.")

    def modal(action, expected, inspect):
        # Enter the upstream QAction, then drive the unmodified modal dialog's
        # nested Qt event loop. No QFileDialog return value is mocked.
        replies = []
        errors = []
        timer = QTimer(win)

        def visit():
            dialog = app.activeModalWidget()
            if dialog is None:
                return
            timer.stop()
            try:
                need(isinstance(dialog, expected), f"Unexpected modal: {type(dialog).__name__}")
                replies.append(inspect(dialog))
            except BaseException as error:
                errors.append(error)
            finally:
                if dialog.isVisible():
                    dialog.reject()

        timer.timeout.connect(visit)
        timer.start(50)
        try:
            need(action.isEnabled(), "The requested Qt menu item is disabled.")
            action.trigger()
        finally:
            timer.stop()
            timer.deleteLater()
        if errors:
            raise errors[0]
        need(len(replies) == 1, "The menu item did not open the expected dialog.")
        return replies[0]

    def open_sample(path, raw):
        def choose(box):
            box.setSupportedSchemes(["file"])
            box.setDirectory(str(root))
            box.selectFile(str(path))
            field = box.findChild(QLineEdit, "fileNameEdit")
            if field is not None:
                field.setText(path.name)
            expected = [str(path)]
            need(box.selectedFiles() == expected, "Incorrect file selection.")
            box.accept()
        modal(win.act_open, QFileDialog, choose)
        drain(200)
        need(win.ai_server is None and not win.machine_panel.link.connected, "Not offline.")
        need(win.project_path == str(path), "The expected project was not opened.")
        need(path.read_bytes() == raw and not win._dirty, "Opening modified the project.")
        doc = win.controller.doc
        expected = json.loads(raw)["doc"]["objects"][0]["strokes"]
        need(doc.page_count == 1 and (doc.page.width, doc.page.height, doc.page.margin) == (148, 210, 0),
             "Unexpected page dimensions.")
        need(len(doc.objects) == 1 and not doc.references, "Unexpected page contents.")
        actual = doc.objects[0].world_strokes()
        need(len(actual) == len(expected) and all(s.closed == line["closed"] and
             s.points == list(map(tuple, line["pts"])) for s, line in zip(actual, expected)),
             "Imported world coordinates do not match.")
        need(not win._check_bounds(), "A visible object crosses the page boundary.")
        need("148×210" in win._status_page.text() and path.name in win.statusBar().currentMessage()
             and "保留上次参数" in win.statusBar().currentMessage(), "Unexpected status bar.")
        need(win.machine_panel.start_point.pen_marker is None, "Unexpected stored pen marker.")
        # Give all captures the same zoom history. WriterStudio reuses its
        # display cache for scale changes within 2%, even across scrollbar
        # transitions. First reset to 100%, then fit the page and wait.
        win.act_zoom_100.trigger()
        drain(350)
        win.act_fit.trigger()
        drain(350)
        print("已打开", path.name, len(actual), win._status_page.text(), flush=True)
        return actual

    def detail():
        # Match the companion Flutter gallery's paper scale and inspect the
        # same decimal cell. Flutter measures y from the top of the sheet.
        wanted = (533 - 24) / 210 * 1.6**5 * 1.25
        view = win.canvas
        view._zoom_at(view.viewport().rect().center(), wanted / view.current_zoom())
        view.centerOn(99.5, 210 - 86.25)
        drain(500)
        need(math.isclose(view.current_zoom(), wanted), "Unexpected zoom factor.")
        p = win.canvas.mapFromScene(QPointF(99.5, 210 - 86.25))
        viewport = win.canvas.viewport()
        need((viewport.rect().center() - p).manhattanLength() < 4, "Cannot center the decimal cell.")
        return capture(viewport), (p.x(), p.y())

    def preview(dialog):
        dialog.resize(1180, 764)
        drain(100)
        editor = dialog.text
        # Ask the editor to reflow the line-number gutter after the initial
        # signal-blocked load. Return to the top without changing any text.
        editor.setFocus()
        QTest.keyClick(editor, Qt.Key_End, Qt.ControlModifier)
        drain(60)
        QTest.keyClick(editor, Qt.Key_Home, Qt.ControlModifier)
        editor.horizontalScrollBar().setValue(0)
        editor.verticalScrollBar().setValue(0)
        drain(70)
        need(editor.viewportMargins().left() >= editor._line_area.width(),
             "The line-number gutter obscures the G-code.")
        result = dialog._result
        need(editor.toPlainText() == result.text(), "G-code editor and generated text differ.")
        parsed = parse_gcode(editor.toPlainText())
        need(len(parsed.strokes) == len(dialog.preview.strokes) == result.stroke_count,
             "The preview and G-code strokes disagree.")
        need(math.isclose(result.draw_length, parsed.draw_length, rel_tol=.00005, abs_tol=.05),
             "The plotted length does not agree with the G-code.")
        return result, parsed, capture(dialog), capture(dialog.preview)

    def digest_image(image):
        return sha256(image.constBits()).hexdigest()

    try:
        win.resize(1480, 960)
        win.show()
        drain(240)
        report = {"writerstudio": writerstudio.__version__, "pyside": PySide6.__version__,
                  "native": _native.is_available(), "platform": app.platformName(),
                  "entry": "act_open -> QFileDialog -> act_gen_gcode -> GCodePreviewDialog",
                  "profile": settings.param_load_mode(), "marker": None,
                  "serial_enabled": False, "socket_access": False, "sent": False,
                  "samples": {}}
        for name, (digest, n, replay) in SAMPLES.items():
            path = root / f"{name}.wsproj"
            raw = path.read_bytes()
            actual = open_sample(path, raw)
            need(len(actual) == n, "Unexpected path count.")
            meta = json.loads(raw)["metadata"]["panache"]
            stat = meta["pages"][0]
            need(meta["compensation"] == name and meta["pen_mm"] == .35 and meta["mode"] == "hybrid"
                 and stat["strokes"] == len(actual), "Sample settings differ.")
            png(capture(win), f"{name}-window.png")
            page = capture(win.canvas.viewport())
            zoom, origin = detail()
            png(zoom, f"{name}-detail.png")
            result, parsed, dialog, ink = modal(win.act_gen_gcode, GCodePreviewDialog, preview)
            need(len(parsed.strokes) == result.stroke_count == replay, "Unexpected pen-down count.")
            png(dialog, f"{name}-gcode.png")
            if name == "off":
                reference = (zoom, ink, result.lines, page)
                png(page, "off-page.png")
                png(ink, "off-motion.png")
            # Default G-code maps y to a top-origin machine axis. Evaluate
            # clearance conservatively with the requested round pen radius.
            xs, ys = zip(*(pt for stroke in parsed.strokes for pt in stroke.points))
            margins = [round(v - .175, 4) for v in (min(xs), min(ys), 148-max(xs), 210-max(ys))]
            need(min(margins) > 32, "The pen would cross the sample's safety margin.")
            need(path.read_bytes() == raw, "A fixture was changed.")
            report["samples"][name] = {
                "sha256": digest, "paper_mm": [148, 210], "pen_mm": .35,
                "objects": 1, "references": 0, "page_bounds_ok": True,
                "loaded_strokes": len(actual), "points": sum(len(st.points) for st in actual),
                "native_strokes": stat["native_strokes"], "extra_strokes": stat["extra_strokes"],
                "coordinates_match": True, "file_unchanged": True,
                "gcode_lines": len(result.lines), "preview_strokes": result.stroke_count,
                "parsed_strokes": len(parsed.strokes), "draw_mm": round(result.draw_length, 3),
                "travel_mm": round(result.travel_length, 3), "margins_ltrb_mm": margins,
                "detail_center_px": list(origin), "px_per_mm": round(win.canvas.current_zoom(), 5),
                "gcode_sha256": sha256(result.text().encode()).hexdigest(),
            }
            print(f"    预览及指令回读 {len(parsed.strokes)} 笔，落笔 {result.draw_length:.1f} mm",flush=True)
        trial = json.loads((root / "off.wsproj").read_bytes())
        trial["metadata"]["panache"]["pen_mm"] = 1.20
        raw = json.dumps(trial).encode()
        path = root / "only-metadata.wsproj"
        path.write_bytes(raw)
        open_sample(path, raw)
        whole = capture(win.canvas.viewport())
        altered, _ = detail()
        result, _, _, ink = modal(win.act_gen_gcode, GCodePreviewDialog, preview)
        need(whole == reference[3] and reference[0] == altered and reference[1] == ink
             and result.lines == reference[2],
             "This build responds differently to the pen annotation. Investigate before publishing.")
        need(win.ai_server is None and not win.machine_panel.link.connected, "Not offline.")
        report["metadata_only_test"] = {
            "sample": "off", "changed": "metadata.panache.pen_mm", "values": [.35, 1.20],
            "full_page_pixels_equal": True,
            "full_page_rgba_sha256": [digest_image(reference[3]), digest_image(whole)],
            "editor_pixels_equal": True, "gcode_preview_pixels_equal": True, "gcode_lines_equal": True,
            "detail_rgba_sha256": [digest_image(reference[0]), digest_image(altered)],
            "preview_rgba_sha256": [digest_image(reference[1]), digest_image(ink)],
            "gcode_sha256": sha256(result.text().encode()).hexdigest(),
        }
        print("只改笔宽标注 0.35 → 1.20 mm，整页、局部和指令预览逐像素相同，指令内容一致。", flush=True)
        from boards import FLUTTER, build
        report["flutter_screenshot_sha256"] = FLUTTER
        build(out, gallery, report)
        return report
    finally:
        win.close()
        app.processEvents()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("writerstudio", "samples", "output"):
        parser.add_argument(key, type=lambda p: Path(p).resolve())
    args = parser.parse_args()
    offline()
    sys.path.insert(0, str(args.writerstudio))
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    need(not args.output.exists() and args.output.parent.is_dir(), "Choose a new output directory.")
    args.output.mkdir()
    with tempfile.TemporaryDirectory(prefix="qt-check-", dir=args.output.parent) as private, chdir(private):
        root = Path(private)
        private_home(root)
        for name, (digest, _, _) in SAMPLES.items():
            data = (args.samples / f"{name}.wsproj").read_bytes()
            need(sha256(data).hexdigest() == digest, f"Wrong sample: {name}")
            (root / f"{name}.wsproj").write_bytes(data)
        report = check(root, args.writerstudio, args.output, args.samples.parent / "inspect" / "after")
    (args.output / "result.json").write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
