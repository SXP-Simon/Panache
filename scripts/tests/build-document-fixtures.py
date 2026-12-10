"""Rebuild independent document fixtures (requires python-docx, reportlab and Pillow).

The application and Rust tests do not need Python or Word. The fixture deliberately
mixes native Word structures rather than constructing only the XML the importer expects.
"""
from pathlib import Path

from docx import Document
from docx.enum.section import WD_SECTION_START
from docx.oxml import OxmlElement, parse_xml
from docx.oxml.ns import nsdecls, qn
from docx.shared import Inches, Pt
from PIL import Image, ImageDraw, ImageFont
from reportlab.lib.utils import ImageReader
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.pdfgen.canvas import Canvas


def build_mixed_scanned_pdf(target):
    image = Image.new("RGB", (1000, 400), "white")
    draw = ImageDraw.Draw(image)
    font = ImageFont.load_default(size=38)
    for index, text in enumerate([
        "SCAN PAGE 2 - REQUIRED BODY",
        "Question 2: scanned paragraph must remain.",
        "Answer B: only available in this image.",
    ]):
        draw.text((25, 30 + index * 100), text, font=font, fill="black")
    canvas = Canvas(str(target), pagesize=(595, 842), invariant=1)
    canvas.setTitle("Mixed selectable and scanned PDF import fixture")
    canvas.drawString(40, 780, "TEXT PAGE 1: required first paragraph.")
    canvas.showPage()
    # ReportLab embeds RGB pixels using ASCII85Decode + FlateDecode by default.
    canvas.drawImage(ImageReader(image), 40, 420, width=515, height=206)
    canvas.showPage()
    canvas.drawString(40, 780, "TEXT PAGE 3: required final paragraph.")
    canvas.showPage()
    canvas.save()
    print(target)


