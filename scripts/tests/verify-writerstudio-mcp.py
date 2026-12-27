"""在隔离临时目录内，从 Panache stdio MCP 交接到 WriterStudio stdio MCP。"""
import argparse
import asyncio
import base64
from contextlib import asynccontextmanager, chdir
import json
import os
from pathlib import Path
import runpy
import shutil
import sys
import tempfile

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client


FIRST = """01　伏安法测电阻
保持电阻的温度不变。
调节电压，依次记录电流。


| 电压 U (V) | 电流 I (A) |
| --- | --- |
| 1.0 | 0.10 |
| 1.5 | 0.15 |
| 2.0 | 0.20 |
| 2.5 | 0.25 |
| 3.0 | 0.30 |


读数完成后断开电路。
比较每组数据的比值。"""

SECOND = r"""02　电压与电流
横轴为电压，纵轴为电流。

\begin{circuitikz}
\draw[->] (-0.7,0) -- (7,0) node[right]{U (V)};
\draw[->] (0,-0.7) -- (0,4) node[above]{I (A)};
\draw[dashed] (0,2) -- (4,2) -- (4,0);
\node[left] at (0,2) {0.2};
\node[below] at (4,0) {2};
\node[below left] at (0,0) {0};
\draw plot coordinates {(0,0) (2,1) (4,2) (6,3)};
\end{circuitikz}

电压加倍，电流也加倍。
取第三组数据计算电阻。
$R=\frac{2.0\,V}{0.20\,A}=10\,\Omega$"""

PREVIEW = {"width_px": 1110, "include_references": False}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def private_env(home):
    home.mkdir(mode=0o700)
    return {
        "PATH": os.defpath, "LANG": "C.UTF-8", "PYTHONNOUSERSITE": "1",
        "PYTHONDONTWRITEBYTECODE": "1", "PYTHONUTF8": "1", "WRITERSTUDIO_LANG": "zh",
        "QT_QPA_PLATFORM": "offscreen", "WRITERSTUDIO_HOME": str(home / "writerstudio"),
        **dict.fromkeys(("HOME", "TMPDIR", "XDG_CONFIG_HOME", "XDG_CACHE_HOME",
                         "XDG_DATA_HOME", "XDG_RUNTIME_DIR", "USERPROFILE", "APPDATA",
                         "LOCALAPPDATA"), str(home)),
    }


@asynccontextmanager
async def session(command, args, env):
    params = StdioServerParameters(command=str(command), args=args, env=env, cwd=env["HOME"])
    async with stdio_client(params) as streams, ClientSession(*streams) as client:
        await client.initialize()
        yield client


async def call(client, name, **args):
    result = await client.call_tool(name, args)
    require(not result.isError, f"{name} 调用失败")
    return result


def attachment(result, home, suffix, mime):
    path = Path(result.structuredContent["path"]).resolve(strict=True)
    require(path.is_relative_to(home) and path.suffix == suffix and path.stat().st_size <= 524288,
            "只可读取当前临时目录内的样稿")
    raw = path.read_bytes()
    resources = [item.resource for item in result.content if item.type == "resource"]
    require(len(resources) == 1 and resources[0].mimeType == mime
            and base64.b64decode(resources[0].blob, validate=True) == raw,
            f"内嵌附件与本地 {suffix} 不一致")
    return path, raw


def check_svg(path, sheet):
    from writerstudio.content.svg_import import import_svg

    # WriterStudio moves the lower-left ink bound to (0, 0) on insertion.
    # Permit that translation only, using the file's own physical dimensions.
    expected = [s["pts"] for obj in sheet["objects"] for s in obj["strokes"]]
    left = min(x for pts in expected for x, _ in pts)
    bottom = min(y for pts in expected for _, y in pts)
    imported = import_svg(path)
    require(not imported.warnings and len(imported.strokes) == len(expected), "SVG 导入丢失笔路")
    for i, (stroke, pts) in enumerate(zip(imported.strokes, expected), 1):
        require(not stroke.closed and len(stroke.points) == len(pts) and all(
            abs(x + left - u) < 0.001 and abs(y + bottom - v) < 0.001
            for (x, y), (u, v) in zip(stroke.points, pts)
        ), f"SVG 第 {i} 条笔路导入后的坐标与工程不符")


