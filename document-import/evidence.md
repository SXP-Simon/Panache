# 理工作业与实验笔记导入证据

本目录保存同一输入在基线 `e8b58234` 与当前引擎提交 `f420844` 上的真实 Panache 导入、提取和渲染结果。所有测量和题目均为合成测试内容，准确版本标签同时记录在各 `manifest.json` 中。

## 图片清单

| 文件 | 内容 |
| --- | --- |
| `homework-comparison.png` | DOCX 的基线/当前真实引擎输出，每侧完整 1 页 |
| `lab-comparison.png` | PDF 文字模式的基线/当前真实引擎输出，每侧完整 2 页 |
| `current/homework/page-1.png` | 当前 DOCX 输出原始 PNG |
| `current/lab/page-1.png` | 当前 PDF 文字模式第 1 页原始 PNG |
| `current/lab/page-2.png` | 当前 PDF 文字模式第 2 页原始 PNG |
| `source/lab-1.png` | 原始 PDF 的 Poppler 全页渲染，含双栏、测量记录、曲线图及脚注 |
| `ui/ui-import.png` | 应用中的 PDF 导入选择界面：提取纯文字、按原页排手写、在原页上填字 |
| `ui/ui-partial-import.png` | 应用对不完整导入结果的提示及继续/取消选择 |

拼图只添加标签、等比例缩小并排列完整页面；不修补、覆盖或美化任何引擎输出内容。原始基线图片位于 `baseline/homework/page-1.png`、`baseline/lab/page-1.png`、`baseline/lab/page-2.png`。

## 提取与参数记录

以下四个文件分别记录输入 SHA-256、提取结果 SHA-256、完整渲染参数、字体、版本标签、输出页及各页 SHA-256；同目录 `extract.txt` 保存真实导入内容。

- `baseline/homework/manifest.json`
- `baseline/lab/manifest.json`
- `current/homework/manifest.json`
- `current/lab/manifest.json`

两侧输入 SHA-256、字体和完整参数对象经过拼图脚本的一致性断言；每份提取文本和每张原始输出图的 SHA-256 均与对应 manifest 一致。统一采用云烟体及自动字体回退、1200×1697、字号 33、行距 58、作业布局、横线纸、seed=20261210，关闭位置、旋转、字距、字号和墨深扰动。四组手写输出均由 `handwriting_core::render` 实际生成并通过 PNG 导出；源 PDF 和 UI 截图的来源分别见图片清单。

## 已核对的结果

- DOCX 基线中嵌套分式退化为 `abc = abc`，矩阵退化为 `1234`，原生编号和题图丢失，表格内容被挪到结束语之后。当前输出恢复嵌套分式、矩阵、根式、编号和题图，表格内容恢复到结束语之前。题图按产品行为转成手绘墨迹，未声称保留源图颜色。表格内容保留不等于复刻 Word 的表格边框和单元格版式。
- PDF 基线先读右栏的“三、测量记录”，再回到左栏“一、实验目的”。当前按一、二、三、四读取，单位、数据和脚注仍在。当前仍是 2 页，第二页保留结论、复查、脚注和结束语；本证据不声称减少了页数。
- 当前各页的题图、正文和公式均未溢出页面边缘。横线纸会穿过图像和公式的部分区域，图片上下留白较多，这是实际引擎输出，未做裁剪或修图。
- 加速度单位已核验为 `m/(s²)`，平方位于分母内部。真实 DOCX 回归明确检查分母的脚标结构；最终图为修复后的重渲染，未沿用此前指数错误作用于整个分式的旧图。

## 验证边界

- PDF 本组只验证“提取纯文字”。曲线图片不进入该模式，测量表不复刻原版式；需要图形和原页保真时使用应用提供的原页模式。本目录的 `source/lab-1.png` 是独立源文件对照，不是 Panache 文字模式的输出。
- 当前运行时未提供 bundled LibreOffice，因此原始 Word 文件没有完成 Word/LibreOffice 全页版式渲染检查；已经检查 ZIP/OOXML 结构，并执行真实 Panache 导入与渲染，不能由此推断 Word 自身显示版式。
- 两张 UI 截图仅证明对应选项、提示与按钮在界面中可见，不单独证明任一种模式完成了端到端导入。

## 复现入口

原始输入位于 `crates/handwriting-core/tests/fixtures/documents/stem/stem-homework.docx` 和 `stem-lab-notes.pdf`。生成器 `scripts/tests/build-stem-import-fixtures.py` 使用 python-docx、ReportLab 和 Pillow，固定 DOCX ZIP 时间戳/核心日期及 PDF invariant 参数；重跑两个输入的 SHA-256 一致。

```text
python scripts/tests/build-stem-import-fixtures.py
cargo test --locked -p handwriting-core --test document_stem_scenarios --test pdf_document_import
cargo run --locked -p handwriting-core --example stem_import_evidence -- INPUT OUTPUT_DIR FONT_DIR VERSION_LABEL
python scripts/tests/compose-stem-import-evidence.py preview_outputs/stem-import
```

其中 INPUT 分别选择上述两个文件，OUTPUT_DIR 分别使用 `{baseline,current}/{homework,lab}`，FONT_DIR 指向 `assets/font_assets`。基线在 detached `e8b58234` checkout 使用同一示例入口编译，仅复制验证示例，不改基线生产代码。