def main():
    root = Path(__file__).resolve().parents[2]
    target = root / "crates/handwriting-core/tests/fixtures/documents/complex-word.docx"
    target.parent.mkdir(parents=True, exist_ok=True)
    doc = Document()
    doc.core_properties.author = "Panache test fixture"
    doc.core_properties.title = "Complex Word import fixture"
    normal = doc.styles["Normal"]
    normal.font.name = "Arial"
    normal.font.size = Pt(11)
    doc.add_heading("复杂 Word 导入样本", 0)
    p = doc.add_paragraph("正文开始：中文、English、数字 123 与符号 & < >。")
    p.add_run("加粗内容").bold = True
    p.add_run("斜体内容").italic = True
    p = doc.add_paragraph("制表前")
    p.add_run().add_tab()
    p.add_run("制表后").add_break()
    p.add_run("换行后")
    for item in ["编号甲", "编号乙"]:
        doc.add_paragraph(item, "List Number")
    doc.add_paragraph("项目符号项", "List Bullet")
    doc.add_paragraph("表格之前")
    table = doc.add_table(rows=3, cols=3)
    table.style = "Table Grid"
    table.cell(0, 0).merge(table.cell(0, 1)).text = "合并表头"
    table.cell(0, 2).text = "末列表头"
    table.cell(1, 0).merge(table.cell(2, 0)).text = "纵向合并"
    table.cell(1, 1).text = "单元格第一段"
    table.cell(1, 1).add_paragraph("单元格第二段")
    table.cell(1, 2).text = "外层前"
    nested = table.cell(1, 2).add_table(rows=1, cols=2)
    nested.cell(0, 0).text = "嵌套左"
    nested.cell(0, 1).text = "嵌套右"
    table.cell(1, 2).add_paragraph("外层后")
    table.cell(2, 1).text = "末行中"
    table.cell(2, 2).text = "末行右"
    doc.add_paragraph("表格之后")
    p = doc.add_paragraph("修订：")
    p._p.append(parse_xml(f'<w:del {nsdecls("w")} w:id="1" w:author="fixture"><w:r><w:delText>已删除内容</w:delText></w:r></w:del>'))
    p._p.append(parse_xml(f'<w:ins {nsdecls("w")} w:id="2" w:author="fixture"><w:r><w:t>保留的插入</w:t></w:r></w:ins>'))
    p.add_run("隐藏内容").font.hidden = True
    p.add_run("修订结尾")
    p = doc.add_paragraph("公式：")
    p._p.append(parse_xml(f'''<m:oMath {nsdecls("m")}>
      <m:f><m:num><m:r><m:t>a+b</m:t></m:r></m:num><m:den><m:r><m:t>c</m:t></m:r></m:den></m:f>
      <m:r><m:t> = </m:t></m:r>
      <m:rad><m:radPr><m:degHide m:val="1"/></m:radPr><m:deg/><m:e><m:r><m:t>x</m:t></m:r></m:e></m:rad>
    </m:oMath>'''))
    p = doc.add_paragraph("字段：")
    field = OxmlElement("w:fldSimple")
    field.set(qn("w:instr"), "DATE")
    run = OxmlElement("w:r")
    text = OxmlElement("w:t")
    text.text = "2026-12-10"
    run.append(text)
    field.append(run)
    p._p.append(field)
    p = doc.add_paragraph("链接：")
    link = OxmlElement("w:hyperlink")
    link.set(qn("w:anchor"), "fixture")
    run = OxmlElement("w:r")
    text = OxmlElement("w:t")
    text.text = "链接显示文字"
    run.append(text)
    link.append(run)
    p._p.append(link)
    doc.add_section(WD_SECTION_START.NEW_PAGE)
    doc.sections[-1].header.paragraphs[0].text = "不属于正文的重复页眉"
    doc.sections[-1].footer.paragraphs[0].text = "不属于正文的页脚"
    doc.sections[-1].page_width = Inches(8.5)
    doc.add_paragraph("第二节正文")
    doc.add_table(rows=1, cols=1).cell(0, 0).text = "第二张表格"
    doc.add_paragraph("全文结束")
    doc.save(target)
    print(target)
    pdfmetrics.registerFont(TTFont("FixtureCJK", str(root / "assets/font_assets/霞鹜文楷.ttf")))
    pdf_target = target.with_name("complex-text.pdf")
    canvas = Canvas(str(pdf_target), pagesize=(600, 840), invariant=1)
    canvas.setTitle("Complex PDF text import fixture")
    canvas.setFont("FixtureCJK", 16)
    canvas.drawString(35, 800, "跨栏标题：Complex PDF reading order with Chinese and English")
    canvas.setFont("FixtureCJK", 12)
    for index, label in enumerate(["右栏第一行：保留正确的阅读顺序", "右栏第二行：不要混入左边的段落", "右栏第三行：这是右侧内容的结尾"]):
        canvas.drawString(330, 750 - index * 24, label)
    for index, label in enumerate(["左栏第一行：中文与English混排", "左栏第二行：这段文字应该先读完", "左栏第三行：然后才开始右侧内容"]):
        canvas.drawString(35, 750 - index * 24, label)
    canvas.drawString(35, 50, "页脚：第一页结束")
    canvas.showPage()
    canvas.setFont("FixtureCJK", 12)
    canvas.drawString(35, 800, "第二页正文：科学符号 α β Ω，数字 123。")
    canvas.beginForm("NestedLabel", 0, 0, 300, 30)
    canvas.setFont("FixtureCJK", 12)
    canvas.drawString(0, 10, "嵌套表单中的中文文字")
    canvas.endForm()
    canvas.saveState()
    canvas.translate(35, 740)
    canvas.doForm("NestedLabel")
    canvas.restoreState()
    canvas.saveState()
    canvas.translate(500, 400)
    canvas.rotate(90)
    canvas.setFont("FixtureCJK", 12)
    canvas.drawString(0, 0, "旋转九十度的文字")
    canvas.restoreState()
    canvas.save()
    print(pdf_target)
    build_mixed_scanned_pdf(target.with_name("pdf-mixed-scanned-pages.pdf"))


if __name__ == "__main__":
    main()
