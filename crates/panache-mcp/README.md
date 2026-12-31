# Panache 本地 MCP

通过支持 stdio 的 MCP 客户端把 Markdown、PDF 或 Word 作业排成手写页。文字整理使用工作台的 Markdown、LaTeX 和表格转换器，PDF 和 Word 使用文档提取器。预览和导出都在本机调用同一个 Rust 引擎。

## 在桌面版连接 AI 客户端

1. 完整解压或安装桌面版，在「应用设置 → 连接 AI 客户端」复制本机配置。
2. 在支持**本地 stdio 服务**的 AI 客户端中注册名为 `panache` 的服务。使用 `mcpServers` 格式的 JSON 配置可直接合并其中的 `panache` 条目，保留已有服务。若客户端使用表单、TOML 或其他格式，按其格式填入复制结果中的 `command` 和可选的 `args`。程序路径填作一项，每个参数各占一项。
3. 在客户端重新加载 MCP 配置或重新连接，问它「请调用 Panache 列出可用字体」。收到本机的字体文件名就表示连接成功。若客户端只接受服务器网址，请选择能在本机启动 stdio 程序的客户端。

**连不上时，先看卡在哪一步。** 如果桌面版一打开就提示「内置手写引擎无法运行」，这是进入设置前的启动问题，和是否在 AI 客户端填写了配置无关。记下 Panache 版本和系统版本。若配置已复制，但 AI 客户端没有收到 Panache 工具返回的字体名，请查看客户端的 MCP 启动日志。若提示找不到文件，从当前安装重新复制配置；若提示系统库版本不匹配，请记下完整错误，改 JSON 不会解决。

客户端通过标准输入输出启动 Panache，关闭工作台后也能使用。移动安装目录后可重新复制。

桌面包包含 MCP、字体和 Markdown 转换器，JavaScript 运行时已编入 MCP 程序。Windows 新安装使用根目录启动器，可自动跟随应用更新；从旧启动器升级的安装会使用当前版本的 MCP 路径，更新后请重新复制。

macOS 请先将 Panache.app 移到长期使用的位置，Linux 请先完整解压并保留可执行权限，然后再复制配置。工作台正常启动时只启动自己的渲染后端。MCP 在 AI 客户端连接时启动，关闭连接即退出。Android 和 iOS 使用进程内的手写引擎，移动版没有供其他应用调用的 MCP 入口。

同一次整稿导出可以跨节复用字体。一次预览或导出结束后会释放已解析的大字体，最近四页预览仍可直接取回。下一次生成未缓存的页面时会重新加载所需字体。

如果替换了已配置的字体文件，需要立即看新成图，请在 `preview_handwriting` 的默认或 `view=image` 请求中传 `fresh: true`。它会重新渲染所请求的一页，不改稿件版本、不登记复查；重绘失败会返回错误并清掉这一页的旧缓存。加入新字体名仍需重新连接。

## 从源码构建

在仓库根目录运行以下命令。构建需要项目指定的 Rust、Flutter 和 Python。

```sh
python scripts/build-text-worker.py
cargo build --locked --release -p panache-mcp
```

将以下条目加入 MCP 客户端配置，把示例路径换成本机绝对路径。Windows 的可执行文件名为 `panache-mcp.exe`。

```json
{
  "mcpServers": {
    "panache": {
      "command": "/absolute/path/to/target/release/panache-mcp",
      "env": {
        "PANACHE_MCP_HOME": "/absolute/path/to/my-manuscripts"
      }
    }
  }
}
```

桌面发行包中的 MCP 与客户端共用内置字体。开发构建从仓库读取字体和生成的 `app/web/prepare-text-worker.js`。单独移动可执行文件时，可将 `font_assets/` 和 `prepare-text-worker.js` 放在程序旁，或用 `PANACHE_FONT_DIR`、`PANACHE_MARKDOWN_WORKER` 指定位置。字体保留各自的[许可记录](../../assets/licenses/FONT-LICENSES.md)。

### 中文、英文与数字混排

新稿可以在 `save_section` 的 `style` 中直接传入混排设置。下面这组参数会加粗汉字 0.4 px，让英文和数字都用 Kalam 并缩至主字号的 92%，英文减细 0.3 px，数字减细 0.2 px。

```json
{
  "markdown": "实验 Lab 2026",
  "style": {
    "font": "李国夫手写体.ttf",
    "han_thickness": 0.4,
    "latin_font": "kalam",
    "latin_font_scale": 92,
    "latin_digits": true,
    "latin_thickness": -0.3,
    "digit_thickness": -0.2
  }
}
```

默认情况下，英文和数字跟随主字体和主字号。比例范围是 50% 到 150%。三种粗细补偿默认都是 0，分别作用于汉字、英文字母和数字，范围为 −2 到 2 px，步长 0.1 px，先于整页的 `ink_thickness` 生效。数字可独立调节粗细。用 `describe_controls(group="typography")` 查询选项。已有稿件用 `tune_handwriting` 修改，传 `null` 撤销该项覆盖并恢复创建值，传 `0` 清除该项粗细补偿。

### 英数字书写节奏

保存稿件后，用 `tune_handwriting` 传入 `changes={"latin_flow":65}`，在 `describe_controls(group="variation")` 中查看强度。参数为 0 到 100 的整数，默认 0，关闭后恢复原效果。
固定种子，比较 `little letter 2026 2026` 中相邻字母的倾斜和重复数字的字形。作用于正文以及矩阵、分式、根式、上下标、表格与图表标签中的 ASCII 字母和数字。空格、标点、结构边界和英数切换会打断节奏；内部布局测量沿用基础字形，不改变列宽、分式线与基线对齐。等宽和方格排版、数学符号与非 ASCII 字符保持原样。

下图使用相同文本、字体和随机种子。英文保留位置和旋转扰动，数字关闭这两项扰动，便于观察字形。

| 样例 | 关闭 | 65% |
| --- | --- | --- |
| Handlee | ![英文原样](../../docs/assets/images/latin-flow-letters-0.png) | ![英文节奏](../../docs/assets/images/latin-flow-letters-65.png) |
| 神韵英子楷书 | ![数字原样](../../docs/assets/images/latin-flow-digits-0.png) | ![数字节奏](../../docs/assets/images/latin-flow-digits-65.png) |

### 汉字结构变化

保存稿件后，在 `describe_controls(group="variation")` 查看 `han_variation`。
用 `tune_handwriting` 传入 `changes={"han_variation":60}`，固定种子并对比「田田田、明明明」的内横位置和左右比例。
参数范围为 0 到 100 的整数，默认 0。只改变正文中独立汉字的内部比例，小字和窄字减弱或跳过。数字、希腊字母、表格单元格和图中标签不使用这一变形。

### 函数图

查询 `list_tex_packages` 时输入「正弦」，把示例的 `markdown` 交给 `save_section`，即可画出带虚线辅助线的正弦曲线。调用 `preview_handwriting` 时传 `view="layout"` 和 `drawings_only=true` 核对识别数量。三角函数按弧度计算。区间跨越奇点时整图保留源码，需拆成连续区间。详见[函数图说明](../../docs/math-support.md)。

### TeX 扩展包

查询 `list_tex_packages` 时，`standard_examples` 列出工作台直接支持的常用写法。可搜 `tikzcd`、`推理树`、`三线表`、`crefrange`、`qty` 等命令、环境或主题。把返回的 `markdown` 原样传给 `save_section` 即可，示例的 `name` 不能作为扩展包 ID。一次最多给四例，未命中也可能是示例尚未收录。省略查询仍只列扩展包。

新稿省略 `tex_packages` 时会启用与工作台同源的默认内置包。可以直接写 `$\ce{2H2 + O2 ->[\Delta] 2H2O}$`，生成带条件的反应箭头。用 Markdown 反引号包住命令即可按字面打印。`tex_packages: []` 关闭扩展，普通公式仍可使用。

如需自定义包，在 MCP 客户端的 `panache.env` 中设置 `PANACHE_MCP_TEX_PACKAGE_FILE`，值为运行 MCP 的电脑上的 JSON 文件绝对路径。支持[扩展包指南](../../docs/tex-packages.md)中的单包、包数组和 `{ "packages": [...] }`。只有请求查看或选用自定义包时才读取这个文件。MCP 与工作台各自配置扩展包，MCP 工具可按稿件选择包。

普通分数等标准 TeX 可直接写。需要陌生的学科记号时，调用 `list_tex_packages` 查看内置包的用途和默认状态。可用 `query` 按主题、ID 或命令查一条写法示例，例如 `"变换对"` 或 `"Laplace transform"`；多个词需同时命中，命令精确命中时只返回该命令。默认已启用的内置包可直接使用。只有用户要使用自己配置的包时才传 `include_custom: true`。再传 `query: "sigarrow"` 可查到它的命令拼写和参数格式。没查到需要的命令时，确认用户想采用什么写法。比如选用[控制理论示例包](../../examples/tex-packages/control-theory.panache-tex.json)时，先让本地配置指向该文件，再用以下参数建稿。

```json
{
  "markdown": "$U(s) \\sigarrow{G(s)} Y(s)$",
  "tex_packages": ["panache.mhchem-arrows", {"custom": "community.control-theory"}]
}
```

显式列表就是完整选择，按列表顺序加载。两个包定义同一命令时，后面的规则生效，保存回执会提示冲突。未知 ID、重复 ID、无效包或规则循环会在保存前报错。文件最多 256 KiB，包目录和每份稿件的选择各最多 32 个包、512 条规则，随稿保存的定义最多 512 KiB。

