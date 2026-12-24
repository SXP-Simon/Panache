# TeX 扩展包

一个扩展包可以给公式添加课程简写、带条件的箭头或手写方框。包以 UTF-8 JSON 分发。作者可以用同一组示例检查公式预览与交给 Rust 的手写结构文本。

## 在工作台使用

1. 在工作台工具栏选择「TeX 扩展包」，或在「整理文本」中选择「管理 TeX 扩展包」。
2. 在「扩展包库」按包名、ID 或命令搜索，用开关启用或禁用包。十个内置包全部默认启用，涵盖化学反应箭头、边框与堆叠、概率统计、线性代数、微积分与物理、离散数学与逻辑、工程单位、热化学与电化学、电路与信号处理、量子与张量记号。要调整内置规则，可选「基于此创建副本」，为副本填写新的 ID。
3. 用「导入 JSON 文件」打开 `.panache-tex.json`，也可选「粘贴 JSON 导入」。有效的自定义包导入后会启用，再次导入同 ID 的自定义包会更新定义。包卡片上的「导出」保存单包，「导出自定义包」保存自定义包供他人导入。
4. 在包卡片选「在演练场试用」，或在「演练场」输入片段，例如 `$U(s) \sigarrow{G(s)} Y(s)$`。对照「公式预览」「手写引擎输出」、转换与回退计数。在「创建与编辑」修改规则时，可用「试跑草稿」并切换「叠加编辑中的草稿」。确认后选「保存并启用」。从提供插入操作的入口选「插入到编辑器」，插入的是输入片段，可继续编辑。
5. 分享正文时一并提供使用的包。工作区持久化的草稿在 `texPackages` 中记录有序的 `enabledIds` 和当时启用的完整 `packages`。传递完整草稿数据时保留该字段；恢复时会补入本地缺少的自定义包，已有同 ID 的包沿用本地定义。如果只分享正文，可同时发送导出的包文件，让接收者导入并启用同一版本。

## 编写包文件

下面是一个可以导入的单包。从仓库的 `examples/tex-packages/` 编写时，VS Code 或 JetBrains 可通过相对路径读取 Schema，为字段和枚举提供补全。放在其他目录时相应调整 `$schema`。[JSON Schema](schemas/panache-tex-package.schema.json)

```json
{
  "$schema": "../../docs/schemas/panache-tex-package.schema.json",
  "schemaVersion": 1,
  "id": "community.rates",
  "name": "变化率",
  "version": "1.0.0",
  "macros": [
    {"command": "\\per", "args": 2, "optionalArgDefault": "t", "template": "\\frac{#2}{#1}"}
  ],
  "examples": [
    {"input": "\\per{x}", "note": "默认分母为 t"},
    {"input": "\\per[V]{Q}", "note": "显式指定分母 V"}
  ]
}
```

根节点也可以是 `{"packages": [...]}` 或直接是数组。`packages` 中按定义顺序注册。对象形式的集合可在根节点附上 `$schema`。包需要 `id` 和去除首尾空白后非空的 `name`，省略 `schemaVersion` 时按 1 读取。`version` 是作者的版本字符串，默认 `1.0.0`。`description`、`author`、`tags` 用于说明与分类。`capabilities` 是引擎识别的能力名称列表，例如 `mhchem-reaction-arrows`。`builtIn` 和 `defaultEnabled` 表示内置身份与默认状态，界面会将导入的包安装为自定义包。

`macros`、`drawings`、`transforms` 和 `examples` 默认都是空数组。宏与绘图均可附 `description` 和调用示例 `example`。包级 `examples` 的每项包含不带数学定界符的 `input`，可附 `note` 和预期结果 `expected`。

### 宏和参数

命令名由英文字母组成，导入时会补齐开头的反斜杠。JSON 字符串里反斜杠写作 `\\`。`args` 是 0 到 9 的整数；`template` 中的 `#1` 到 `#9` 分别引用对应参数。设置 `optionalArgDefault` 后，方括号参数占用 `#1`，第一个必填参数从 `#2` 起算，即使默认值是 `""` 也需要 `args >= 1`。上例中 `\per{x}` 展开为 `\frac{x}{t}`，`\per[V]{Q}` 展开为 `\frac{Q}{V}`。必填参数用配对的花括号，可包含嵌套分组。对于未被用户覆写的内置算子、分布、微分与复杂度宏（如 `\expect`、`\Var`、`\Cov`、`\Prob`、`\Normal`、`\tr`、`\rank`、`\diag`、`\proj`、`\dd`、`\Res`、`\bigO`、`\sinc` 等），引擎额外接受标准函数调用、下标/幂次与前缀操作数写法（例如 `\Var(X + Y)`、`\expect_{P}[X \mid Y]`、`\dd x`、`\dd[3]{r}`）；未闭合、空括号或参数不足时仍回退为原文。

展开和宏循环检测会跳过 `\text`、`\textrm`、`\textbf`、`\textit`、`\texttt`、`\textsf`、`\textnormal`、`\textup`、`\textmd`、`\textsl`、`\textsc`、`\emph`、`\mbox`、`\hbox`、`\begin`、`\end` 后的花括号参数，以及 `\verb`/`\verb*` 后的同行定界符字面量（非空白、非 ASCII 字母、非花括号且为 BMP 范围内非代理项定界符；非标准的 `\verb{...}` 仍按花括号参数跳过）。`\begin` 和 `\end` 保护的是环境名。`\ce` 的参数默认也受保护，启用 `mhchem-reaction-arrows` 后可以展开其中的命令。

