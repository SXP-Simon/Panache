# 文档部分导入和标题顺序复验

同一组专门构造的输入，比较 `ca1b39ff` 与 `7e7543e5dff9d83f965c8220988dc64dbae90a6b`。PDF 响应来自真实 HTTP 导入，Word 响应来自 Windows 主机上的真实 FFI。样本不包含用户文档。

| 样本 | 修复前 | 修复后 |
| --- | --- | --- |
| [文字与扫描混合页](pdf/mixed-pages.pdf) | 无警告地跳过扫描页 | 可提取文字相同，报告 `pdf_partial_text` |
| [可选标题与扫描正文](pdf/scan-with-selectable-title.pdf) | 只得到标题、页码，无警告 | 返回相同文字并提示可能有遗漏 |
| [页中跨栏节标题](pdf/wide-columns-midheading-source.png) | 每节左右逐行交错 | 各节按左栏、右栏顺序读取 |
| [Word 标题绑定](word/linked-heading-levels.docx) | 1、2、3 | 1、1.1、1.1.1 |
| [Word 附加正文](word/altchunk-body.docx) | 无警告地跳过 | 报告 `unsupported_word_content` |

`pdf/` 和 `word/` 保留实际响应。显著图像判断用于提示可能漏读，应用不执行 OCR；原页填写可继续查看扫描内容。标题字号、对齐和其他 Word 原版式仍由源文件保留。

`sha256.json` 记录此目录除清单自身以外各文件的 SHA-256。
