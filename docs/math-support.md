# 数学转写与验证

Flutter 使用 `flutter_math_fork` 的语法树把受支持的 LaTeX 转为手写结构文本，
Rust 引擎负责分式、根式、上下标、重音、二维手写表格和纸张布局。界面的公式预览与最终手写图片
经过不同的渲染路径，因此转写测试和真实引擎测试需要同时运行。

## 语义边界

正文中，`a/b` 和 `(a+b)/(2c)` 是上下分式。斜线任意一侧有普通空格时保留行内写法，例如 `mol / L`；无括号的中文/CJK 斜线词组与中文单位（例如 `输入/输出`、`12元/kg`）同样保持行内 `/`；需要中文上下分式时请用 `(路程)/(时间)` 或 `\frac{\text{路程}}{\text{时间}}`。整理 LaTeX 时可用 `\frac{a}{b}` 明确指定分式。紧邻斜线的显式分式保留整个操作数，例如 `a/\frac{b}{c}` 表示 a 除以整个 b/c。连续多个除法建议用括号或嵌套的 `\frac` 写明层级。
正文中，`a/b` 和 `(a+b)/(2c)` 是上下分式。紧凑斜线两侧对称支持函数调用（如 `P(AB)/P(B)`、`f(x)/g(x)`）、括号基底后缀（如 `(x+1)²/2`、`1/(z+w)̄`、`(M)/(n+1)!`）、组合重音与导数撇号（如 `1/x̄`、`y′/y`、`f′′(x)/f′(x)`）、数值或单字母阶乘（如 `xⁿ/n!`、`1/2!`）及偏导与分析符号（如 `∂y/∂x`、`∂²u/∂x²`、`1/℘(z)`、`1/∞`）；系数与中文前缀（如 `2(x+1)/3`、`求(x+1)/2`）、相邻独立分式（如 `(1)/(2)(3)/(4)`）、普通英文词后的 `!`（如 `yes/no!`）及 `!=` 保持原有边界。斜线任意一侧有普通空格时保留行内写法，例如 `mol / L`。整理 LaTeX 时可用 `\frac{a}{b}` 明确指定分式。紧邻斜线的显式分式保留整个操作数，例如 `a/\frac{b}{c}` 表示 a 除以整个 b/c。连续多个除法建议用括号或嵌套的 `\frac` 写明层级。

