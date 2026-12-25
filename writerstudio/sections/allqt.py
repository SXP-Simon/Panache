"""Offline, non-interactive interoperability test with WriterStudio 0.4.5."""
import base64
import json
import os
from pathlib import Path
import shutil
import sys
from tempfile import TemporaryDirectory

os.environ["QT_QPA_PLATFORM"]="offscreen"
os.environ["WRITERSTUDIO_LANG"]="zh"
from PySide6.QtWidgets import QApplication
from writerstudio.settings import Settings, _MemoryBackend
from writerstudio.ui.main_window import MainWindow
from writerstudio.ai.tools import AiTools
from writerstudio.machine.gcode_parser import parse_gcode

def main():
    app=QApplication([])
    settings=Settings(_MemoryBackend())
    settings.set_ai_service_enabled(False)
    win=MainWindow(settings)
    win.confirm_on_close=False
    win.resize(1450,950)
    win.show()
    app.processEvents()
    tools=AiTools(win)
    try:
        with TemporaryDirectory() as folder:
            for name in sys.argv[1:]:
                source=Path(name)
                proj=Path(folder)/source.name
                shutil.copyfile(source,proj)
                info=tools.tool_open_project({"path":str(proj)})
                assert info["ok"] and info["object_count"]>0, info
                model=win.controller.doc
                print(source.name, info["object_count"], "objects",model.page_count,"pages")
                layout=tools.tool_check_layout({})
                print("check_layout", layout["page"],layout["issues"])
                assert layout["ok"]
                preview=tools.tool_render_preview({"width_px":1480})
                source.with_suffix(".qt.png").write_bytes(base64.b64decode(preview["png_base64"]))
                for i in range(model.page_count):
                    assert tools.tool_switch_page({"page_index":i})["ok"]
                    layout=tools.tool_check_layout({})
                    print(source.name, i+1, "layout",layout.get("issues"))
                    assert layout["ok"] and not layout["issues"]
                    preview=tools.tool_render_preview({"width_px":1480,"include_references":False})
                    source.with_suffix(f".page-{i+1}.png").write_bytes(base64.b64decode(preview["png_base64"]))
                    app.processEvents()
                    win.canvas.fit_page()
                    app.processEvents()
                    win.grab().save(str(source.with_suffix(f".window-{i+1}.png")))
                    out=Path(folder)/f"page-{i}.gcode"
                    result=tools.tool_export_gcode({"path":str(out),"page_index":i})
                    back=parse_gcode(out.read_text().splitlines())
                    print("page",i+1,result['strokes'],result['draw_length_mm'],result['travel_length_mm'],min(y for s in back.strokes for x,y in s.points))
                    assert result["ok"] and back.stroke_count==result["strokes"]>0
                app.processEvents()
                win.canvas.fit_page()
                app.processEvents()
                win.grab().save(str(source.with_suffix(".window.png")))
    finally:
        win.close()
        app.processEvents()

if __name__=='__main__':
    main()