def check_project(raw):
    # Validate with the same static-file contract as the offline replay test.
    checker = runpy.run_path(str(Path(__file__).resolve().parents[1] / "check-writerstudio.py"))
    pages, meta = checker["validate"](json.loads(raw, object_pairs_hook=checker["unique"]))
    require(len(pages) == 2 and meta
            and (meta["mode"], meta["compensation"], meta["pen_mm"]) == ("hybrid", "light", 0.35),
            "需要两页混合轻补稿件")
    for pg, row in zip(pages, meta["pages"]):
        require(pg["page"]["width"] == 148 and pg["page"]["height"] == 210
                and pg["page"]["margin"] == 0
                and pg["page"].get("preset_name") == "A5"
                and pg["page"].get("guide", {}).get("style") == "none"
                and set(row.get("stroke_kinds", "")) == {"N", "C", "E"},
                "每页均应为 A5 空白辅助线且包含原生笔路、中心线与补线")
    return pages, meta["pages"]


async def panache(args, work):
    home = work / "panache"
    env = private_env(home)
    env.update(PANACHE_MCP_HOME=str(home), PANACHE_USER_FONT_DIR=str(home / "fonts"),
               PANACHE_FONT_DIR=str(args.panache / "assets/font_assets"),
               PANACHE_MARKDOWN_WORKER=str(args.panache / "app/web/prepare-text-worker.js"))
    binary = shutil.copy2(args.binary, work / "panache-mcp")
    async with session(binary, [], env) as client:
        tools = {t.name: t for t in (await client.list_tools()).tools}
        require("all_pages" in tools["export_writerstudio"].inputSchema["properties"],
                "此版本的 Panache MCP 尚不支持整稿导出")
        first = (await call(client, "save_section", markdown=FIRST,
                            style={"font": "李国夫手写体.ttf", "font_size": 60, "seed": 23,
                                   "latin_font": "kalam", "latin_digits": True,
                                   "hand_drawn_tables": True})).structuredContent
        key = {"draft_id": first["draft_id"]}
        await call(client, "tune_handwriting", **key, expected_revision=1,
                   changes={"width": 1110, "height": 1575, "top_margin": 111, "bottom_margin": 90,
                            "left_margin": 135, "right_margin": 100, "line_spacing": 136,
                            "perturb_theta_sigma": 0.005, "line_spacing_sigma": 0,
                            "strikethrough_probability": 0})
        await call(client, "save_section", **key, expected_revision=2, markdown=SECOND)
        # Find the one large table or graph in the fixture by its rendered
        # bounds. Re-query after each revision so IDs never cross snapshots.
        revision = 3
        for section, scale in ((1, 90), (2, 94)):
            blocks = []
            offset = 0
            while offset is not None:
                page = (await call(client, "preview_handwriting", **key, section=section,
                                   page=1, revision=revision, view="layout",
                                   offset=offset, limit=32)).structuredContent
                blocks.extend(g["id"] for g in page["glyphs"]
                              if min(g["bounds"][2:]) > 250)
                offset = page.get("next_offset")
            require(len(blocks) == 1, "未能定位唯一的表格或图形")
            adjusted = (await call(client, "adjust_glyphs", **key, expected_revision=revision,
                                   section=section, page=1, ids=blocks, scale=scale)).structuredContent
            revision += 1
            require(adjusted["revision"] == revision, "微调版本不符")
        options = dict(**key, revision=revision, width_mm=148, include_file=True,
                       mode="hybrid", pen_mm=0.35, compensation="light")
        result = await call(client, "export_writerstudio", **options, all_pages=True)
        single = await call(client, "export_writerstudio", **options, section=2, page=1, format="svg")
    info = result.structuredContent
    require(info["draft_id"] == first["draft_id"] and info["revision"] == 5
            and info["format"] == "wsproj" and info["pages"] == 2
            and info["file_transfer"]["status"] == "included"
            and info["source_pages"] == [{"section": 1, "page": 1}, {"section": 2, "page": 1}],
            "稿件版本、分页或附件状态不符")
    path, raw = attachment(result, home, ".wsproj", "application/json")
    svg_path, svg = attachment(single, home, ".svg", "image/svg+xml")
    sheets, rows = check_project(raw)
    require(single.structuredContent["source_pages"] == info["source_pages"][1:], "SVG 选页有误")
    check_svg(svg_path, sheets[1])
    require(info["mode"] == "hybrid"
            and all(sum(r[k] for r in rows) == info[k]
                    for k in ("strokes", "native_strokes", "extra_strokes")), "混合笔路统计不符")
    return path, raw, svg, sheets, rows