- 转写保留分组、积分与求和上下限、矩阵行列、向量重音和离子电荷。
- 直立元素符号与标签不额外添加括号；表达式的必要分组仍保留。
- Unicode 没有对应字形的上下标使用显式 `^(...)` / `_(...)` 结构交给引擎排版。
- 手写引擎优先使用所选字体并按其 Unicode `cmap` 判定覆盖范围（当混入的 MacRoman 等非 Unicode 编码记录存在映射冲突或为非 Format 0/6 子表时剔除非 Unicode 记录，避免未覆盖字符被误映射到错误字形，同时保持无冲突字体原始字节不变）；缺字时按需使用随包备用字体，界面字体不覆盖纸张字体。
- 黑板粗体大写使用可显示的 Unicode 字形，必要时由内部 AMS 子集补字；无对应字形的小写与数字样式保留源文。
- 哥特体（`\mathfrak`、`\frak`、`yfonts` `\textfrak`）支持全部 52 个大小写 Unicode 哥特体字母（多字母标识后接上下标不额外加括号，标准排版断行时不拆开标识且不粘连相邻带脚标因子），主字体缺字时由内部 `PanacheMathFraktur.ttf`（KaTeX Fraktur，SIL OFL 1.1）按需补字（默认 `Fine29` 下缺字主字体与随包李国夫手写体的 `ℜ`/`ℑ` 仍沿用手绘笔迹）；含数字、空白、运算符或未转义 `%` 等内容时保留源文。
- 手写引擎优先使用所选字体；缺字时按需使用随包备用字体，界面字体不覆盖纸张字体。
- 全部 26 个黑板粗体大写（含 7 个 BMP 字母样符号 `ℂ ℍ ℕ ℙ ℚ ℝ ℤ` 与 19 个增补区 `U+1D538`–`U+1D550`，跳过 6 个未分配空洞）优先使用所选主字体，缺字时由内部 AMS 子集 `HandwritingMathSymbols.ttf` 补字；这些黑板字符本身不再触发外部大字体冷加载（若同页包含其他缺字字符仍按需回退），有效 `Fine28` 及更早精调草稿沿用保存时的回退字形；无对应字形的小写与数字样式保留源文。
- 公式内按实际墨迹宽度排字，上下标参考实际基底定位；复合结构作为整体换行与扰动，正文汉字仍保留原书写节奏。
- 公式内按实际墨迹宽度排字，上下标参考实际基底定位；导数撇号与下标同列叠放，撇号后的下标锚定到基底基线（如 `y₀′`、`y″₀`、`fₙ₊₁′(x)`、`f′_(0)^(2)`），复合结构作为整体换行与扰动，正文汉字仍保留原书写节奏。
- 未识别的命令、不能安全转换的结构和超出解析预算的公式保留原文。
  常用工程单位（含 `\m`、`\s`、`\celsius`、`\GHz`、`\uF`、`\kohm`、`\GPa` 等简写宏、显式 `+-`/`\pm` 不确定度及 `\qty{0.10}{mol/L}` 等有界斜线字面单位；不含括号不确定度 `\num{1.23(4)}` 与点号单位 `m.s^{-2}`）、部分 `mhchem` 反应式（含紧邻箭头的单/双条件与带空格的方括号配合物、有机单/双/三键 `-`/`=`/`#`、物种开头后接元素或括号的 `cis-`/`trans-`/`sec-`/`tert-` 前缀——手写渲染统一为正体——及中性自由基点 `^.`/`^{.}`；自由基离子如 `O2^.-` 与核素前置上下标暂留原文）、有限 CircuiTikZ 电路以及定向环路与高重积分（`\ointclockwise`/`\varointclockwise`、`\ointctrclockwise`/`\varointctrclockwise`、`\iiiint`、`\idotsint`）、扩展冒号定义与近似（`\coloneq`、`\eqcolon`、`\Coloneqq`/`\Coloneq`、`\Eqqcolon`/`\Eqcolon`、`\colonapprox`/`\Colonapprox`、`\colonsim`/`\Colonsim`；其中冒号定义按 `txfonts`/`newtxmath`/`unicode-math` 约定输出 `≔`/`≕`/`∷=`/`=∷`，覆盖 `flutter_math_fork` 的 `colonequals`/`mathtools` 映射，如需 `∹` 可继续使用 `\minuscolon`）、对应与冠等关系及态射/反对角省略号（`\corresponds`/`\wedgeq`、`\veeeq`、`\stareq`、`\eqdef`、`\origof`、`\imageof`、`\iddots`/`\adots`）有专门处理。任意 `siunitx` 选项和完整 TikZ/TeX 扩展仍不在支持范围。
- 普通矩阵和多行环境转为文本化结构，不保证复现 TeX 的所有对齐、字号和装饰效果。
- 带明确分隔线的独立 `array`、分布律转为可编辑表格结构，生成时按真实字形测量共同列宽及行基线，绘制二维手写单元格与分隔线。省略花括号的分数和外层 `boxed` 一并转写；过宽表格整体缩小、换页时不拆散单元格。表格结构标记与矩阵本来的方括号区分，生成时不绘制结构标记。
- 重复分隔线若被第三方解析器合并则保留整段源码，避免改变增广列等含义。Markdown 清洗本身不执行 LaTeX 转换。

## 选择数学符号笔形

