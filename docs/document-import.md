# 文档导入

工作台的「导入文档」读取正文，使用当前纸张、字体和排版设置生成手写稿。桌面 HTTP 引擎与移动端 FFI 使用同一套 Rust 文档提取逻辑。

Android 选档后若应用无法读取该文件，可选择「从系统文件中重选」。重选会通过系统文件提供者读取文档，取消或读取失败不会替换当前草稿。

移动端内置引擎的文档导入上限为 16 MiB、20 页 PDF 和 20,000 个提取字符。长文档可分段导入，或使用桌面版。

## Word

支持 `.docx`，旧版二进制 `.doc` 请先在 Word、WPS 或 LibreOffice 中另存为 `.docx`。

| 内容 | 导入行为 |
| --- | --- |
| 正文、标题、超链接、内容控件 | 按文档顺序读取可见文字；保留制表和显式换行 |
| 表格 | 保留与前后段落的顺序；行以换行、列以制表符分隔；保留单元格内多段文字及嵌套表格 |
| 合并单元格 | 向所占网格展开文字；纵向续接沿用上方对应单元格 |
| 列表 | 读取编号定义和段落样式，保留常见数字、字母、罗马数字、多级编号及项目符号 |
| 修订、字段、隐藏文字 | 读取插入/移入内容与字段显示结果，略过删除/移出内容、字段指令及显式隐藏的文字 |
| 文本框 | 在文档锚点附近读取文字；兼容内容的现代与回退分支只读取一份 |
| 脚注、尾注 | 在正文保留引用标记，将引用内容依次追加到正文末尾 |
| Office 数学公式（OMML） | 将分式、根式、上下标、求和积分上下限、矩阵等转换为引擎可编辑的公式语法 |
| 理工科公式 | 保留组合数的无分数线上下结构、分段函数与多行推导、矩阵空单元格、函数参数范围、向量重音及整段表达式的上下标注；隐藏占位不变成可见数字 |
| 内嵌题图 | 在正文锚点处保留 PNG、JPEG、GIF、WebP、BMP、TIFF 等受支持位图；正文、脚注和尾注按各自关系读取图片 |

正文提取不保留原 Word 的分页、分栏位置、字体样式、页眉页脚、浮动对象坐标或图片裁剪；题图使用当前纸张重新排版。图片沿用渲染器的静态帧，不转换成可编辑文字。部分括号或上下分组符号采用现有手写节点近似，不复刻 Office 字形拉伸。

主标题和各级标题保留可见文字、顺序及支持的自动编号。通过段落样式关联多级列表的标题会采用对应级别。导入采用工作台的字号与段落布局，标题的字号、粗体、对齐和大纲级别不随正文导入。

转换后的公式沿用 Panache 的数学符号笔形设置。矩阵括号、行列式竖线和分段函数大括号使用所选字体采样的笔宽及现有数学笔路；「工整」根号和长分数线使用克制的连续笔势，短线保持平稳。嵌套根式按实际墨迹避让，带有效精调记录的旧稿保留保存时的笔迹和位置。

外链图片、矢量图、SmartArt 以及没有位图预览的 OLE/MathType 对象不能自动转换。遇到无法保留的插图，导入前提供「取消」和「导入可用内容」；取消保留原草稿，警告不会插入正文。需要原貌时，可先导出 PDF，使用原页模式。服务端和移动端返回相同的 `warnings` 数组，`unsupported_word_image` 表示存在未导入的插图。

由 `altChunk` 链接的附加正文和无法可靠映射的专用字体符号会触发 `unsupported_word_content`，也需要确认后才导入可用内容。

## PDF

「提取纯文字」读取可解码的文字层，按页面、行和明显分栏整理阅读顺序。支持嵌入字体的中文文字、旋转文字、嵌套 Form 内容，以及扫描稿已有的隐藏 OCR 文字层。相同位置的重复文字只保留一份。相邻基数旁的小字号上标和下标按位置转换为可编辑脚标，适用于常见指数、单位和化学式；PDF 本身没有统一公式语义，不会把任意复杂二维公式自动还原为 Word 原生公式。

PDF 的文字绘制顺序不一定等于阅读顺序。复杂杂志排版、任意浮动文本、竖排、双向文字和跨栏长表格仍需检查导入结果。绘制在文字上方的遮挡物不等于删除底层文字，不应把纯文字提取用于验证 PDF 脱敏效果。

纯扫描 PDF 没有文字层时返回 `no_document_text`，界面提供「在原页上填字」入口；取消或切换原页工作台都不替换当前草稿。应用不执行 OCR，需要可编辑文字时请先使用 OCR 工具识别。需要保留原页分栏、表格线和图片时，使用「按原页排手写」或「在原页上填字」。密码保护的 PDF 应先导出可访问的未加密副本。

PDF 同时包含可提取文字和可能未覆盖的扫描区域时，文字模式可返回 `pdf_partial_text`。可改用「在原页上填字」、确认只导入可用内容，或取消。此提示根据页面内容判断，不能用来确认 OCR 是否完整。

## 桌面 MCP

`import_document` 接受本机 PDF 或 `.docx` 的绝对路径，复用上面的正文提取规则。建稿后可用 `read_section`、`preview_handwriting` 和 `export_handwriting` 检查和交付。遇到部分导入警告时，工具返回 `confirmation_required` 并保留现有稿件，用户同意后再传 `allow_partial: true`。请求样例见 [MCP 使用指南](../crates/panache-mcp/README.md#直接导入-pdf-或-word)。

## 开发验证入口

```bash
cargo test --locked -p handwriting-core --test document_import --test pdf_document_import --test document_real_files
cargo test --locked -p handwriting-core --test document_math_semantics --test word_media_import --test document_stem_scenarios
cargo test --locked -p handwriting-core --test slash_fraction_scripts
cargo test --locked -p handwriting-core --test formula_handwriting_regression --test formula_draft_replay
```

`tests/document_import.rs` 和 `tests/pdf_document_import.rs` 构造具有明确语义期望的格式样本。`tests/fixtures/documents/` 包含通过独立文档库生成的 DOCX/PDF；安装 `python-docx` 与 `reportlab` 后，可用 `python scripts/tests/build-document-fixtures.py` 重建。运行应用或 Rust 测试不需要这些 Python 依赖。

`python scripts/tests/build-stem-import-fixtures.py` 重建理工科作业与实验笔记输入。`stem_import_evidence` 示例接收输入文件、输出目录、字体目录和版本标记，使用固定参数生成真实引擎 PNG、提取正文与输入散列清单；`scripts/tests/compose-stem-import-evidence.py` 在输入及参数相同的前提下拼接版本对照。

`formula_handwriting_evidence` 示例覆盖根式、分式、矩阵及混合推导，按字体、笔形和字号生成整页输出，并记录源码、参数、公式节点计数和图像散列。运行方式为 `cargo run --locked -p handwriting-core --example formula_handwriting_evidence -- assets/font_assets <输出目录> <版本标记>`；可追加配置名称和场景名称以限定输出。将两版输出分别放入同一目录下的 `baseline/` 和 `current/` 后，运行 `python scripts/tests/compose-formula-handwriting-evidence.py <目录>` 生成全页缩略图和近景对照，脚本要求两版输入和配置一致。图像整理需要 Pillow，不改变引擎笔画。

工作台的部分导入与重选流程由 `app/test/pdf_workbench_test.dart` 验证。Android 文件流大小边界可在 `app/android/` 用 `./gradlew :app:testDebugUnitTest --tests '*DocumentBytesTest'` 验证。系统选档还应在 Android 上用本地文件和第三方文件提供者检查。
