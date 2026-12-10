"""Build independently authored STEM documents (python-docx, reportlab, Pillow).

Run from any directory. Rust tests consume the checked-in documents; Python and
Office are not runtime dependencies. All measurements and tasks are synthetic.
"""
from datetime import datetime
from io import BytesIO
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

from docx import Document
from docx.oxml import parse_xml
from docx.oxml.ns import nsdecls, qn
from docx.shared import Inches, Pt
from PIL import Image, ImageDraw, ImageFont
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.pdfgen.canvas import Canvas
from reportlab.lib.utils import ImageReader

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "crates/handwriting-core/tests/fixtures/documents/stem"
FONT = ROOT / "assets/font_assets/霞鹜文楷.ttf"


def diagram():
    image = Image.new("RGB", (660, 210), "white")
    d = ImageDraw.Draw(image)
    font = ImageFont.truetype(str(FONT), 25)
    d.line((35, 150, 620, 150), fill="black", width=3)
    d.rectangle((180, 70, 310, 148), fill="#e5edf7", outline="black", width=3)
    d.text((218, 89), "m=2 kg", font=font, fill="black")
    d.line((310, 109, 510, 109), fill="#19548a", width=4)
    d.polygon([(510, 109), (491, 100), (491, 118)], fill="#19548a")
    d.text((377, 65), "F=6 N", font=font, fill="black")
    d.text((345, 165), "光滑水平面", font=font, fill="black")
    return image


def r(text):
    return f"<m:r><m:t>{text}</m:t></m:r>"


def eq(doc, xml, prefix=""):
    p = doc.add_paragraph(prefix)
    p._p.append(parse_xml(f'<m:oMath {nsdecls("m")}>{xml}</m:oMath>'))


def stable_docx(doc, path):
    doc.core_properties.created = datetime(2026, 1, 1)
    doc.core_properties.modified = datetime(2026, 1, 1)
    buffer = BytesIO()
    doc.save(buffer)
    with ZipFile(buffer) as source, ZipFile(path, "w", ZIP_DEFLATED) as target:
        for name in sorted(source.namelist()):
            info = ZipInfo(name, (2026, 1, 1, 0, 0, 0))
            info.compress_type = ZIP_DEFLATED
            target.writestr(info, source.read(name))


def homework():
    doc = Document()
    doc.core_properties.author = "Panache synthetic test fixture"
    doc.core_properties.title = "数学与物理作业"
    for name in ["Normal", "Title", "Heading 1", "List Number"]:
        style = doc.styles[name]
        style.font.name = "Times New Roman"
        style.element.get_or_add_rPr().rFonts.set(qn("w:eastAsia"), "LXGW WenKai")
        style.font.size = Pt(12 if name != "Title" else 18)
    section = doc.sections[0]
    section.page_width, section.page_height = Inches(8.5), Inches(11)
    section.top_margin = section.bottom_margin = Inches(0.7)
    section.left_margin = section.right_margin = Inches(0.8)
    doc.add_heading("数学与物理作业", 0)
    doc.add_paragraph("姓名：林同学    班级：理工一班    日期：2026-12-10")
    doc.add_paragraph("分式化简：保留嵌套分式的运算顺序。", "List Number")
    nested = f"<m:f><m:num>{r('a')}</m:num><m:den>{r('b')}</m:den></m:f>"
    eq(doc, f"<m:f><m:num>{nested}</m:num><m:den>{r('c')}</m:den></m:f>{r(' = ')}<m:f><m:num>{r('a')}</m:num><m:den>{r('bc')}</m:den></m:f>")
    doc.add_paragraph("矩阵运算：写出矩阵 A，并计算行列式。", "List Number")
    rows = "".join("<m:mr>" + "".join(f"<m:e>{r(v)}</m:e>" for v in row) + "</m:mr>" for row in [["1", "2"], ["3", "4"]])
    eq(doc, r("A = ") + f'<m:d><m:dPr><m:begChr m:val="["/><m:endChr m:val="]"/></m:dPr><m:e><m:m>{rows}</m:m></m:e></m:d>' + r("，det(A) = -2"))
    doc.add_paragraph("运动学：由题图求加速度，再计算位移。", "List Number")
    data = BytesIO()
    diagram().save(data, "PNG")
    data.seek(0)
    doc.add_picture(data, width=Inches(4.8))
    doc.add_paragraph("图1：质量与水平外力；忽略摩擦。")
    eq(doc, r("a = ") + f"<m:f><m:num>{r('F')}</m:num><m:den>{r('m')}</m:den></m:f>" + r(" = 3 m/s") + f"<m:sSup><m:e/><m:sup>{r('2')}</m:sup></m:sSup>")
    eq(doc, r("t = ") + f'<m:rad><m:radPr><m:degHide m:val="1"/></m:radPr><m:deg/><m:e><m:f><m:num>{r("2s")}</m:num><m:den>{r("a")}</m:den></m:f></m:e></m:rad>')
    doc.add_paragraph("核对记录：各量均采用国际单位。")
    table = doc.add_table(rows=1, cols=3)
    table.style = "Table Grid"
    for cell, value in zip(table.rows[0].cells, ["物理量", "数值", "单位"]):
        cell.text = value
    for row in [["质量 m", "2", "kg"], ["外力 F", "6", "N"]]:
        for cell, value in zip(table.add_row().cells, row):
            cell.text = value
    doc.add_paragraph("作业结束：检查公式结构、编号、题图和表格。")
    stable_docx(doc, OUT / "stem-homework.docx")