在应用设置的「字体选择」中打开「数学符号笔形」。讲义、誊写作业可以沿用默认的「工整」，使用所选字体与引擎已有的补字、结构线。课堂速记、随手演算可以选「潦草」。两种写法共用主字体，潦草笔画取样它的笔宽、字高和倾斜。旋转、位置抖动和字号变化仍可独立设置，固定字体、字号与种子即可对照两种写法。

- 量词和关系式可用 `∃ξ∈(a,c)`、`∀x∉A` 对照。同一稿里的 ∃ 沿用同一笔路，三横向左，右侧相连。每次起笔、收笔的长短可有出入。∄ 另有一笔穿过右侧的否定斜线。
- 希腊字母可用 `γ ν υ`（下伸、尖底、圆底）、`θ ϑ`、`φ ϕ` 和 `ρ ϱ` 对读。`Α`、`Ρ` 等与拉丁字母同形的字沿用所选纸张字体的同形笔迹，原文仍保留希腊码位。`Σ`、`σ`、词尾 `ς` 和带上下限的求和 `∑` 分别排版。大写 Σ 的上横和下横之间有一次折返，连写几次时，腰部深浅和底横长度可有出入，两端各可带出一个很短的小钩。ξ 在上下两次折返之间留一处短腰，ζ 由上折直接落入下弧。积分在长干两端留小回钩。这几种字的起笔和尾笔可分别收放。求和号可以一笔圆折，也可以先写短顶横，再落下折。常用集合符、箭头、乘积、积分和算术运算也参与笔形选择。
- 用 `\kappa`、`\varkappa` 可分别写 κ 与 ϰ。工整模式下，李国夫手写体和缺字的纸张字体按小写字高补写，κ 的两臂与竖干相接，ϰ 在交点回环。局部字号不超过 24 px 时，ϰ 改用开口的短引笔与弯尾。其他字体已有的可见字形照常使用。
- 潦草积分、求和和手绘希腊字母沿每一笔轻微改变笔宽，具体变化随种子和字在稿中的位置决定。直接取自字体的希腊字母保留原有轮廓，在抗锯齿边缘轻微调整墨量。
- 观察连续笔迹时，可以在一行里重复写 `β π ω θ`。β 的上圈较紧，ω 的两瓣宽窄有别。π 可以从顶横折入右腿再补左腿，也可以先写两腿再补横。θ 可以绕完椭圆接着写中横，也可以提笔再写。上标、下标里的小 β 和 π 会多留一点空隙。
- 两种根号按根内文字的字体和局部字号取笔宽。选用独立拉丁字体或缩放拉丁字母时，根号也按根内实际使用的字体比例取样。工整写全根钩，上升后平着封顶。潦草从较低处向右下写出短脚，折回上升再转入顶线。短脚的深浅与伸出长度随每次落笔而变，同一字体也可写出较直或较倾斜的上升笔。笔尖从上升臂顺势转到顶线，中段可以平走或缓弯，末段可以稍稍回正。顶线覆盖根内末字，遇到根内上划线或嵌套根式时会按实际墨迹留出空隙。短根式的根指数向起笔靠拢。潦草根号的短脚、上升臂和顶线共用一条连续的笔宽变化曲线，量词里的横竖仍以圆头收住。潦草分式的长横独立落笔，起笔后渐稳，中段可以平过或走缓弧，收笔时可稍微回正。沿着这条横线，接触纸面的笔宽会轻微收放，两端都保留圆头。短分数线的起伏更小。每层仍用一条分数线，分子与分母各有留白。如果分子或分母本身就是一个分式，主分数线在内层两端多伸出一截，方便区分 `a/(b/c)` 与 `(a/b)/c`。

MCP 建稿可传 `save_section.style.math_writing_style="loose"`。改已有稿时传 `tune_handwriting.changes.math_writing_style="neat"` 或 `"loose"`。用 `describe_controls(group="typography", draft_id=…)` 可读当前有效值。该选择应用于整稿。正文和转写的公式共用字符的笔形，因此正文里的数学记号和代码里的 `+`、`=`、花括号也会随之变化。切换模式可能改变字框和换行，每种模式有独立的精调键。