包列表只能在建稿时指定。服务把所选定义保存到稿件中，之后的整节保存与局部替换沿用当时的定义。`save_section` 回执和 `read_section(view="summary")` 返回 `tex_package_ids`，按加载顺序排列。预览和导出读取指定版本已经整理好的文本。升级前的稿件继续使用空选择，修改或删除自定义包文件只影响之后新建的稿件。想使用另一套定义时，可读取原文创建新稿。

## 直接导入 PDF 或 Word

用 `import_document` 读取运行 Panache 的电脑上的 PDF 或 Word `.docx`。`document_path` 是该电脑可读的文件绝对路径。收到聊天附件时，先将附件保存到这台电脑。稿件默认用文件名作标题，也可传 `title`。`style` 可沿用 `save_section` 的纸样、字体和数学笔形设置。

```json
{
  "document_path": "/absolute/path/to/lab-notes.docx",
  "style": {"homework": true, "paper": "ruled", "math_writing_style": "loose"}
}
```

- `status: "imported"` 返回新稿的 `draft_id`、`revision` 和 `section`。用 `preview_handwriting` 核对正文、公式和图，再用 `export_handwriting` 导出 PDF 或 ZIP。
- `status: "confirmation_required"` 附带 `warnings` 和 `warning_messages`。此时未创建稿件。向用户说明可能遗漏的内容，得到同意后用同一文件请求重试，加上 `allow_partial: true`。
- 工具从 PDF 读取文字层，从 `.docx` 导入可读取的正文、标题编号、公式和内嵌位图。无文字层的扫描 PDF 需先做 OCR。旧 `.doc` 需先另存为 `.docx`。导入上限为 32 MiB、200 页 PDF 和 100,000 个提取字符。具体格式行为见[文档导入说明](../../docs/document-import.md)。

每个节版本保存自己的 `source_format`，保存回执和 `read_section` 均返回该字段。文档导入的节为 `engine`；修改时先用 `view="source"` 分页读全原文，再通过 `save_section.markdown` 提交修改后的完整引擎原文。服务沿用该节格式，不重新执行 Markdown 转换，因此未修改的字面符号、公式和内嵌图片数据保持原样。新建或追加的节仍为 `markdown`，即使同稿其他节来自文档导入。预览和导出直接读取指定版本的已准备文本。

旧数据库中没有格式记录的节继续按 `markdown` 处理；原文与已准备文本相同不足以证明来自文档导入。升级前导入的稿件若需要编辑，应从原文档重新导入并核对后修改。整节保存 `engine` 源时分别检查正文和图片额度，`markdown` 源仍检查完整输入字符数。`replace_section_text` 同样沿用已存格式，适用于编辑额度内的独立单行正文与图片结构。含公式、复杂标记或大图的节可用整节保存。

## 写稿、预览和复查

只有一句「帮我做一份手写作业」时，先贴要写的内容。想打印，就用普通纸样做 PDF；想填在老师发的练习纸上，就用那张纸的照片；想把字放进海报，就用透明字迹，解开 ZIP 后取出 PNG。已经说清「用这段话做打印版」就可以直接开始。

可以先说「用这段话给我看第一页」，看过后说「字大一点」，再说「就用这一版」。客户端按同一稿件的版本号取预览和导出。查看小样使用 `preview_handwriting(view="image")`，无需创建检查单。

想让 Markdown 表格像徒手画的，可在建稿时传 `style.hand_drawn_tables=true`，或用 `tune_handwriting` 传 `changes={"hand_drawn_tables":true}`。实线和虚线的弧度、笔压会随种子变化，虚线的长短和间隔也会略有不同。交点和单元格位置保持固定，矩阵沿用原画法。默认关闭，传 `false` 关闭，传 `null` 恢复建稿时的选择。可用 `describe_controls(group="ink", draft_id=...)` 查看当前值。

表格下方的正文会按实际倾斜后的表框避让。整页复查发现表格末行与下方文字可能连在一起时，`preview_handwriting(view="review")` 会在同一次响应里给出 `table_clearance_check` 和原尺寸局部图。直接读末行和后面的文字即可判断是否需要调整间距。

试验性的 `replace_section_text` 可按当前稿件版本替换已有节中的一整行，无需重传节内图片。整节的各块须用空行分隔，每块须为单行正文或已验证的独立内嵌图片。默认模式下，所有正文行只允许字母（含汉字）、数字和行内普通半角空格。即使只想改「春天」，另一段的「踏青真好。」也会因含句号触发下面的重试提示。

旧值与新值须不同，默认各为 1–160 个字符。旧值须独占一行，并且在整节原文中只出现一次。例如，另一行的「初春天气」也含有「春天」，替换就会因匹配有歧义而被拒绝。目标节已有保存的手摆字形调整时也会拒绝。创建、追加或修改其他复杂内容可用 `save_section` 传完整原文；已知整节含公式、代码等复杂标记时，可直接读取同版原文。快捷替换会先核对整节结构与已保存的手摆。

只有回执明确提示普通标点或长行可重试时，才原样重试 `replace_section_text`，加上 `retry_plain=true`。服务直接使用已存原稿，核对处理后的全文只变了目标行、内嵌图片数据完全一致后才保存。重试仍要求唯一的完整独立段、相同版本和引擎字数上限；支持的额外字符是 `，。！？；：、（）“”‘’,.!?;:()`。复杂标记、找不到的文字或目标有歧义时，保留原稿并核对具体位置。

遇到手摆保护时，先告诉用户文字尚未修改、位置仍在原版。整节保存会重新排版，新版不会自动继承手摆。让用户选择保留现版，或允许重新排版后看预览。用户要求保持原位时，不能仅凭旧字形编号或相同的移动距离就声称位置已经恢复。明确同意重新排版后，可以按同一版本读全原文、保留其余内容，用相同版本号调用 `save_section` 并预览新版。若无法确保图片等内容能完整重存，应先告诉用户并保留原稿。

写作业时，客户端可直接传 `{"markdown":"第一题","style":{"homework":true}}`。作业优先使用随包的李国夫手写体。新建清晰笔记作业时，`style.relaxed_handwriting` 默认是 `false`，字形较稳。想增加字形大小和倾斜的变化，可以设为 `true`，这也是其他新建作业的默认值。指定字体会优先使用。同一稿件的随机种子随稿保存。

随手演算或课堂速记有公式时，建稿传 `"style":{"math_writing_style":"loose"}`，量词、运算符、希腊字母与根号会使用潦草手写笔形。讲义、誊清稿可用 `neat`（默认）。这个选择独立于正文的大小与倾斜变化，可与任意底纸和字体搭配。已有稿件可通过 `describe_controls(group="typography", draft_id=…)` 查看实际模式，再用 `tune_handwriting` 传 `"changes":{"math_writing_style":"loose"}` 修改；传 `null` 恢复该稿建稿时的选择。回读修订时，文本视图中的 `style` 记录建稿值，`controls` 记录该版覆盖值，`describe_controls` 的 `values` 给出两者合成后的有效设置。

稿件会原样保存嵌入的图片，正文里的插图会画成手绘线稿，无法保留原彩。颜色很重要时，请先看这一页的小样，别把插图改成整页底纸。

使用自己的纸张时，在第一次调用 `save_section` 时传入 `paper_path`，例如 `{"markdown":"第一题","paper_path":"C:/作业/南昌大学横线纸.jpg"}`。路径指向运行 MCP 的电脑上的图片。默认保留原照片，按识别到的横线投影字迹和插图。`paper` 返回排版尺寸、边距、行距、识线结果，投影时另有原照尺寸。可用 `preview_handwriting(view="paper")` 单独看底纸，或在导入时通过 `paper_guides` 指定参考线。需要校平底纸时传 `paper_mode="flatten"`。无可靠横线时保留底图，使用普通行距。纸张随稿件保存一次，后续追加、回查、预览和导出可在原图移动后继续使用。

### 按使用场景建稿

| 用户想要的成品 | 建稿和交付 |
| --- | --- |
| 海报题字、社交配文 | 在 `style` 选定字体、字号和墨色。只要字样时传 `"transparent_background":true`，然后 `export_handwriting(format="zip")`，每页 PNG 保留排版画布大小和透明边缘。若要把上传的插画作为构图底图，传 `paper_scene="artwork"`，按需要用 `view="image"` 看留白。 |
| 平板截图、清晰横线笔记 | 首次传 `paper_path`、`paper_scene="clean_notes"` 和 `style.homework=true`。正文与纸张就绪后即可导出。用户想先看版面，或工具提示公式等具体内容需要核对时，再看对应页。 |
| 透视、阴影或清晰度变化明显的实拍纸 | 首次传 `paper_path` 和 `paper_scene="photographed"`。按回执看成稿与原照，检查落行、笔画和附近纸面。发现错位再量参考线，发现局部墨色失配再调整并复看同处。 |

艺术底图在默认 `paper_mode="photo"` 且未传 `paper_guides` 时沿用原画布，装饰横线不参与排版。显式传 `paper_mode="flatten"` 会尝试识线并校平。识出横线且字号达到或超过行距时，字号会随之缩小。要按自己量取的参考线排版，可在 `photo` 模式传 `paper_guides`。