def lab_notes():
    pdfmetrics.registerFont(TTFont("FixtureCJK", str(FONT)))
    canvas = Canvas(str(OUT / "stem-lab-notes.pdf"), pagesize=(600, 840), invariant=1)
    canvas.setTitle("弹簧振子实验笔记")
    canvas.setAuthor("Panache synthetic test fixture")
    canvas.setFont("FixtureCJK", 19)
    canvas.drawString(38, 797, "弹簧振子实验笔记")
    canvas.setFont("FixtureCJK", 11)
    canvas.drawString(38, 771, "记录人：林同学    2026-12-10    室温：22 C")
    left = ["一、实验目的", "验证周期随质量增加的变化。", "每组测量十次完整振动，", "再计算单次周期。[1]", "", "二、操作步骤", "固定弹簧并校准零点。", "依次悬挂三组砝码，", "轻拉后释放，记录时间。"]
    right = ["三、测量记录", "质量 / kg     十次时间 / s", "0.10              6.30", "0.20              8.92", "0.30             10.91", "", "四、误差分析", "起停反应时间造成随机误差。", "保持振幅小于 2 cm，", "重复测量并取平均值。"]
    # Paint the right column first: reading order must come from geometry.
    for x, lines in [(325, right), (38, left)]:
        for i, text in enumerate(lines):
            canvas.drawString(x, 726 - i * 24, text)
    chart = Image.new("RGB", (900, 320), "white")
    d = ImageDraw.Draw(chart)
    font = ImageFont.truetype(str(FONT), 24)
    d.line((90, 25, 90, 260, 840, 260), fill="black", width=3)
    d.line([(180, 207), (440, 145), (700, 82)], fill="#b32e38", width=5)
    for x, y in [(180, 207), (440, 145), (700, 82)]:
        d.ellipse((x - 7, y - 7, x + 7, y + 7), fill="#b32e38")
    for x, label in [(180, "0.10"), (440, "0.20"), (700, "0.30")]:
        d.text((x - 25, 276), label, font=font, fill="black")
    d.text((10, 0), "T²/s²", font=font, fill="black")
    d.text((750, 280), "m/kg", font=font, fill="black")
    canvas.drawImage(ImageReader(chart), 52, 264, width=490, height=174)
    canvas.drawString(38, 242, "图1：周期平方随质量近似线性增加。")
    canvas.drawString(38, 202, "结论：测量趋势与弹簧振子模型一致。")
    canvas.drawString(38, 180, "复查：保留原始记录、单位、图像与段落顺序。")
    canvas.line(38, 96, 560, 96)
    canvas.setFont("FixtureCJK", 10)
    canvas.drawString(38, 76, "[1] 使用十周期计时，降低手动计时的相对误差。")
    canvas.drawString(38, 52, "实验笔记结束。")
    canvas.save()


def unsupported_word_image():
    """Minimal malformed-image package shared by HTTP and FFI warning regressions."""
    xml = ('<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" '
           'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
           'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">'
           '<w:body><w:p><w:r><w:t>kept body</w:t>'
           '<w:drawing><a:blip r:embed="missing"/></w:drawing>'
           '<w:drawing><a:blip r:embed="missing"/></w:drawing>'
           '</w:r></w:p></w:body></w:document>')
    with ZipFile(OUT / "unsupported-word-image.docx", "w", ZIP_DEFLATED) as package:
        info = ZipInfo("word/document.xml", (2026, 1, 1, 0, 0, 0))
        info.compress_type = ZIP_DEFLATED
        package.writestr(info, xml)


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    homework()
    lab_notes()
    unsupported_word_image()
    print(OUT)