要调整整稿轻重，在应用的「字迹滤镜」中使用「笔画粗细」。MCP 建稿时可同时传 `style.math_writing_style="neat"` 和 `style.ink_thickness=0.5`，改稿时把相同字段放在 `tune_handwriting.changes` 中。粗细可调 −2 到 +2 px，步进 0.1 px。默认 0 表示使用字体本身的笔重，正值加粗，负值减细。根号和正文一起调，单独切换笔形会沿用已有粗细。改稿时传 `changes.ink_thickness=null` 可恢复建稿值。用 `describe_controls(group="ink", draft_id=…)` 可查看生效值。

在仓库根目录可用同一份文本 worker 比较基线和候选的实际 ZIP 导出，用自拟公式检查整页墨迹、普通正文和旧稿回放。添加 `--output <目录>` 可保存两种模式的原尺寸透明 PNG。用 `--previous-loose <旧版 MCP>` 可用同一输入专门比较两版潦草笔形。

```bash
uv run --script crates/panache-mcp/tests/math_writing_samples.py /path/to/baseline-mcp /path/to/candidate-mcp app/web/prepare-text-worker.js
```

逐字验收可用 `crates/panache-mcp/tests/greek_writing_atlas.py <候选 MCP> <worker> <输出目录> --previous-loose <上版 MCP>` 导出大小写、变体、拉丁对照及匿名识读图。根号对照使用 `crates/panache-mcp/tests/radical_hand_samples.py <上版 MCP> <候选 MCP> <worker> <输出目录>`。课堂笔记对照用 `crates/panache-mcp/tests/greek_note_samples.py <上版 MCP> <候选 MCP> <worker> <输出目录>`，可生成整页、同字连写和匿名抄读图。以上脚本均可通过 `uv run --script` 启动，图中墨迹取自真实 ZIP 导出，字号和种子标在图上。

## 微积分与物理符号

输入 `\nabla`、`\partial`、`\hbar` 或对应的 ∇、∂、ℏ 可使用同一套手写笔画。∇ 先写下折再补顶横，∂ 从左上起笔，向右回转后绕出下圈，ℏ 在拱肩上方补一条斜横。分式和脚标采用所在位置的字号，潦草模式会按落笔位置调整笔势。有效旧精调键沿用保存时的字形。

可用 `$i\hbar\frac{\partial\psi}{\partial t}=-\frac{\hbar^2}{2m}\nabla^2\psi$` 比较两种笔形。运行 `uv run --script crates/panache-mcp/tests/calculus_samples.py <旧版 MCP> <新版 MCP> app/web/prepare-text-worker.js <输出目录>` 导出两版算式并复核旧稿。

曲面与定向环路积分（`∯` `∰` `∲` `∳`）、经典分析与集合论基数符号（`℘` `ℜ` `ℑ` `ℶ` `ℷ` `ℸ`）、几何直角与直角三角形（`∟` `⊿`）、线性逻辑/态射与厄米共轭符号（`⊶` `⊷` `⊸` `⊹`）以及斜向省略号（`⋰` `⋱`）在主字体缺字时（以及随包李国夫手写体与潦草模式）按主字体笔宽、轴线、字高和斜率补绘，其中补绘的 `∲` 箭头朝上置于左侧、`∳` 箭头朝上置于右侧；工整模式保留其他主字体已有的可见原生字形。有效旧版精调键（Fine28 及更早版本）沿用保存时的字形。

## 模拟数学笔压

