"""只读取本目录里六个 WriterStudio 工程。使用 Python 3 标准库，无网络或设备访问。"""

from hashlib import sha256
from json import loads
from math import isfinite
from pathlib import Path


ROOT = Path(__file__).parent


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def pair(name, expected_pages):
    first = (ROOT / name).read_bytes()
    second = (ROOT / "ffi" / name).read_bytes()
    require(first == second, f"{name} 的 HTTP 和 FFI 文件不同")
    obj = loads(first)
    require(obj["format"] == "writerstudio-project" and obj["version"] == 1, name)
    meta = obj["metadata"]["panache"]
    require(meta["mode"] == "hybrid" and meta["compensation"] == "light", name)
    require(meta["pen_mm"] == 0.35, name)
    require([s["page"] for s in meta["pages"]] == expected_pages, name)
    doc = obj["doc"]
    pages = doc.get("pages", [doc])
    require(len(pages) == len(expected_pages), name)
    for stats, sheet in zip(meta["pages"], pages):
        require(sheet["page"]["width"] == 148 and sheet["page"]["height"] == 210, name)
        require(len(sheet["objects"]) == 1, name)
        geometry = sheet["objects"][0]
        require(geometry["source"]["kind"] == "static", name)
        strokes = geometry["strokes"]
        require(len(strokes) == stats["strokes"] > 0, name)
        require(len({tuple(map(tuple, s["pts"])) for s in strokes}) == len(strokes), name)
        for x, y in points(sheet):
            require(isfinite(x) and 0 <= x <= 148 and isfinite(y) and 0 <= y <= 210, name)
    print(f"{name:16} {len(first):6} B  SHA-256 {sha256(first).hexdigest()}")
    return pages


def points(sheet):
    return [p for line in sheet["objects"][0]["strokes"] for p in line["pts"]]


def verify():
    first, second = pair("whole.wsproj", [1, 2])
    single, = pair("page-2.wsproj", [2])
    moved, = pair("moved.wsproj", [1])
    require(second["objects"] == single["objects"], "整稿与单页的笔路不同")
    print(f"第 2 页 {len(points(single))} 个坐标逐点一致")
    before, after = points(first), points(moved)
    require(len(before) == len(after) > 0, "精调后点数有变化")
    for (x, y), (u, v) in zip(before, after):
        require(abs(u - x - 10) < 0.001 and abs(v - y + 4) < 0.001, "精调位移异常")
    print(f"第 1 页 {len(before)} 个坐标均向右移 10 mm、向下移 4 mm，误差小于 0.001 mm")


if __name__ == "__main__":
    verify()