def no_devices(event, args):
    # 上游会在缺少 pyserial 时跳过串口枚举。
    if event == "import" and str(args[0]).split(".")[0] == "serial":
        raise ImportError("本实验禁止串口访问")
    if event == "open" and str(args[0]).startswith(("/dev/tty", "/dev/serial/")):
        raise PermissionError("本实验禁止串口访问")


async def pump(app):
    while True:
        app.processEvents()
        await asyncio.sleep(.005)


async def writerstudio(args, work, path, sheets, rows):
    from PySide6.QtGui import QImage
    from PySide6.QtWidgets import QApplication
    import writerstudio
    from writerstudio.ai.server import AiTcpServer
    from writerstudio.ai.tools import AiTools, ToolError
    from writerstudio.settings import Settings, _MemoryBackend
    from writerstudio.ui.main_window import MainWindow

    require(writerstudio.__version__ == "0.4.5" and Path(writerstudio.__file__).resolve().is_relative_to(
        args.writerstudio), "请指定 WriterStudio 0.4.5 源码根目录")
    plan = [("open_project", {"path": str(path)}), ("list_pages", {})]
    for i in range(2):
        plan.extend([("switch_page", {"page_index": i}), ("check_layout", {}),
                     ("render_preview", PREVIEW)])

    class LimitedTools(AiTools):
        # 只接受这份临时工程，并限定后续请求的名称、参数与次序。
        count = 0

        def names(self):
            return sorted({name for name, _ in plan})

        def call(self, name, arguments):
            if self.count >= len(plan) or (name, arguments) != plan[self.count]:
                raise ToolError("此临时实例只接受指定样稿的验证请求")
            self.count += 1
            return super().call(name, arguments)

    app = QApplication([])
    settings = Settings(_MemoryBackend())
    settings.set_ai_service_enabled(False)
    win = MainWindow(settings)
    win.confirm_on_close = False
    tools = LimitedTools(win)
    server = AiTcpServer(tools, port=0, parent=win)
    task = asyncio.create_task(pump(app))
    previews, report = [], []
    try:
        require(win.ai_server is None and not win.machine_panel.link.connected,
                "测试窗口应禁用自动服务并断开设备")
        require(server.start() and server._server.serverAddress().toString() == "127.0.0.1"
                and server.port not in (None, 0, 8765), "需要独立的临时回环端口")
        # bridge 会在连接失败时尝试用户配置的端口，给它新的空配置目录。
        env = private_env(work / "bridge")
        env["PYTHONPATH"] = str(args.writerstudio)
        command = ["-B", "-s", "-m", "writerstudio.ai.bridge", "--port", str(server.port)]
        async with session(sys.executable, command, env) as client:
            available = {t.name for t in (await client.list_tools()).tools}
            require(available.issuperset(tools.names()), "WriterStudio MCP 缺少必要工具")

            async def request(index):
                name, params = plan[index]
                answer = await call(client, name, **params)
                require(tools.count == index + 1, "临时实例未收到预期请求")
                return json.loads(answer.content[0].text), answer.content[1:]

            opened, _ = await request(0)
            require(opened["ok"] and opened["object_count"] == len(sheets[0]["objects"]) >= 2
                    and Path(win.project_path) == path, "工程打开失败")
            book, _ = await request(1)
            require(book["page_count"] == len(book["pages"]) == 2, "页数不符")
            for i, page in enumerate(book["pages"]):
                obj_count = len(sheets[i]["objects"])
                require(page["index"] == i and page["object_count"] == obj_count >= 2
                        and not page["reference_count"]
                        and (page["width_mm"], page["height_mm"]) == (148, 210), "版面信息错误")
                current, _ = await request(2 + i * 3)
                require(current["ok"] and current["current_page_index"] == i, "切页失败")
                doc = win.controller.doc
                actual = [s for o in doc.objects for s in o.world_strokes()]
                expected = [s for o in sheets[i]["objects"] for s in o["strokes"]]
                require(doc.current_page_index == i and len(actual) == len(expected)
                        and all(a.closed == b["closed"] and a.points == list(map(tuple, b["pts"]))
                                for a, b in zip(actual, expected)),
                        "WriterStudio 加载后笔路发生变化")
                layout, _ = await request(3 + i * 3)
                require(layout["ok"] and not layout["issues"] and len(layout["objects"]) == obj_count,
                        "版面核对失败")
                meta, images = await request(4 + i * 3)
                require(meta["ok"] and meta["references_drawn"] == 0 and len(images) == 1
                        and images[0].type == "image" and images[0].mimeType == "image/png",
                        "预览必须是 PNG 附件")
                png = base64.b64decode(images[0].data, validate=True)
                image = QImage.fromData(png)
                require((image.width(), image.height()) == (1110, 1575) and not image.textKeys(),
                        "预览宽高或元数据不符")
                # 工程从左下角量毫米，PNG 从左上角量像素。
                x, y = actual[0].points[0]
                require(image.pixelColor(int(x * 7.5), int((210 - y) * 7.5)).value() < 128,
                        "首笔落点不符")
                previews.append(png)
                report.append({"page": i + 1, "source_section": i + 1, "source_page": 1,
                               "width_mm": 148, "height_mm": 210, "objects": obj_count, "references": 0,
                               "strokes": len(actual), "points": sum(len(s.points) for s in actual),
                               "native_strokes": rows[i]["native_strokes"],
                               "extra_strokes": rows[i]["extra_strokes"],
                               "pen_down_mm": round(rows[i]["pen_down_mm"], 2),
                               "layout_issues": [], "preview_px": [image.width(), image.height()]})
        require(previews[0] != previews[1] and not win.machine_panel.link.connected
                and "serial" not in sys.modules, "两页预览或串口隔离检查失败")
    finally:
        task.cancel()
        await asyncio.gather(task, return_exceptions=True)
        server.stop()
        require(not server._server.isListening(), "临时服务没有关闭")
        win.close()
        app.processEvents()
    return previews, report