在「字体选择」中打开「模拟数学笔压」，可用 `$\sqrt{a^2+b^2}$` 与 `$\int_0^\pi \sin x\,dx$` 对照。引擎沿每条手写轨迹按行程和转弯程度模拟中性笔/签字笔手感：落笔与转折微微加重，直行略微收轻，收笔末端柔和收细并伴随墨色轻提淡出，避免生硬尖刺。工整和潦草模式均可使用，默认关闭，细笔、短点和直接取自字体的轮廓保留原样。切换会改变部分字框，已有精调稿请沿用保存时的开关状态。

MCP 建稿传 `save_section.style.math_pen_dynamics=true`，改稿传 `tune_handwriting.changes.math_pen_dynamics=true`。在 `describe_controls(group="typography", draft_id=…)` 查看当前值。默认关闭，改稿传 `null` 可恢复建稿值。

## 集合记号的手写字形

正文与 LaTeX 转写得到相同字符时使用同一字形。引擎优先保留主字体的可见笔迹，缺字时按它的笔宽、字高和倾斜补绘。随包李国夫手写体对下列字符统一补绘。带有效 Fine2–Fine6 精调键的稿件沿用原字形与位置。

| 用途 | 字符 |
| --- | --- |
| 花括号、空集、补集、差集 | `{ } ∅ ∁ ∖` |
| 并交、大型运算、方形并交及双重并交 | `∪ ∩ ⋃ ⋂ ⊎ ⨄ ⊔ ⊓ ⨆ ⨅ ⋒ ⋓` |
| 属于与包含元素 | `∈ ∉ ∋ ∌` |
| 包含关系及否定、严格和双横变体 | `⊂ ⊃ ⊆ ⊇ ⊄ ⊅ ⊈ ⊉ ⊊ ⊋ ⫅ ⫆ ⫋ ⫌ ⋐ ⋑` |
| 方形包含关系 | `⊏ ⊐ ⊑ ⊒ ⋢ ⋣` |

公式中用 `\{`、`\}` 写可见花括号。差集 `\setminus` 会转为 `∖`。大型方形交集可直接输入 Unicode 字符 `⨅`，当前公式转换器会保留未识别的 `\bigsqcap` 源文。

![李国夫手写体集合符号的实际引擎导出对照](assets/images/set-symbols-comparison.png)

要复核两个版本的实际导出，在仓库根目录运行下列命令，将前两个参数换为两份 MCP 可执行文件的路径。脚本使用仓库内的字体，检查透明 PNG 的字框与墨迹，并输出两种字体各自找回的字符。

```bash
uv run --script crates/panache-mcp/tests/set_symbols.py /path/to/baseline-mcp /path/to/candidate-mcp app/web/prepare-text-worker.js
```

## TeX 扩展包与手写结构

在工作台启用扩展包后，公式预览与手写转换共用同一组宏、正则变换和绘图定义。编写规则、导入包和检查冲突见[TeX 扩展包指南](tex-packages.md)。

- 不带条件的 `\ce{N2 + 3H2 <=> 2NH3}`、`\rightleftharpoons` 与直接输入 ⇌ 都把朝右的半箭头写在上方，`\leftrightharpoons` 与 ⇋ 则把朝左的半箭头写在上方。两种写法沿用带条件平衡箭头的笔路，跟随数学符号笔形。
- 默认启用的化学反应箭头包支持 `\ce{A <=>[H2O][OH-] B}`。紧邻 `->`、`<-`、`<->`、`<=>`（无空格）的两个方括号依次给出上、下条件，也可只写上条件；箭头后带空格的方括号按配合物物种解析。单个条件最多 256 个 UTF-16 单元，条件中含 `\SI`、控制字符、多余的第三组方括号或括号未闭合时保留原式。用绘图命令 `\xrightarrow[b]{a}` 时，可选方括号写下条件。
- 启用「手写边框与堆叠」后，`\boxed{x}`、`\dashedbox{x}`、`\doublebox{x}` 分别绘制实线、虚线、双线方框。`\stackop{A}{n}{i}` 把 `n` 和 `i` 放在主体上下方。箭头、方框和堆叠均可嵌套；Rust 按主体和标注的实际尺寸排版。

