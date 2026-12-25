"""Compose two annotated figures from the captured Qt and Flutter widgets."""
from __future__ import annotations

from hashlib import sha256
from pathlib import Path

from PySide6.QtCore import QPointF, QRectF
from PySide6.QtGui import QColor, QFont, QFontMetricsF, QImage, QPainter, QPen


PAPER = "#f2f5f4"
TITLE = "#183539"
INK = "#334e50"
MUTE = "#456162"
TEAL = "#096b5f"
LINE = "#bacdc9"
HEADS = ["关闭补偿", "轻补", "充分"]
FLUTTER = {
    "off": "c667f93da3153060d2f542f811f1c7983c8e8fe9d7dda4cd376b1d89f8d0d8ae",
    "light": "979bcce0872efd66b5940d364ec4380920e587c5a8c2b41cf029d932fd652403",
    "full": "4ff16658a4de4882c99e4cc7aac550b086116706bd017e24592aacee0b2dec54",
}


def load(path):
    src = QImage(str(path))
    if src.isNull():
        raise ValueError(f"Cannot read {path.name}")
    return src


class Board:
    def __init__(self, width, height):
        self.image = QImage(width, height, QImage.Format_RGB32)
        self.image.fill(QColor(PAPER))
        self.p = QPainter(self.image)
        self.p.setRenderHint(QPainter.Antialiasing)
        self.p.setRenderHint(QPainter.TextAntialiasing)
        self.p.setRenderHint(QPainter.SmoothPixmapTransform)

    def text(self, x, y, string, px=28, color=MUTE, bold=False, align="left", limit=None):
        font = QFont("Noto Sans CJK SC")
        font.setPixelSize(px)
        font.setBold(bold)
        fm = QFontMetricsF(font)
        width = fm.horizontalAdvance(string)
        if limit is not None and width > limit:
            raise ValueError(f"Label overflow by {width-limit:.1f} px: {string}")
        self.p.setFont(font)
        self.p.setPen(QColor(color))
        anchor = {"left": 0, "right": 1, "center": .5}[align]
        self.p.drawText(QPointF(x - width*anchor, y + (fm.ascent()-fm.descent())/2), string)

    def image_box(self, source, x, y, w, h, crop=None, color="#ffffff"):
        self.p.fillRect(QRectF(x, y, w, h), QColor(color))
        src = QRectF(*crop) if crop else QRectF(source.rect())
        if not QRectF(source.rect()).contains(src):
            raise ValueError("Crop extends past the screenshot")
        ratio = min(w/src.width(), h/src.height())
        tw = src.width()*ratio
        th = src.height()*ratio
        self.p.drawImage(QRectF(x+(w-tw)/2, y+(h-th)/2, tw, th), source, src)

    def line(self, y):
        self.p.setPen(QPen(QColor(LINE), 2))
        self.p.drawLine(50, y, self.image.width()-50, y)

    def save(self, path):
        self.p.end()
        if not self.image.save(str(path), "PNG"):
            raise ValueError(f"Cannot write {path.name}")