async def run(args, work):
    path, raw, svg, sheets, rows = await panache(args, work)
    previews, pages = await writerstudio(args, work, path, sheets, rows)
    require(path.read_bytes() == raw, "原始工程发生变更")
    report = {"writerstudio": "0.4.5", "panache_transport": "stdio",
              "writerstudio_transport": "stdio + loopback", "attachment_matches_file": True,
              "static_points_match": True, "project_unchanged": True, "listener_closed": True,
              "svg_points_match": True, "device_connected": False, "pages": pages}
    args.out.mkdir()
    (args.out / "sample.wsproj").write_bytes(raw)
    (args.out / "page-2.svg").write_bytes(svg)
    for i, image in enumerate(previews, 1):
        (args.out / f"page-{i}.png").write_bytes(image)
    (args.out / "result.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print("两端 MCP 交接通过，工程与 SVG 已逐点核对，版面检查和两张预览均完成，临时监听已关闭。")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("panache", "writerstudio", "binary", "out"):
        parser.add_argument(name, type=lambda p: Path(p).resolve())
    args = parser.parse_args()
    require(sys.platform.startswith("linux"), "本脚本仅在 Linux 的隔离配置下运行")
    require(not args.out.exists() and args.out.parent.is_dir(), "请提供尚未使用的输出目录")
    require((args.panache / "app/web/prepare-text-worker.js").is_file()
            and (args.panache / "assets/font_assets/李国夫手写体.ttf").is_file(),
            "请先准备 Panache 的 Markdown 转换器与示例字体")
    require("serial" not in sys.modules, "必须从新的 Python 进程运行")
    require((args.writerstudio / "writerstudio/__init__.py").is_file(),
            "请指定 WriterStudio 0.4.5 源码根目录")
    sys.path.insert(0, str(args.writerstudio))
    sys.addaudithook(no_devices)
    with tempfile.TemporaryDirectory(prefix="panache-handoff-") as private, chdir(private):
        work = Path(private).resolve()
        os.environ.clear()
        os.environ.update(private_env(work / "gui"))
        tempfile.tempdir = os.environ["TMPDIR"]
        asyncio.run(asyncio.wait_for(run(args, work), timeout=120))