## 可重复验证

课程例子在 `app/test/support/latex_curriculum_cases.dart` 集中维护；字符串期望由语义
编写，不从转换器当前输出自动生成。覆盖数学、物理、化学、材料、控制、信号和信息论等课程。

```bash
cd app
flutter test test/latex_symbols_test.dart test/latex_curriculum_test.dart \
  test/latex_compatibility_test.dart test/math_segments_test.dart
cd ..
cargo test --locked -p handwriting-core
cargo build --locked -p handwriting-server
cd app
# 使用本机服务可执行文件的绝对路径；Windows 文件名有 .exe 后缀。
flutter test test/curriculum_live_engine_test.dart test/math_live_engine_test.dart \
  --dart-define=DESKTOP_BACKEND_EXECUTABLE=/absolute/path/handwriting-server
```

真实课程测试对同一批 LaTeX 执行转写、服务任务、PNG 解码，以及 PDF/ZIP 导出，
并覆盖不同字号、窄纸和方格。Rust 测试另核对墨迹边界、符号缺字回退、脚标与基底
共同换行、PNG/ZIP 像素一致性和 PDF 页面尺寸。

需要人工检查实际字形、分组与可读性时，可在仓库根目录生成固定参数的图集：

```bash
cargo run --locked -p handwriting-core --example curriculum_gallery -- \
  assets/font_assets target/curriculum-gallery
# 使用移动作业本默认值检查中文与公式的混排。
cargo run --locked -p handwriting-core --example notebook_preview -- \
  target/notebook-preview
```

输出包含 PNG、PDF、ZIP 和逐页几何指标。自动检查通过不能代替对数学含义和最终
视觉效果的检查，尤其是新增符号、长脚标、多层分式与极窄纸张。

Markdown 清洗默认将表格转换为 LaTeX 方格表；表格菜单仍可选择原有文本模式。随后点击 LaTeX 转换并生成预览。手写表格包含完整外框与各行列格线，格线统一粗细，单元格内容按墨迹居中。

## 函数图

把下面的源码放入正文或 MCP 的 `save_section.markdown`，即可画出抛物线 `y=x²−1`，并标出两个零点和顶点。图上的刻度、标注和实心点由作者指定，坐标轴和曲线随图形一起缩放。

```tex
\begin{circuitikz}
\draw[->] (-3,0) -- (3,0) node[right]{x};
\draw[->] (0,-2) -- (0,4) node[above]{y};
\draw[domain=-2:2] plot (\x,{\x^2-1});
\draw (0,0) node[above left]{O};
\draw (-1,0) node[circ]{} node[below left]{-1};
\draw (1,0) node[circ]{} node[below right]{1};
\draw (0,-1) node[circ]{} node[below right]{-1};
\draw (2,3) node[right]{$y=x^2-1$};
\end{circuitikz}
```

同一图中可以叠加最多 8 条曲线。例如，添加 `\draw[domain=-2:2] plot (\x,{\x+1});` 可以比较直线和抛物线的交点。

- `domain=左端:右端` 指定递增的横坐标区间。系数、横纵坐标的绝对值均不超过 1000。正方向为向右、向上，横纵单位等长。
- 支持常数、一次、二次项，每种至多一项，用加减号连接。系数可用整数或小数，乘法用星号，例如 `-0.5*\x^2+2*\x+1`。平方也可写成 `\x*\x`。
- 按区间等分 64 段画抛物线，区间内的顶点另行校验并固定。直线直接连接两个端点。此语法用于手绘示意图。
- 不在 `[flowchart]` 环境中使用 `plot`。分式、三角函数、自定义宏和越界的图形都会使整段源码按原文保留。

## 常见 CircuiTikZ 电路