只知道底图、用途未明时可省略 `paper_scene`。导入回执的 `paper.scene` 给出工作方式，`paper.scene_source` 给出依据。规则横线、清晰边缘和均匀底色支持自动选用清晰笔记。新稿检测到可靠的平面横线时，将笔画放进对应格子，未指定字号时按行距留白。证据不足时保留照片复核入口；这种回执的来源为 `conservative_fallback`。明确指定的场景优先。带参考底纸创建透明稿时，省略场景会选用艺术排版。若要生成能叠回清晰横线纸的透明字层，建稿时同时传 `style.transparent_background=true` 和 `paper_scene="clean_notes"`，再导出 PNG ZIP。透明稿导出 PDF 时保留底纸。

![上图对比清晰笔记首次生成的落行，下图对比实拍纸按线校准前后的四句正文](../../docs/experiments/paper-scenes-comparison.webp)

如果照片是聊天附件，先用客户端支持的文件传送功能，把照片交给 Panache。云端没有这项功能时，可在照片所在电脑连接桌面版再使用。复制手机或另一台电脑上的路径不能传照片。带视觉能力的模型可以查看客户端转交的预览图。客户端或模型只能处理文字时，可读取版面和像素测量，并请用户打开导出文件确认外观，再按反馈修改。

| 工具 | 用法 |
| --- | --- |
| `list_fonts` | 按名称、文件名或来源（`bundled`、`user`、`system`）检索字体。默认 20 项，使用 `next_offset` 翻页。传入 `sample` 可在稿件的纸张上比较当前字体和一至两个候选字体。 |
| `save_section` | 用 `markdown` 新建稿件。首次可传标题、字体、字号、纸样、墨色、种子和作业排版模式。返回 `draft_id`、版本号和节号。含公式或 TeX 命令的节还会返回 `formula_review`。若本次涉及这些内容，补上成稿页码和原尺寸 `region`，分别核对公式结构、字面命令和邻近内容。 |
| `import_document` | 用本机 PDF 或 `.docx` 创建稿件。若有遗漏提示，确认后再导入可用内容。 |
| `list_drafts` | 找回本地稿件和最新版本。每批 20 条，可传 `offset`。 |
| `read_section` | `summary` 取版本、长度和样式；默认 `excerpt` 隐去正文中已识别的内嵌图片数据；`source` 读取精确 Markdown 或导入后的文本。后两种视图按字符分页，默认 1000 字，单次最多 4000 字。 |
| `preview_handwriting` | 默认返回首页 PNG。用 `section`、`page` 查看指定节中的一页，两者从 1 开始。 |
| `export_writerstudio` | 提供稿件和整页宽度（毫米），把一页、一节或整份稿件导出为[离线写字机工程](#导出-writerstudio-工程)。 |
| `export_handwriting` | 按节顺序导出整份稿件，返回绝对路径、版本和实际页数。格式可选 `pdf` 或 `zip`，ZIP 从 `0.png` 开始编号。导出结果的 `review.unreviewed_pages` 按打印顺序列出缺少整页复盘的 `section`、`page`。只要求导出并列出缺单页时，直接转述回执。用户要求补验时，再按导出的版本和坐标调用 `preview_handwriting(view="review")` 建单。PDF 的 `review.pdf_pixels` 和 ZIP 的 `review.zip_pixels` 都与该版各页最近一次整页检查单比对：`pages_matching_latest_review` 计相同页数，`different_pages` 列出像素不同的节内页码，`reviewed_pages_without_digest` 计有单但无摘要的页数。无单的页不参与比对。PDF 含底纸，若检查单来自透明预览，回执会标明 `not_compared_transparent_preview`。 上传底纸仍含透明像素的页会列入 `not_compared_translucent_pages`，因为 PDF 无法保留其透明度。像素匹配只说明成品与检查单中的图像一致。 |
| `describe_controls` | 调参时可将参数直接放在 `changes` 内，也可写成 `{"changes":{"variation":{"perturb_theta_sigma":0.07}}}`。传 `{}` 列出参数组；只传 `group` 查看参数、单位、范围和枚举值。传 `group` 和 `draft_id` 读取当前保存版的实际值，另带 `revision` 可查指定版。行距和页面几何查 `layout`；底纸参考线校准不在该组。 |
| `tune_handwriting` | 可在原稿上更新参考线、导入本机字体，并一次提交多项全稿参数，如 `{"ink_opacity":85,"word_spacing":2}`。`null` 恢复建稿时的设置。 |
| `storage_usage` | 查询目录和逐稿用量，以及当前预算。 |
| `plan_cleanup` | 按稿列出废弃临时文件和受保护的已交付导出。 |
| `apply_cleanup` | 复核计划，仅清理选中的废弃临时文件。 |
| `annotate_review` | 将用户原话或模型观察挂到指定复盘 ID，保持稿件版本号。 |
| `adjust_glyphs` | 先用 `preview_handwriting(view="layout")` 取编号和坐标，再按同一节、页和版本调整选中字形。 |

若本次只改稿、打印和统计缺单页，可在客户端的 MCP 服务配置中设置 `PANACHE_MCP_PRESERVE_REVIEWS=1`。该连接仍可正常调参、看图和导出，完整检查单与评语会保留原样。

例如用 `list_fonts(query="楷", source="system", limit=8)` 检索系统字体。把 `entries[].id` 用于建稿的 `style.font` 或调稿的 `changes.font`。随包字体继续接受原文件名。个人和系统字体会随稿保存，删除源文件后仍可预览历史版本。TTF、OTF 和 TTC/OTC 中带轮廓、单个字面大小不超过 32 MiB 的字体可供选择。

给照片作业选字时，先用正文中的一行试排，例如“基本块 B1（1～2），if i > 10”。在精修位置前调用 `list_fonts`：

```json
{"sample":{"draft_id":"稿件 ID","revision":1,"fonts":["华阳手写体.ttf","李国夫手写体.ttf"],"crop":[200,300,580,160]}}
```

`crop` 是原图的左、上、宽、高。请替换为稿件实际文字所在位置；省略时比较整页。客户端会收到标有字体的图片。选中候选后使用其 `tune_arguments`。图中标签若由外部程序绘制，应在绘制时采用选定字体。新作业的嵌入图沿用正文笔色、透明度、粗细和柔化；已有稿件可用 `tune_handwriting(changes={"illustration_uses_pen":true}, preserve_local_adjustments=true)` 启用。

桌面与 MCP 共享“我的字体”目录，`list_fonts` 的 `user_dir` 给出绝对路径。Windows 使用 `%LOCALAPPDATA%/Panache/fonts`，macOS 使用 `~/Library/Application Support/Panache/fonts`，Linux 使用 `$XDG_DATA_HOME/Panache/fonts`（默认 `~/.local/share/Panache/fonts`）。可通过 `PANACHE_USER_FONT_DIR` 指定绝对路径。把字体放入后调用 `list_fonts(source="user", refresh=true)`。

面向 AI 客户端的调用示例、披露边界和测量口径见[工具设计](tool-design.md)。

查归属某版、某节、某一页的整页复盘，可用 `read_section(view="review", revision=3, section=2, page=1, draft_id=…)`。返回最近记录在这个位置的测量值、原检查单编号及注明来源的评语。该位置没有记录时返回 `status="no_recorded_review"`；直接按数字页码查单不会排版，也不判断该页是否实际存在。已知检查单编号时仍可按 `review_id` 精确读取。

如果用户问“增加某段话以前，某一节最后那张验过吗”，把新增段落中独有的原文字串传给 `before_text`，目标节传 `section`，页码传 `page="last"`。服务端按当前运行环境重新分页，在该字串首次出现的前一版定位目标节末页，然后查这个页码的检查单。返回的 `before_text_match` 标明新增文字所在节和引入版本，顶层的 `revision`、`section`、`page` 标明查单位置。字串跨节重复或同节删后重加时，结果列出最早两个加入时点及对应的前一版。可查的正文节附有简短开头，便于区分补记所在节和实际要查的节。请用户选择，也可分版回答。按补记或末页查多节稿时需明确待查节号。无匹配或首次建稿就存在时，请核对原文或提供明确版本。末页定位使用该版稿件以及目前可用的字体和版式，不读取历史末页页码，不返回图片，也不会新增检查单。单据的 `revision` 表示受检版本，`filed_at_revision` 表示首次入档时稿件的最新版本。旧库没有保存这一信息的单据返回 `null`。回答“补记前验过吗”时请同时转述 `receipt_summary` 中的时间结论。

`page="last"` 返回的 `page_resolution` 会说明页码来自当前环境重新分页。返回的单据或缺单结论只适用于这次定位出的页码，不能证明那是当时的末页。缺单时，`other_recorded_reviews.entries` 最多列出同一版同一节其他五页最近归档的检查单编号；更多页未列出时 `truncated=true`。这些只是候选原单，最大页码也不一定是当时的末页。知道原单号时用 `read_section(view="review", draft_id=…, review_id=…)`；知道原页码时按原版本、节号和数字页码查单。两种方式都无需重新分页。

可用下列 stdio 回归测试复现外部字体同名替换后的末页定位和原单回查：

```sh
uv run --script crates/panache-mcp/tests/last_page_provenance.py target/release/panache-mcp app/web/prepare-text-worker.js
```

预览的页码在每一节内从 1 开始。翻过一节末页时，错误信息给出这节的实际页数，以及所查版本中下一节的起始页；历史版本已到末节时会提示到此为止。

长作业可以按题组或章节分次传入，每节从新页开始。需要连续排版的段落放在同一节，公式、表格、代码块也应完整放在一节内。追加时带上 `draft_id` 和上次返回的 `expected_revision`；修改已有节时再给出 `section`。另一位客户端抢先保存后，用 `read_section` 复核最新内容再提交。

每次保存只转换这一节，Markdown 原文和整理结果存入本地 SQLite。预览某节第 N 页时，引擎从该节开头排到第 N 页，只编码选中的一页。进程内保留最近生成的四张预览，修改其他节仍可复用。预览和导出传相同的 `revision` 可锁定稿件。种子和样式随稿保存，复现时需使用相同字体和引擎。

整稿上限为整理后 10 万字、200 页。完整导出只在调用导出工具时执行；客户端可以取消，提供进度令牌时可看到已完成页数。ZIP 逐页写盘，PDF 在内存中组装压缩页面后写盘。结果成功后才移入 `exports/`。稿件及历史持续保存在 `PANACHE_MCP_HOME`；Windows 默认是 `%LOCALAPPDATA%/Panache/mcp`，其他系统默认是 `$XDG_DATA_HOME/Panache/mcp` 或 `~/.local/share/Panache/mcp`。

想在聊天里拿到文件时，能处理 MCP 内嵌文件的客户端可在导出时传 `include_file=true`，把收到的 PDF、ZIP 或 `.wsproj` 作为附件显示给用户。512 KiB 以内的完整文件可以随回复传送。更大的文件仍在运行 Panache 的电脑上，两端共用磁盘时可直接打开返回的路径。聊天客户端给出用户可打开的下载链接时，直接把原链接交给用户。确认已展示附件但没有链接时，告诉用户在聊天附件中取件。`file_transfer.status=included` 表示工具回复带有文件内容。纯文字窗口或尚无客户端确认时，说明文件已导出，并按本机路径给出取件位置。这个路径和内嵌资源 URI 都不能当作下载链接。

## 导出 WriterStudio 工程

`export_writerstudio` 是实验性离线导出工具。必填 `draft_id` 和含页边距的整页纸宽 `width_mm`，纸高按原画布比例换算，宽高均须在 10–1000 毫米内。省略 `revision` 时取调用开始时的最新版。整份工程使用同一版正文、版式、种子和逐字调整。工具会隐藏底纸，无需修改透明背景设置。透视照片请先换成平面稿。

| 要导出的范围 | 在必填项之外传入 |
| --- | --- |
| 第 1 节第 1 页 | 无需额外参数 |
| 第 2 节第 3 页 | `"section":2,"page":3`，节号和节内页码从 1 开始 |
| 第 2 节全部页面 | `"section":2,"all_pages":true` |
| 整份稿件 | `"all_pages":true`，省略 `section` 和 `page` |

`all_pages=true` 时不能传 `page`。以下示例将第 4 版的所有节合成一个工程，按实测 0.35 毫米的笔宽，为较粗的笔画少量补线。

```json
{"draft_id":"稿件 ID","revision":4,"width_mm":148,"all_pages":true,"mode":"hybrid","pen_mm":0.35,"compensation":"light","include_file":true}
```

- `format` 默认 `wsproj`。支持五类导出：
  - `"wsproj"`：WriterStudio v1 多页/单页静态工程；
  - `"svg"`：单页 `1:1` 物理毫米单线 SVG（`width`/`height` 标为 `mm`，不接受 `all_pages=true`），便于在 WriterStudio 用「插入 → SVG 矢量图」放入现有页面而不覆盖当前工程，也可直接交给 Inkscape/AxiDraw、`vpype` 等工具；可选 `svg_grouping`（默认 `blocks` 兼容 WriterStudio，`by_color`/`by_kind` 输出 Inkscape/AxiDraw 图层，`axidraw` 额外输出不落笔的 `%0-guide` 纸张/横线/墨迹框/四角套准参考层及多色间的 `!pause-pen-*` 自动换笔暂停层，`preview` 在此基础上再增加不落笔的 `%0-travel` 抬笔/换笔虚线层与 `%0-direction` 起笔圆点/中点运笔箭头诊断层）；
  - `"json"`：开放 `panache-plotter` v1 轨迹 JSON（左上原点毫米坐标、预计算横线参考 `ruling_y_mm`、分块包围盒、笔色 `color`/`pens`、预估耗时及逐点 `0..1` 墨迹压感采样），支持单页或整稿；可选 `max_segment_mm`（`0.1–50` mm）为 SCARA/BrachioGraph 等非线性机构做等弧长细分与压感线性插值；
  - `"gcode"`：离线确定性 GRBL 1.1 / grblHAL / Marlin / Klipper 单页 G-code（不接受 `all_pages=true`），支持默认 Z 轴（可选弹簧笔压感 `z_pressure_mm` 与起收笔渐入渐出 `taper_mm`）、五种舵机/模拟输出方言（`grbl_m3` / `laser_m3_m5` / `marlin_m280` / `klipper_set_servo` / `grblhal_m68`）、自定义停靠/换笔坐标（`park_mm`）、空走框定（`mode: "frame" | "frame_then_pause"`）、两点斜纸刚体对齐（`two_point_align`）、床尺寸预检（`bed_mm`）、多笔换笔暂停（`multi_pen: "pause_on_color"`，Klipper 输出 `PAUSE`）、中性笔/钢笔短点驻留（`dot_dwell_ms`，默认 `0`）、微间隙接笔（`merge_gap_mm`，`0..=1.0` mm，默认 `0` 关闭）与可选进度/断点续写标记（`progress: "off" | "comments" | "m73" | "lcd"`，默认 `"off"` 逐字节不变，拒绝 `mode: "frame"`，`m73`/`lcd` 勿发给原版 8 位 GRBL 1.1）；
  - `"hpgl"`：离线确定性经典 HP-GL 单页文件（不接受 `all_pages=true`，`40` 整数绘图单位/mm，纯 ASCII、单行 `< 72` 字符、零 `-0`），可选 `hpgl` 配置（`origin`、`velocity_cm_s` `1..=120`、`force` 笔压 `FS1..FS8`、`park_mm` 自定义收尾停靠坐标、`frame_only` 无落笔旋转空走框定、`pen_carousel` 将笔色映射到 `SP1;`..`SP8;`、`merge_gap_mm` 同笔槽 `PD` 连续接笔及 `bed_mm` 越界前检），适配 HP 7475A/Roland/Graphtec、Inkcut 与 Chiplotle。
- `gcode` 仅在 `format="gcode"` 时可用，例如 `{"lift":{"kind":"servo","pen_up_pwm":35,"pen_down_pwm":95,"dwell_ms":120},"origin":"bottom_left","draw_feed_mm_min":1800,"dot_dwell_ms":80,"merge_gap_mm":0.18}`；`hpgl` 仅在 `format="hpgl"` 时可用，例如 `{"velocity_cm_s":15,"pen_carousel":true,"merge_gap_mm":0.18,"bed_mm":[210,297]}`。
- 传入 `"calibration":true`（可选 `"calibration_height_mm": 210`，范围 `80–1000`；省略时按草稿底纸宽高比换算）时，跳过正文排版直接生成四分区纯矢量硬件标定样张并支持全部五种 `format` 输出（仅限 `page=1`，不接受 `all_pages=true`）。
- `mode` 默认 `hybrid`，沿用手绘格线、导线等已有笔路，其余墨迹估算中心线。选择 `centerline` 可全部按墨迹提取中心线。
- `dot_dab`（默认 `false`，标定样张不可用）：开启后将长度不超过 `clamp(max(0.45 × pen_mm, 1.45 × scale_mm), 0.06, 0.32)` mm 的开放极短点画（如 `i`/`j` 顶圆点、句点、冒号/分号点）替换为 `28°` 倾角、`11 点钟` 逆时针 `405°` 的 7 顶点微椭圆滚珠润墨轨迹，跨全部五类格式生效。
- `pen_mm` 是实测落纸线宽，默认 0.35 毫米，范围 0.1–2 毫米。`compensation` 可选 `off`（默认）、`light`、`full` 或 `pressure`。前两者只在较宽的中心线笔画旁补线；`pressure` 不额外补线，而是沿法线测算中心线逐点墨迹宽度并写入可选的 `widths`（毫米），供 WriterStudio 的动态 Z 轴笔压使用。
- 回执的 `pages` 是实际页数，`source_pages` 按工程页序列出原稿的 `section` 和 `page`。`requested_mode` 记录所选模式，没有原生笔路时 `mode` 沿用 `estimated_centerlines`。总笔路数 `strokes` 包含原生笔路 `native_strokes` 和补线 `extra_strokes`。`pen_down_mm` 为 WriterStudio 优化前的落笔总长，`air_travel_mm` 为抬笔空程总长。

整稿最多 200 页、60,000 条笔路、800,000 个点和 24 MiB。遇到空白页、超限或取消时不会交付残稿。可改选单页或关闭补偿后重试。导出不改稿、不登记 RSI 交付，也不连接设备。请在 WriterStudio 或上位机逐页核对纸张、原点、行程、标点与抬落笔方向，先抬笔空程检查再在废纸上试写。详见[排版与实物笔宽](../../docs/writerstudio.md)。

### 用两个 MCP 服务验证工程交接

日常使用可以[在 WriterStudio 里取回预览](../../docs/writerstudio.md#在-writerstudio-里取回预览)。若要验证两个项目的接口是否兼容，下面的可选开发测试会自建临时窗口，不使用正在编辑的文档。

在 Linux 准备 Python 3.12 虚拟环境、[WriterStudio 0.4.5 源码](https://github.com/ZhengXieGang/WriterStudio/tree/ee21135c0331f4e16e9bae692ef7800e0b74e5f7) 的 `requirements.txt` 依赖及 `mcp==1.30.0`。从 Panache 根目录[构建程序和 Markdown 转换器](#从源码构建)，保留内置字体。将上游源码路径、可执行文件和新的输出目录换成本机实际位置。临时目录须允许执行。

```sh
python3 -sB scripts/tests/verify-writerstudio-mcp.py . /path/to/WriterStudio \
  target/release/panache-mcp target/writerstudio-check
```

脚本通过标准输入输出（stdio）创建两节稿件，从版面中找出表格和坐标图，按版本微调后导出整稿和第二页 SVG。它核对两份附件与本地文件，再用 WriterStudio 的 SVG 导入器按原尺寸读回第二页。扣除插入时的原点平移后，每个点与工程坐标的偏差须小于 0.001 mm。上游官方 MCP 桥将整稿交给临时 Qt 窗口，逐页核对坐标、版面和预览。

验证通过后，输出目录里有 `sample.wsproj`、`page-2.svg`、`page-1.png`、`page-2.png` 和 `result.json`。

测试只监听系统分配的临时本机回环端口，使用独立配置、内存设置和离屏窗口。上游工具只允许本次样稿的打开、列页、切页、版面检查与回图。结束时关闭监听。测试不需要运行中的 WriterStudio，也不连接串口或发送设备指令。

## 容量与清理

用 `storage_usage` 查询数据目录内常规文件的长度、数据库及其 WAL/SHM 大小、导出目录和所在卷剩余字节。可传 `draft_id` 查看一稿的正文历史、底纸、字体、逐页证据、评语等内容字节数。文件长度、SQLite 内容长度和磁盘分配量口径不同。跨稿复用同一字体的文件目前仍按稿保存。

管理员可在 MCP 启动环境设置以下无符号整数字节值，默认均未设置。多个 MCP 进程共用一个本地目录时应使用相同配置。

| 环境变量 | 触发行为 |
| --- | --- |
| `PANACHE_MCP_WARN_BYTES` | 目录文件总长度达到阈值时，用量查询返回 `warning=true`。 |
| `PANACHE_MCP_MAX_HOME_BYTES` | 用目录剩余预算控制新的字体、底纸、导入文档和导出内容。手动录入的正文、复盘与 SQLite 页、索引、日志仍可增长，这是大文件写入预算。 |
| `PANACHE_MCP_MIN_FREE_BYTES` | 为该磁盘卷保留空间。导入时检查内容长度；导出时按文件增长量检查，包括 ZIP 写入和结尾索引。 |

容量不足时可继续读取稿件、比较历史和查询用量。查询不会改变稿件。导出、导入大文件和执行清理共用同一数据目录的跨进程锁；遇到 busy 可在当前操作结束后重试。

1. 用 `plan_cleanup(draft_id=…)` 只读预览。每页最多 50 条登记，可用 `next_after_id` 继续。成功交付的 PDF、ZIP 和 `.wsproj` 列出版本、文件名与字节数，交付路径可能仍有人引用。旧版未登记文件计入目录用量。
2. 只有 `abandoned_temp` 可以交给 `apply_cleanup(plan_id=…, candidate_ids=[…])`。计划限当前服务进程，五分钟有效。工具在执行时复核登记、文件身份、修改时间、大小和任务锁，返回实际移除的文件长度及跳过原因。
3. 若用户要求的释放量大于可安全清理的字节数，报告差额。成功交付的导出、来源不明的文件、正文、历史、纸张、字体和复盘评语均受保护。低磁盘空间不会触发自动淘汰。需要删除已交付成品时，由用户按报告中的具体文件自行处理。

## 照片排版与成品复盘

一道模拟理工科作业，分别用 MCP 排在两张无横线的纸张照片上。点击成稿可查看原尺寸 PNG。

| 斜拍的无横线白纸 | 花影下的白纸 |
| --- | --- |
| [![木桌上的斜拍白纸，手写代码、基本块与流程图沿纸边排列](../../assets/examples/angled-sheet-5ad065421e7c.webp)](https://raw.githubusercontent.com/SXP-Simon/Panache/922b6c7303c6a1d86271e42929bb316eb9c953bb/screenshots/worksheet-lettering/round-7/worksheet.png) | [![花头遮住部分右侧纸边，手写作业与流程图避开花头](../../assets/examples/flower-shadow-a07835481c3a.webp)](https://raw.githubusercontent.com/SXP-Simon/Panache/1aea40070e551868368842392ca349a823d95de0/screenshots/worksheet-lettering/round-8/worksheet.png) |

底图摄影 · [Kaboompics](https://www.pexels.com/photo/empty-paper-sheet-on-wooden-table-4207708/) · [Andrzej Gdula](https://www.pexels.com/photo/white-printer-paper-on-brown-wooden-table-11485123/)

1. 表格、无横线纸和画作均可排字。用户已指定位置或委托选位时，直接按意图排版。落字区有歧义时，简短问“要写在哪个栏，哪些地方留白？”若必填区域在画外，或失焦、遮挡、透视已使它无法定位，建稿前指出具体缺哪一块，请用户补拍该区域或确认只填可见部分。已明确要求只写正文时，直接填写可定位的正文区。
2. 用 `save_section` 导入照片并保留版本号。用 `preview_handwriting(view="review")` 取得同一页的底纸、成品和叠图。整页复查图长边最多 900 像素，像素坐标以返回的 `photo_size` 为准。检查有字区域的横线、页眉、页边和需要保留的图案。
3. 调用 `tune_handwriting(draft_id, expected_revision, paper_guides, note)` 在原照片上重排全文。沿整行书写时，从首个可写格的下边线起编号，量取每条横线自己的左右端点。纸张弯曲处可补最多 7 个中间测点，如 `{"row":0,"left":[32,96],"via":[[180,106]],"right":[365,91]}`。2 至 32 条参考线可覆盖整个书写区，跳行时保留实际行号。无横线纸也可以指定想写入的区域。传空数组恢复建稿时的校准。旧版本仍可回看；改写书写区域会重置冲突的边距覆盖，重新排版后需重新选字。
4. 局部改动用 `preview_handwriting(view="layout", region=[[x,y],…])` 圈选字形中心，结果按页分批。把选中的 ID 和这次布局返回的版本交给 `adjust_glyphs`。用户点名要改哪几个字时，按 `ids` 的顺序传 `expected_texts`，例如 `ids=[4,6], expected_texts=["春","雨"]`。任一编号对应的文字不符，整批都不保存；版本冲突时重新查布局并定位。相同的字出现多次时，用上下文或位置区分。纯位置选区和旧客户端可以省略文字核对。同一原始行的文字用 `natural_line={"start":[x0,y0],"end":[x1,y1]}` 沿照片上的书写基线定位。默认保留原字号和字宽，短行留白；超长时可换行或扩大可用范围。多行需要统一缩放时使用相同的 `scale_percent`。`place_center` 平移字块；明确需要铺满四角时用 `target_quad`，回执给出纸面字形中心的最大主次轴伸缩比。局部字形还可分别调倾斜、浓度和笔画。调整后复查新版本。
5. 用 `read_section(view="trajectory")` 回看该稿的近期操作、简短调整理由和按页记录的复盘指标。有下一页时，把 `next_cursor` 作为下一次调用的 `cursor`。把需要人判断的歧义带回当前会话；确定符合用途后导出同一版本。

在横线底纸上交付作业时，用最终版本的 `view="image"` 看整页和 `ruled_row_check`。其中每行给出可见墨迹距上下印线的最小净空、首笔距本行可见左端的水平距离，以及字高占当地格高的比例。零净空表示紧邻，负值表示墨迹进入或越过印线边缘。先打开提示的原尺寸裁图，再对照缩进相同的几行、图前图后的字号和所有可疑行。纸线模糊、端点裁切或归行有歧义时应查看原纸。`view="review"` 将逐行读数保存在 `evidence.ruled_rows.rows`。已有同版整页检查的稿件，导出回执会列出疑似碰线或多行落入同一格的页码及检查单 ID。流程图预留整格时，`diagram_perspective_check.items[].ruling_positions` 可辅助核对图框四角和左右侧跨格数。

要核对局部改动，用 `preview_handwriting(view="review", region=…, revision=新版本, compare_revision=旧版本)` 查看同一区域的底纸、改前和改后图。移动字块时还可用 `previous_region` 圈出旧位置。需要保护的文字或页眉可单独圈选复查。区域使用原尺寸成品像素。[局部坐标与测量示例](tool-design.md#局部改动的复查)

画电路题时，将完整的 [CircuiTikZ 电路](../../docs/math-support.md#常见-circuitikz-电路)直接写入 `save_section.markdown`。伏安法测电阻用 `to[ammeter]` 和 `to[voltmeter]` 绘制两块表，`to[V]` 和 `to[I]` 表示电源。通过 `preview_handwriting(view="layout", drawings_only=true)` 定位整图，改接线时编辑该节源码。

在照片上画新的流程图时，把下例直接写入节的 Markdown。节点文字继承稿件的字体，图框和箭头按其笔画绘制。先给分支条件、箭头和节点留够空间，再移动整图。把图缩进小格会连同标签字号一起改变。已有位图的标签保存在像素中，需要改字形时可从已知题意重建节点和连线。

```tex
\begin{circuitikz}[flowchart]
\draw (0,0) node[ellipse]{开始};
\draw (0,-2) node[rectangle]{读取输入};
\draw (0,-4) node[ellipse]{结束};
\draw[->] (0,0) -- (0,-2);
\draw[->] (0,-2) -- (0,-4);
\end{circuitikz}
```

`node[ellipse]` 按正文标签的宽高绘制起止框，斜向连线也按中心坐标连接。带分支的例子见[算法流程图](../../docs/math-support.md#算法流程图)。

照片上的流程图、图标及插图应和正文落在同一纸面上。整页或局部 `view="review"` 的 `diagram_perspective_check` 给出图框当前四角、同位置沿纸面两轴的参考四角、四边的方向差以及底边/顶边宽度比。用 `preview_arguments` 比较原纸与成稿，必要时用 `native_image_arguments` 放大看节点、箭头和标签。沿图上下边比对原纸横线，再沿左右侧比对页边、表格竖线或连续横线的端点。纸面模型可能只校准了旋转；没有足够参照时保留不确定性。根据模型得到的四角不构成四个独立实测点。

整体已协调时保留原图。图和字都偏时先核对纸张标定；仅图形偏斜、且原纸有清楚的四角参照时，用当前版 `layout_arguments` 找根 ID，调用 `adjust_glyphs(whole_drawing=true, ids=[根ID], target_quad=四角)`。四角按左上、右上、右下、左下填写。只移动整图用 `place_center`。独立位图标签随根图共同变换；原先手动挪过的标签可用 `separate_detail_alignment` 核对。四角操作从原始图块布局重建，单纯平移保留局部几何编辑。修后复看相同区域和附近正文。`view="layout", drawings_only=true` 列出整图；`illustrations_only=true` 仍可选取位图的独立细节。

照片建稿和预览返回的 `paper_focus_check` 可用于比较不同位置印刷边缘的过渡宽度。请在推荐的原尺寸局部内对照底纸和成品，看同一位置的印字、细横线、手写字和图线。清晰度渐变时连同中间过渡区一起看。确有不协调时只选受影响的字或图块轻调柔化，复查改动区和原先清晰的区域。空白或低反差区域可能缺少测量依据。

判断照片上的字是否过重时，在整页复核的 `local_paper_ink_check` 中先找第一行，再比较中、下部的样本。按 `preview_arguments` 打开原尺寸的底纸和成稿，留意相邻的印字和细线。纸面亮度、印字浓淡和笔画清晰度是三种不同的线索。若标题比同处印字明显更深，可用 `layout_arguments` 定位字形，逐行调整 `adjust_glyphs.opacity`，以 `compare_revision` 查看交界与原先合适的区域。单个图块跨过深浅边界时，`opacity_ramp=[[0,65],[60,100]]` 会从图块顶部的 65% 逐渐过渡到高度 60% 处的 100%，下段维持原浓度。这些百分比乘在该字形原有的 opacity 上。

用户希望输出更接近轻微虚焦的照片时，先用 `preview_handwriting(view="image", export_blur_px=0.6, region=…)` 与同区域的 `0` 档比较。客户端可能缩放整页，局部裁图保留原始像素。选定后对同一稿件版本调用 `export_handwriting(format="zip", export_blur_px=0.6)`。数值为高斯模糊的标准差，范围 0–2 个输出像素。默认值为 0。纸与墨在合成后一起柔化，透明页保留透明度。PDF 和稿件自身的设置独立于这项 PNG 交付选项。

普通导出省略柔化参数。仅要求「稍微柔一点」时，可从均匀的 `export_blur_px=0.6` 试起。若指定上软下清、右上角偏软等方向，改用 `export_blur_gradient`，在同一版的预览和 ZIP 导出中传相同的对象。例如：

```json
{
  "from": { "x": 0.5, "y": 0.12, "sigma_px": 0.8 },
  "to":   { "x": 0.5, "y": 0.60, "sigma_px": 0.0 }
}
```

两个点的 `x/y` 以最终整张图片为参照，左上角为 (0,0)，右下角为 (1,1)。`sigma_px` 的单位是原图像素。强度按沿两点连线的像素距离比例平滑改变，两端以外维持端点值。上例在纸面上部使用 0.8 px，自高度 12% 起逐渐变清晰，60% 以下保留原像素。把两点放在一条斜线上即可指定斜向渐变。更换或旋转底图时，按新整页重新选点。两种柔化参数只能选一种。用 `view="image"` 和 `region` 分别查看两个端点及中间区域；局部复用整页的坐标和效果。

照片 PNG 的整页或局部复查可能返回 `png_finish_comparison`。在同版的两个参考区分别用 `clear` 和 `gradient` 原样调用 `preview_handwriting`，核对偏软一侧的纸与笔迹是否更协调，以及清晰一侧的小字是否完整。两端取自同方向可比的纸面印迹；较宽的印刷边缘也可能来自纸张或印刷。需要时可把两档裁区同步移到附近字迹。两档差别很小或细字变淡时，可直接交付清晰版。

作业表可用正文横线设置参考线，将同一页的课程、姓名等字块分别定位。若侧栏印字自下往上读，将原字块的左上、右上、右下、左下四角依次投到侧栏的左下、左上、右上、右下。复查时按栏核对读向、印字和留给老师的评分区。`changed_pixels_outside_reference` 也会计入正文参考区外有意填写的表头和侧栏，应结合这些栏位解读。

客户端已知目标值时，可在 `tune_handwriting` 中同时传 `changes={"perturb_theta_sigma":0.07}` 和 `readback_variation=["perturb_theta_sigma"]`。成功回执的 `effective_changes` 给出写入前后的有效值，用于直接核对本次写入，省去事后再读一次。最多点名本次提交的两个 `variation` 控件。提交 `null` 时读回继承值，有效值相同的键会省略。若要根据旧值决定改多少，仍应先用 `describe_controls` 读取该稿当前版本的值。

同页复盘在有可比样本时给出 `adjacent_row_check` 和 `illustration_ink_check`。复用其 `preview_arguments`，或逐项调用 `separate_preview_arguments`，在原图尺度看邻行字宽和图线附近的正文。`evidence.adjacent_rows` 分别记录两行的横纵伸缩比和照片投影前的垂直缩放，能区分字被拉宽和整行等比放大，`evidence.illustration_contrast` 记录采样区相对底纸的亮度下降及像素数。同一回执的 `ink_footprint_width_px` 用新增墨迹的面积与周长估算有效宽度，单位为原图像素。标签结构和节点交点都会影响数值，仍需看同倍率裁图中的具体字干、框线和箭杆。

如果字像贴在照片上，先分清是墨迹边缘过锐，还是纸面光照、阴影或墨色对比造成的观感。例如，纸面右侧有阴影，但用户认为笔画已经合适，就保留原样。如果用户明确指出笔画边缘过锐，或原尺寸成品裁图中的笔画边缘确实比附近可比的实拍印字或横线更锐，可以小幅柔化试一版。比如用户说“只改第一行，第二行保留”，用 `preview_handwriting(view=layout)` 找到第一行对应的字，再用 `adjust_glyphs` 的 `softness` 只调这些字。只有用户要调整整份稿子时，才用 `tune_handwriting` 的 `ink_softness`。用户要求保留墨迹时，直接沿用原版。

需要核对时，照片整页复盘的 `photo_appearance.preview_arguments` 可直接交给 `preview_handwriting`。有页内文字基线样本时，会返回字迹附近的原尺寸底纸和成品裁图，也可以自己圈选。试调后在新版本沿用原选区，用 `compare_revision` 指向旧版本，对照底纸、改前和改后三张实际裁图：底纸用来看原有阴影和印记，两张成品用来看细笔是否糊掉、对比度是否下降。如果用户点名第二行要保留，也对照第二行的改前和改后。效果变差或拿不准就保留原版。只有文字回执时，把用户观察到的情况说清楚，例如“你觉得边缘已经合适”；还需要目视判断时，请用户看裁图。字号与可写空间是否相称可另查 `layout` 或 `typography` 组。正文的柔化和粗细以投影前纸面像素为单位，透明度用百分比；只改墨迹组参数会保留已有的单字移位和透视调整。更换字体、字号或参考线后，应在新版本重新检查选区。

需要保留手动移字时，在 `tune_handwriting` 顶层传入 `preserve_local_adjustments=true`。例如，稿件中仍有字形调整时，更改 `variation.perturb_theta_sigma` 会返回一个受影响的节号，稿件停留在原版本。只更改墨迹或相机元数据仍可保存。被拒绝后应保持 `true`。只有用户明确同意新布局不再应用这些手动调整时，才可传 `false`；旧版仍可回看。

例如，先前已确认行距 56、左边距 67，后来要求恢复导入时的参考线并保留这两个数值。在同一次调用中传 `paper_guides=[]` 和 `changes={"line_spacing":56,"left_margin":67}`；想让文字重新跟随底纸时，省略相应数值。如果之前摆好的字也必须留在原位，再传 `preserve_local_adjustments=true`。补回行距和边距仍会触发重排；若保护生效，整次请求停在原版本。

`tune_handwriting(font_path=…)` 会把本机 TTF/OTF 随稿保存。可用返回的字体标识在同一稿内切回该字体。墨迹组的 `transparent_background` 控制原尺寸 PNG 预览和 ZIP，PDF 保留纸张。透明稿复盘会把墨迹放回底纸，方便判断实际可读性。

### 比较两版，找回当时的依据

先对要看的两个版本分别调用 `preview_handwriting(view="review", revision=…)`，记下返回的 `review_id`。用户明确表达偏好后，用 `annotate_review(draft_id, review_id, origin="user_quote", text=…)` 保存原话。模型自己的观察使用 `model_observation`。

续稿时，`read_section(draft_id=…, view="trajectory", section=2, feedback_origin="user_quote")` 只返回归在第 2 节的用户原话，每条带有关联版本和 `review_id`。结果按关联稿件版本从高到低排列；事后补在旧版上的评语仍归旧版。省略 `section` 可查全稿，省略 `feedback_origin` 可查所有来源。按节筛选时只含明确归在该节的事件，全稿调参记录需在全稿轨迹中查看。每页默认 12 条、最多 50 条匹配事件，有下一页时，用 `read_section(draft_id=…, view="trajectory", cursor=next_cursor)` 续读。游标沿用首页的版本、筛选条件和当时已有的复盘、评语；遍历期间新增的记录可在新查询中查看。旧客户端仍可按 `next_offset` 跳页，并发补评时偏移可能变化。

例如，比较第 1 节第 1 页的 v3 与 v4：

```json
{"draft_id":"…","view":"review","section":1,"page":1,"revision":4,"compare_revision":3}
```

该调用读取两版各自最近归档的该页复盘，返回测量、所引用的评语及其间全稿的编辑动作。差值为 v4 减 v3。先确认正文仍然可见，再结合每个区域的支持样本数解释偏差。全局墨色设置相同只说明参数一致，局部精修及肉眼观感还要另查。可用 `offset/limit` 翻阅编辑动作。某版缺复盘时，先查看所缺版本；算法不同、页面内容改变或尺寸不同时仅列两侧证据，保留比较限制。

如果同一版本、同一页有多张检查单，且要以用户看过或点评过的那张为准，在上述调用中加上 `"before_review_id":"原检查单号"`。原单必须属于同一稿件、`compare_revision`、节和页；不匹配会报错，不会改用别的单。新版仍取该位置最近归档的检查单。

精确复查用 `read_section(view="review",draft_id=…,review_id=…)`，跨会话可用。`before_review_id` 只选择保存的测量和评语，不还原图片，也不能和 `region` 一起用。按版本取 `view="image"` 或局部裁图时，输出按当时的运行环境生成，不能仅凭版本号认定与原单像素相同。像素摘要用于核对重渲染结果，系统不为每次复盘归档整页图片。

使用 Windows 上的 Python 客户端脚本时，若只有终端显示的中文乱码，可以将该客户端的标准输出和终端设为 UTF-8（例如向 Python 进程传入 `PYTHONIOENCODING=utf-8`）。

### 原照中的墨色与焦点

原纸按 `paper_mode=photo` 导入后，已追踪的纸线或用户指定的参考线会建立纸面到照片的坐标映射。在具备这项映射的稿件上，`describe_controls(group=ink)` 提供两个仅处理新增墨迹的选项。文字、公式、表格、流程图和已描线的位图轮廓共用这层墨。两项设置可单独放入 `tune_handwriting` 的 `changes`，可传 `null` 恢复原值。调整后按同一页、同一选区复查；保留足够清楚的笔迹。带透视映射、且有可比纸面线索的整页复查会给出 `photo_ink_adjustment`。其中的提醒不是对缺陷的判定；已协调时不用调。没有映射的 `stored_canvas` 或 `unverified` 不能使用这两项。如果确实需要且有清楚的纸线，可提供 `paper_guides` 后再核对排版。交付时整张 PNG 连纸柔化则仍用 `export_blur_gradient`。

- `photo_ink_light` 取 0–100。数值越大，非零墨色通道越多地随脚下的纸色相乘。纯黑墨的色值仍为零。用邻近的实际纸纹、印迹和新增笔迹比较冷暖与反差，单凭该区变暗无法判定曝光。若边缘过硬，可分别试局部透明度或焦点。
- `photo_ink_focus` 的 `from`、`to` 各给 `x`、`y`（整张原照的 0–1 坐标）和 `sigma_px`（0–2 个原照像素）。沿两点之间逐渐变焦，外侧维持对应端点的值。用原尺寸裁图判定远近清晰度，清晰端可保留 0。柔化发生在透视投影之后，纸面照片保持原样，PDF 与可见 PNG 共用同一处理。

## 普通作业的经验检索与总结

普通作业可直接用题目原话查询，例如 `search_homework_experience({"query":"保留旧教材的分数命令，计算行要排成上下分数"})`。SQLite FTS5 对每条经验的适用条件、动作、理由按 BM25 排序，三栏权重依次是 4、2、1。连续汉字按相邻双字切分，拉丁字母和数字按词处理。不同词元可以分别命中。题面中明确排除的内容也可能在字面上匹配，采用前须读返回的 `scope`。全文查询接受最多 1200 个字符，每页最多 20 条，可用 `next_offset` 翻页。

原有 `search_homework_experience({"tags":["homework","table","formula"]})` 仍按标签检索；规则的所有必要标签都要被查询覆盖。也可以同时传 `query` 和非空 `tags`，先限定标签范围，再按全文相关性排序。一般作业以 `style.homework=true` 保存后，`experience_search` 会提示宿主使用原话及可选标签。上传底纸采用清晰笔记或艺术排版时，客户端可直接交付；这两条流程省去常规的经验检索和导出复盘提示。两种检索都只展示已验证且有效的经验，返回来源检查单。未命中时可查看 `available_tags`。

修订已有作业时，先用 `preview_handwriting(view="review", revision=修前版, section=节, page=页)` 查看原版受影响的位置，保存 `review_id`。改后核对同处，必要时带 `compare_revision` 和同一 `region` 对照。若交付时才补看旧版，在结论里注明事后复核。提交候选时尽量沿用建稿主题词，只选检索该做法所必需的标签，把具体条件写进 `scope`。

普通作业导出后，`experience_reflection` 附上 `export_id` 和最多八个已检查页面的引用。如果同一页在之前的版本也有原生检查单，`earlier_reference` 会指向最近的已检查旧版。更多页面可通过 `read_section(view="review")` 查回。

需要记录经验是否真的用在交付版时，可以在 `export_handwriting` 传可选的 `applied_experience_ids`（最多 16 个）。只填宿主已经按适用条件采用的经验，搜到但没用过的不填，也不必为这个字段额外检索。省略表示「未报告」；传 `[]` 表示「明确没用」。发布成功后，`experience_application` 回执说明实际保存的 ID（`basis="host_report"`）和忽略的项数。 文本回执同步给出已记录的 ID 和忽略项数，也显示明确未采用或声明未入档的情况。重复、未生效、已撤回或未知的 ID 不保存；全部无效或超出上限时不写采用记录，仍正常导出。记录按 `export_id` 关联到确切稿件和版本；它不改成稿、经验状态或检索排序，也不能证明经验带来了收益。

已知经验 ID 时，`read_homework_experience` 的 `applications` 返回 `basis="host_report"`、声明采用这条经验的已发布导出数 `reported_exports`，以及最近最多 20 次的 `items`（`export_id`、`draft_id`、`revision` 和分页用的 `seq`）。同一导出重复填同一 ID 只计一次；同一版本的两次导出分别计数。把这一页的 `applications.next_after` 传给 `applications_after` 可看更早的交付，原有 `after` 仍只翻验证记录 `cases`。退役不会擦掉历史声明；零条声明不等于从来没用。只有按 ID 审计时能看到这项统计，不进入检索结果或排序。

- **一条经验写一个可单独验证的动作。** 宿主填写适用标签 `tags`、具体条件 `scope`、动作 `action`、结合页面观察写出的理由 `reason`、该条自己的检查单 `reviews`。同一道题若有两个独立问题，可拆成两条，分别验证、检索和退役。拆分粒度由宿主判断。每次调用可传 0–16 条。同标签、条件和动作的重复提案复用原 ID。
- **有修前、修后检查单时，在最终答复前提交复盘决定。** 调用 `record_homework_experience`，逐条引用本次导出和交付版检查单，可附同稿旧版。只有本题的数值或笔误可传 `rules=[]`。干净完成的作业也可以直接交付。工具返回每条的 ID 和状态；宿主可以向用户简述刚记录的做法及其待验证状态。
- **下次用新作业的原话或主题直接搜条目。** 持有 ID 时可用 `read_homework_experience` 审计来源及逐次验证。不同会话共享同一个 Panache 数据目录时可见同一经验库。
- **普通交付后可顺手验证。** 确认版 PDF 或 ZIP 发布后，回执可附一个 `experience_validation`。它按已复查章节的具体主题选择一条待验证经验，引用同一导出、同版整页检查单和已有的修前证据。回执只给候选 ID 和可补的证据类型，宿主按原样交付，再决定是否用 `read_homework_experience` 查看候选。没有对应主题、已有可用整页检查不足，或输出设置与检查单的像素不符时，照常交付。
- **以已经观察到的作业结果验证。** 正例需要在自然完成的修订中看到同一做法解决了问题，边界例需要看到相关且原本正确或不满足条件的内容得以保留。可用上述回执填写 `validate_homework_experience` 的交付与检查单字段，再给出 `kind`、`passed` 和具体观察。不合适或证据不足直接跳过，作业保持交付时的版本。
- **生效条件沿用原有门禁。** 独立正例和边界例都通过才可按 BM25 或标签检索，失败或主动撤回会从普通检索撤下。宿主负责观察结论，存储层核验证据身份。保留原检查记录的连接可检索已生效经验，导出时只报告交付情况。

## 多轮手写实验

用户要求比较稿件、试验改法或改进下一轮策略时，宿主模型负责读图、提出假设、判断并说明理由。Panache 使用现有工具生成和审阅稿件，在本机的稿件数据库中保存任务。其他提供方也可按同一 MCP 契约提交决策。

实验 RSI 工具默认隐藏。需要跑多轮策略实验时，启动 MCP 前设置 `PANACHE_MCP_RSI=1`；其他值不启用。普通稿件和经验库不受影响，关闭也不会删除已存实验记录。

1. 用 `save_section` 准备初稿。`read_rsi_policy({})` 列出策略版本，初始版本为 `pilot-v1`。用 `start_rsi_task` 提交稿号、起始版本、目标、策略 ID 和实际的 `decision_provider`。任务固定使用当时的规则。
2. 用 `advance_rsi_task` 传当前 `expected_step`（初始为 0）。`request_evidence` 写明要消除的疑问。用 `preview_handwriting` 传同一 `rsi_task_id` 和明确的稿件版本，查看图像、布局或局部裁剪并取得 `evidence_id`。整页检查也可直接引用同稿同版已有的 `review_id`，其首次入档时间见 `filed_at_revision`。任务预览单据只在本任务有效，每个任务最多 64 份。设置 `PANACHE_MCP_PRESERVE_REVIEWS=1` 的连接可以查旧单、引用旧单，或省略 `rsi_task_id` 临时看图。
3. `revise` 引用同版的 `review_ids`、理由、预期变化和一个编辑工具。调用该工具时在 `rsi_decision_id` 传回 `decisions` 末项的 `decision_id`，并使用该稿的当前版本。该工具写入新版本时，同一笔事务会把新版登记为候选。如果回执显示设置已相同且版本号未变，可以沿用当前候选继续审阅。
4. 从 `candidate_revisions` 中选择满足目标的一版，以 `select` 提交其检查证据和取舍。将选稿回执里的 `export_arguments` 传给 `export_handwriting`，可另加所需格式。传入 `rsi_task_id` 时，服务核对稿号和任务选中的版本，省略 `revision` 就用选定版。无选稿或版本不一致的请求会在生成文件前拒绝；普通导出仍可省略任务号。目标无法满足时用 `stop` 记录未解问题。最后一个决策名额留给选择或停止。重连后用 `read_rsi_task` 和保存的任务 ID 读取选稿导出参数、决策及预览摘要，或用 `read_section(view=review)` 查整页单据。局部裁剪可按原参数重绘；将返回图片的 Base64 字符串做 SHA-256，即可与当时的图片摘要核对。
5. 用 `read_rsi_task` 的 `deliveries` 区分选稿与交付：按发布顺序列出该任务成功发布的导出 ID、版本和格式。`pixel_matched` 表示每一页的渲染像素都与同版整页检查单匹配；ZIP 启用柔化时核对的是柔化前像素，不代表成稿质量。
6. 用 `publish_rsi_policy` 引用父策略和已结束、有证据的源任务，写明新版规则与预算。用 `validate_rsi_policy` 提交已结束且引用证据的 `task_ids`。每组内稿号和案例都不能重复，本版及祖先策略的源稿和相同起始案例也不能用于验证。`conclusion` 是宿主判断；`observed` 是验证时的服务端统计，每个任务只计一次交付，`pixel_matched_deliveries` 只要求有一次导出与检查单匹配。完整报告也会列出首次发布就匹配的任务数 `first_pixel_matched_deliveries`、已发布文件总数 `published_exports` 和发布多个文件的任务数 `tasks_with_multiple_published_exports`。未发布的文件不计入；同一任务同时导出 PDF 和 ZIP 也算多个文件，不能据此判断是否返工。历史报告不补写。像素匹配不能替代按题意核对首份成稿。
7. 与父策略做 A/B 时，为每个留出案例创建两份独立稿件，显式使用相同的 `style.seed`（默认随机），再把父策略的任务作为 `baseline_task_ids` 提交。任务启动时将该版的样式、调参值、纸张布局及按节号排列的原文做规范 JSON 的 SHA-256，保存为 `case_fingerprint`；稿号、标题、版本号和日期不参与。`paired_comparison` 仅比较两组共有的起始案例，`delta` 为新版减父版；`paired_case_count` 中有 `isolated_draft_pairs` 对独立稿、`shared_draft_pairs` 对同稿。无指纹的旧任务只能按稿号与同样无指纹的旧任务配对。
8. `read_rsi_policy({})` 的 `policy_summaries` 列出验证次数；`latest_summary` 仅含 `tasks`、`delivered`、`pixel_matched_deliveries`、`mean_steps` 和 `has_paired_comparison`。尚无验证或最近报告没有 `observed` 时为 `null`。传入 `policy_id` 可读含 `observed` 和可选 `paired_comparison` 的完整报告。

需要验收指引时，调用 `read_rsi_policy({"policy_id":"pilot-v1","include_evidence_guide":true})`，并记录响应的 `evidence_guide.version`。回放时传入 `evidence_guide_version` 可读取同一版。按任务选择 `checks` 中的项目，例如按 `formula_rendering` 从原尺寸成稿读回分式，按 `mixed_content_projection` 对照图表两端与附近纸纹，按 `focus_and_contrast` 检查不同区域的纸色和笔迹。将调用参数补上实际稿号、候选版本和节页，裁区按 `region_from` 取得。[实拍作业指引](evidence-guide-v2.json) · [首版指引](evidence-guide-v1.json)

### 连续书写节奏

在断行后的连续汉字中，基线和字距缓慢起伏，逐字行距扰动会相应减弱。遇到标点、其他文字或换行后重新起笔。建稿时传 `style.writing_rhythm=70`，或用 `tune_handwriting` 传 `changes={"writing_rhythm":70}`。取值为 0 到 100 的整数，默认为 0（关闭）。传 `null` 恢复建稿时的设置。可用 `describe_controls(group="variation", draft_id=...)` 查看当前值。沿用原有换行，跳过方格纸、等宽排版和结构化公式。保持种子和排版参数一致可复现。

### 光学字距

根据相邻字形每行实际墨迹的边缘和留白调整中文、标点和中英文交界处的间隔。在建稿时传 `style.optical_spacing=70`，或用 `tune_handwriting` 传 `changes={"optical_spacing":70}`。取值为 0 到 100 的整数，默认为 0（关闭）。传 `null` 恢复建稿时的设置。可用 `describe_controls(group="layout", draft_id=...)` 查看当前值。沿用原有换行，跳过方格纸、等宽排版和结构化公式。

## 验证

构建后可用官方 Python MCP 客户端跑一次 stdio 端到端测试。`--out` 可选，用于保留诗稿的预览和 PDF；`--rsi` 另验开启模式。先构建并指定 Markdown worker，避免服务在初始化前退出。

```sh
uv run --script crates/panache-mcp/tests/smoke.py target/release/panache-mcp --out output/pdf
```

验证 WriterStudio 的跨节分页、单页回放、笔宽补偿、附件和导出限制。

```sh
uv run --script crates/panache-mcp/tests/writerstudio_export.py target/release/panache-mcp
```

用同一张实验记录表核对手绘开关、历史版本和 ZIP 原图。可加 `--baseline <旧版可执行文件>` 对比默认输出。

```sh
uv run --script crates/panache-mcp/tests/hand_drawn_tables.py target/release/panache-mcp --output output/tables
```

可单独验证 PDF、Word 导入、部分导入确认和手写导出。

```sh
PANACHE_MARKDOWN_WORKER="$PWD/app/web/prepare-text-worker.js" PANACHE_FONT_DIR="$PWD/assets/font_assets" \
  uv run --script crates/panache-mcp/tests/document_import.py target/release/panache-mcp
```

导入后的整节编辑、局部替换、跨会话回查及历史预览可用 `tests/document_edit.py` 验证，使用同样的 worker 和字体环境变量。

TeX 扩展包回归需要 Poppler 的 `pdfimages`。脚本通过 stdio 验证包选择、续写与重连，并对照预览、PDF 和 ZIP 页面像素。可另传 `--baseline` 和 `--baseline-worker` 指定升级前的可执行文件和 Worker，验证旧稿。

```sh
uv run --script crates/panache-mcp/tests/tex_packages.py target/release/panache-mcp --out output/tex
```

用独立的 stdio 会话验证经验候选的交付回执、跨会话检索和撤下。先用 `python3 scripts/build-text-worker.py` 构建 Markdown worker，再运行：

```sh
PANACHE_MARKDOWN_WORKER="$PWD/app/web/prepare-text-worker.js" PANACHE_FONT_DIR="$PWD/assets/font_assets" \
  uv run --script crates/panache-mcp/tests/experience_visibility.py target/release/panache-mcp
```

局部复查盲评使用合成页面。构建后运行以下命令，在新的输出目录中生成两组顺序配平的图片与任务，以及单独保存的答案和逐例统计。给评审者各发一组，待其回答后再打开 `private/key.json`。脚本另外核对源图像素。调用数和字节数只统计取复盘结果的开销，选区已提供。

```sh
uv run --script crates/panache-mcp/tests/local_review_experiment.py target/release/panache-mcp --out output/local-review-pilot
```

内置字体同名替换后，检查单编号仍能锁定原测量记录。可用独立的 stdio 测试复现：

```sh
uv run --script crates/panache-mcp/tests/review_pin.py target/release/panache-mcp app/web/prepare-text-worker.js
```