def handoff(out, flutter, sample):
    b = Board(1960, 1160)
    b.text(50, 63, "把 A5 试笔页交给 WriterStudio", 50, TITLE, True)
    b.text(1910, 66, "混合笔路    /    0.35 mm    /    关闭补偿", 30, MUTE, align="right")
    b.line(123)
    steps = [
        ("在 Panache 保存", "确认 6.09 的小数点与数字分开"),
        ("在 WriterStudio 打开", "选择「文件 → 打开」，载入 off.wsproj"),
        ("按 Ctrl+G 预览", "蓝线表示落笔，红虚线表示抬笔移动"),
    ]
    for i, (heading, sub) in enumerate(steps):
        x = 50+630*i
        b.text(x, 183, f"0{i+1}", 36, TEAL, True)
        b.text(x+68, 183, heading, 35, TITLE, True, limit=528)
        b.text(x, 235, sub, 26, MUTE, limit=600)
    b.image_box(flutter, 50, 280, 600, 600, (648, 156, 880, 851), "#f9f9fc")
    page = load(out/"off-page.png")
    b.image_box(page, 680, 280, 600, 600, ((page.width()-678)//2, (page.height()-678)//2, 678, 678))
    b.image_box(load(out/"off-motion.png"), 1310, 280, 600, 600)
    b.text(50, 927, "保存为 off.wsproj", 28, INK, True, limit=370)
    b.image_box(flutter, 459, 898, 191, 58, (1338, 1039, 191, 58))
    b.text(680, 927, "核对 A5 竖向  ·  148 × 210 mm", 28, INK, True, limit=600)
    b.text(1310, 927, "检查起点、方向和空程", 28, INK, True, limit=600)
    b.line(981)
    n, m = sample["loaded_strokes"], sample["parsed_strokes"]
    b.text(50, 1043, f"{n} 条工程笔路    →    离线预览 {m} 次落笔", 37, TEAL, True)
    b.text(1910, 1043, "默认优化会合并相邻笔路。灰色网格仅供对齐。", 28, INK, align="right")
    b.text(50, 1110, "本次全程离线。试写前核对纸张、轴向、行程和旧起点标记，先用废纸试一小段。", 27)
    b.text(1910, 1110, "WriterStudio 0.4.5", 25, MUTE, align="right")
    b.save(out/"handoff.png")


def width_board(out, screens, report):
    b = Board(1980, 1070)
    b.text(50, 66, "同一个 6.09，为什么看起来更细？", 50, TITLE, True)
    b.text(1930, 69, "同一纸面位置    /    每毫米约 31.77 像素", 29, MUTE, align="right")
    b.line(124)
    b.text(50, 184, "粗细补偿", 32, TITLE, True)
    b.text(50, 230, "A5   ·   混合笔路", 25)
    b.text(50, 332, "Panache", 39, TEAL, True)
    b.text(50, 394, "按 0.35 mm 笔宽", 28, INK)
    b.text(50, 439, "模拟纸上的墨迹", 28, INK)
    b.text(50, 599, "WriterStudio", 38, TEAL, True)
    b.text(50, 661, "细线显示笔尖的路径", 28, INK)
    b.text(50, 706, "灰线是对齐网格", 28, INK)
    b.text(50, 856, "离线回放", 30, TITLE, True)
    for i, (mode, flutter) in enumerate(screens.items()):
        x = 386+i*522
        stats = report["samples"][mode]
        b.text(x+250, 181, HEADS[i], 34, TEAL, True, "center")
        label = f"{stats['loaded_strokes']} 条笔路，含 {stats['extra_strokes']} 条补线"
        if not stats["extra_strokes"]:
            label = f"{stats['loaded_strokes']} 条笔路，无补线"
        b.text(x+250, 231, label, 26, MUTE, align="center")
        # 1:1 crops, not redrawn strokes. Flutter's physical viewport centre is
        # (1088,543) in the published 1725x1175 gallery at 1.25 capture density.
        b.image_box(flutter, x, 272, 500, 244, (1088-23-250, 543+8-122, 500, 244))
        cx, cy = stats["detail_center_px"]
        b.image_box(load(out/f"{mode}-detail.png"), x, 539, 500, 244,
                    (cx-23-250, cy+8-122, 500, 244))
        b.text(x+250, 856, f"{stats['parsed_strokes']} 次落笔", 32, TITLE, True, "center")
    b.line(917)
    b.text(50, 973, "补偿会添加笔路。只把工程里的笔宽标注从 0.35 改为 1.20 mm，WriterStudio 的画布、预览和指令都保持不变。", 29, INK, True)
    b.text(50, 1028, "在 Panache 按手里的笔宽重新生成工程。最终粗细还取决于笔尖、纸张和洇墨。", 27)
    b.text(1930, 1028, "WriterStudio 0.4.5", 25, MUTE, align="right")
    b.save(out/"width.png")


def build(out: Path, gallery: Path, report):
    screens = {}
    for mode, digest in FLUTTER.items():
        path = gallery / f"desktop-sample-{mode}.png"
        if sha256(path.read_bytes()).hexdigest() != digest:
            raise ValueError(f"The crop assumes the original Flutter screenshot: {path.name}")
        screens[mode] = load(path)
    handoff(out, screens["off"], report["samples"]["off"])
    width_board(out, screens, report)