把完整的 `\begin{circuitikz} ... \end{circuitikz}` 环境直接粘贴到正文，点击生成预览。
Markdown 清洗和 LaTeX 转换保留整段电路源码，由 Rust 引擎直接绘制；“文本与公式预览”用于查看文字和数学公式，不代替生成电路预览。
例如串联 RLC 电路：

```tex
\begin{circuitikz}[american]
\draw (0,0) to[V,l=$U_s$] (0,3)
  to[R,l=$R$] (3,3) to[L,l=$L$] (6,3)
  to[C,l=$C$] (6,0) -- (0,0);
\end{circuitikz}
```

伏安法测电阻时，用 `to[ammeter]` 串联电流表，用 `to[voltmeter]` 并联电压表。下图采用电流表外接法。表内字母随纸面正立，`to[V]` 和 `to[I]` 仍表示电压源和电流源。

```tex
\begin{circuitikz}
\draw (0,0) to[battery1,l=$E$] (0,3) to[switch,l=$S$] (3,3)
  to[ammeter] (6,3) to[R,l_=$R_x$,*-*] (6,0) -- (0,0);
\draw (6,3) -- (9,3) to[voltmeter] (9,0) -- (6,0);
\end{circuitikz}
```

支持常见电阻、电容、电感、电压源、电流源、正弦源、电池、电流表、电压表、二极管、LED、开关与短路、开路支路。
线路可使用普通直线、`|-` / `-|` 正交折线、`cycle` 闭合路径，绝对坐标、`+` / `++` 相对坐标及 `\coordinate` 命名坐标。
流程图可用 `\draw[->] (0,0) -| (3,-1);` 绘制末端开口的小箭头。框线、连线与箭头按当前正文字体和字号取笔宽。位置和旋转扰动控制线条中段的轻微弯曲；同一种子可复现，关闭扰动可画出直线。折点、箭尖和电路分支的连接点固定。
可标注元件名称、电流、电压，添加接点、开口端子与接地符号。符号和连线按电路共同布局，标签使用所选手写字体。
方向标注可用显式 `i>^=$i$` 等形式；省略方向的 `i/v` 需在环境里明确 `[RPvoltages]`（或 `[voltage dir=RP]），避免不同隐含约定改变电路含义。

这不是完整 TeX 编译器：运放、任意 TikZ 图形、宏定义、自定义样式或未知结构选项会使整段电路保留为源码，避免少画一个元件后改变电路含义。
过大、未闭合和解析预算以外的电路也保留原文。复杂图形可继续用插图功能加入已有图片。

完整源码保留测试位于 `app/test/circuit_source_test.dart`，引擎的解析、几何和实际绘图用例位于 `crates/handwriting-core/`；新元件需同时验证源文边界、拓扑和最终墨迹。

## 算法流程图

在 `[flowchart]` 模式下，用 `node[ellipse]` 标记开始和结束，`node[rectangle]` 表示处理步骤，`node[diamond]` 表示判断。箭头的坐标写节点中心，绘制时会自动截到边框。请给节点和转折点留出间距。下面的例子取两个数的较大值。

```tex
\begin{circuitikz}[flowchart]
\draw (0,0) node[ellipse]{开始};
\draw (0,-2) node[rectangle]{输入 a 和 b};
\draw (0,-4.3) node[diamond]{a ≥ b};
\draw (-3.5,-7) node[rectangle]{输出 a};
\draw (3.5,-7) node[rectangle]{输出 b};
\draw (0,-9.5) node[ellipse]{结束};
\draw[->] (0,0) -- (0,-2);
\draw[->] (0,-2) -- (0,-4.3);
\draw[->] (0,-4.3) -- (-3.5,-7) node[midway,left]{是};
\draw[->] (0,-4.3) -- (3.5,-7) node[midway,right]{否};
\draw[->] (-3.5,-7) -- (0,-9.5);
\draw[->] (3.5,-7) -- (0,-9.5);
\end{circuitikz}
```