### 手写绘制与预览

`drawings` 用 `primitive` 选择绘制方式。模板中的主体和标签先替换参数，再转换为手写内容。下表右列是 Rust 读取的结构文本。

| 原语 | 字段与约束 | 输出示例 |
| --- | --- | --- |
| `arrow` | `arrowKind` 指定方向，`aboveTemplate`、`belowTemplate` 分别标上、下条件，两者均可省略 | `⟦ arrow: <=> ; above=Δ ; below=H₂O ⟧` |
| `box` | `bodyTemplate` 为非空主体，`boxStyle` 可选 `solid`（默认）、`dashed` 或 `double` | `⟦ box[double]: x ⟧` |
| `stack` | `bodyTemplate` 为非空主体，`aboveTemplate`、`belowTemplate` 至少一项非空 | `⟦ stack: A ; above=n ; below=i ⟧` |

箭头支持 `->`、`<-`、`<->`、`<=>`、`rev<=>`、`=>`、`<=`、`<==>`、`|->`、`hook->`、`<-hook`、`==`。也可将 `arrowKind` 写为 `#1`，每次调用替换后必须得到上述值之一。方框的实线形式为 `⟦ box: x ⟧`，Rust 也接受 `box[solid]`。嵌套绘制和带分号、等号、引号或首尾空白的字段由转换器按需编码为 JSON 字符串。例如内层方框可写成 `⟦ box[double]: "⟦ box: x ⟧" ⟧`。

`previewTemplate` 接收同一组参数，填写 `flutter_math_fork` 能解析的 LaTeX。例如方框用 `\boxed{#1}`，带上标注的箭头可用 `\overset{#1}{\rightarrow}`。动态箭头模板中的 `\rightarrow` 会按实际方向替换。省略或留空时，预览根据原语推导箭头、方框或上下标注；预览中的标准方框可以对应纸面上的虚线或双线。把 Rust 结构输出放在预期结果中，把公式 LaTeX 放在预览模板中。

### 执行顺序、诊断与预算

1. 启用的包依次注册。单包的宏与绘图共享命令名，重复定义是错误。跨包同名时后注册的规则生效，并给出 `command_conflict` 警告。校验器检查宏模板及可选默认值中的依赖，合并后成环会整包拒绝，保留先前定义。
2. 每条公式先按包顺序和包内数组顺序运行 `transforms`，后一条看到前一条的结果。每项需要 `name`、Dart `RegExp` 的 `pattern` 和 `replacement`。`$0` 表示整个匹配，`$1` 至 `$9` 表示捕获组，缺失组替换为空字符串。例如 `(X)(Y)` 配合 `$2$1` 可把 `XY` 转为 `YX`。变换处理整条公式，包括受宏展开保护的文本参数。
3. 转换器递归展开宏与绘图，再进入公式预览或手写转换。正则模式最多 256 个 UTF-16 单元；每条公式的正则匹配与命令展开合计最多 128 次，展开深度最多 16，输入及展开文本最多 16,384 个 UTF-16 单元。单个绘图的协议字段合计最多 16,000 个 UTF-16 单元。字段不接受控制字符。超出预算、缺少参数或无法转换时，当前公式回退为原文。

包 ID 须匹配 `^[a-z0-9][a-z0-9._-]{0,63}$`。自定义包导入时保留以下十个 ID：`panache.mhchem-arrows`、`panache.boxed`、`panache.probability`、`panache.linear-algebra`、`panache.calculus-physics`、`panache.logic-sets`、`panache.siunitx-extra`、`panache.thermochem`、`panache.ee-signals`、`panache.quantum-dirac`。宏或绘图模板中的占位符须为单个数字，且在 `#1..#args` 内；`#0`、`#10` 或引用未声明参数均为错误。

### 本地校验

在仓库根目录运行，工具仅使用 Python 3 标准库。传入文件时逐个按参数顺序处理，传入目录时递归按路径排序读取 `*.panache-tex.json`。可把依赖包放在前面，一次检查多个包的组合。

```bash
python scripts/validate-tex-package.py examples/tex-packages
python scripts/validate-tex-package.py --strict --json base.json course.panache-tex.json
```

`--json` 输出诊断数组，成功且无警告时为 `[]`。诊断提供文件、级别、代码和消息，包级诊断还包含从零开始的条目索引及可用的包 ID、命令名。发现错误返回 1，仅有警告默认返回 0；`--strict` 使警告也返回 1。维护内置包定义时可用 `--allow-builtin` 放行保留 ID。

提交社区示例前，在 `app/` 运行 `flutter test test/tex_packages_examples_test.dart`。该测试会读取示例目录，对每条 `input` 单独加载所属包，检查手写转换与预览解析。实际墨迹可在工作台生成预览检查。

## 社区示例

| 扩展包 | 可直接试用的公式 |
| --- | --- |
| [有机化学](../examples/tex-packages/organic-chemistry.panache-tex.json) | `A \catarrow[\Delta]{\mathrm{Pd}} B`，试用带可选下条件的催化箭头 |
| [量子力学](../examples/tex-packages/quantum-mechanics.panache-tex.json) | `\mel{m}{V}{n}`，书写狄拉克矩阵元 |
| [控制理论与信号处理](../examples/tex-packages/control-theory.panache-tex.json) | `U(s) \sigarrow{G(s)} Y(s)`，绘制带传递函数的信号流箭头 |
