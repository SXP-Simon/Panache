# Panache 更新记录

## 未发布

### 数学与书写

- **数学字母表、大算子与二维结构改为人类单笔手写笔形**：`\mathbb`、`\mathcal`/`\mathscr`、`\mathfrak` 字母表，`∑`、`∏`、`∐`、`∫`–`∳`（含定向环路积分）、`ℵ`、`∞`、圈运算符与双线定界符不再回退印刷黑体、空心衬线、哥特刻本或铜版花体轮廓，改为采样主字体笔宽、字高与倾角的单线运笔，并以自然度门控的轻微抖动替代理想正圆与笔直竖杆；`\iiiint` 转写为单个 `⨌`，推理规则、交换图、二项式与 `\tag` 等转写改为结构化协议或全角间隔，避免 Unicode 硬转造成的拼接接缝。新增「人类手写笔形准则」到 `AGENTS.md` 与数学支持文档。
- **tikz-cd 与显式坐标 TikZ 交换图**：`tikzcd` 环境支持斜向、跨格与 `bend` 弯曲箭头、`from`/`to` 定位、标签两侧与沿杆位置、`crossing over`、平行位移以及虚线、双线、钩尾、双头等线型；`tikzpicture` 支持由 `\node (名称) at (x,y)` 与 `--`/`to`/`edge` 构成的坐标交换图（如三棱柱投影）。对象与标签沿用现有公式转写和 TeX 扩展包，引擎按实际墨迹排版：长标签自动撑开所在间距，窄页先收紧间距再缩小字号，箭杆与箭头用当前笔形绘制。含颜色、自环、命名标签等未支持写法的图整段保留源码。交换图随 `LayoutVersion::Fine30` 启用，不改变已有精调稿。
- **作业模式小数、千分位与数值单位整体断行**：作业笔记排版在行尾换行时将小数、前导小数点数字、严格千分位数字、点号缩写（如 `a.s.`、`i.i.d.`）、度分秒与百分号等紧邻后缀保持为同一单元，并避免将数值与紧随的 SI/工程单位（如 `4.7 kΩ`、`25 °C`、`3.0×10⁸ m/s`、`(9.81±0.02) m/s²`）拆到两行；标准排版模式行为不变。
- **对称紧凑斜线分式操作数解析**：在 `crates/handwriting-core` 的 `LayoutVersion::Fine30` 与 `SlashScripts::Symmetric` 中修复紧凑斜线分式的左右不对称与后缀截断问题，对称支持两侧函数调用（如 `P(AB)/P(B)`、`f(x)/g(x)`）、括号基底后缀（如 `(x+1)²/2`、`1/(z+w)̄`、`(M)/(n+1)!`）、组合重音与导数撇号（如 `1/x̄`、`y′/y`、`f′′(x)/f′(x)`）、数值或单字母阶乘（如 `xⁿ/n!`）及偏导/分析符号（如 `∂y/∂x`、`1/℘(z)`、`1/∞`）；同时保持系数与中文前缀、相邻分式、`yes/no!` 和 `!=` 的边界，并保留 `Fine2`–`Fine29` 旧版精调稿的原有解析结果与布局键。
- **带下伸笔画基底字母上标基线锚定**：在 `crates/handwriting-core` 的 `LayoutVersion::Fine30` 中修复 `Glyphs::scripts_for_base` 对含下伸笔画的拉丁与希腊字母（`f g j p q y` 与 `µ β γ ζ η μ ξ ρ ς φ χ ψ ϕ ϱ` 及其重音形式，如 `p⃗²`）按整幅 `mask.height()` 计算上标纵向位置导致上标明显下沉的问题，改为仅按基线以上字身高度（`bottom().min(0) - top`）定位上标；下标、高定界符、大型算子与分式/根式保持原逻辑，有效旧版精调稿（`Fine2`–`Fine29`）完整保留原有布局与精调键。
- **矩阵、分段函数与正合列同行基线与数学轴对齐**：在 `crates/handwriting-core` 的 `LayoutVersion::Fine30` 与 `TableCells` 中修复非 `Grid` 矩阵、`cases` 分段函数与正合列矩阵按单格墨迹框独立居中导致同行字母（如 `p`/`g`/`y` 与 `x²`）、分式及带上下标注水平箭头杆高低错位的问题，改为按整行基线相对纵向并集（`min(top)`..`max(bottom())`）计算行高并将同行所有单元格锚定至同一基线与数学轴；独立带分隔线表格（`TableKind::Grid`）保持原有视觉居中不变，潦草模式 `Fine30` 锚定 `math-loose-7`，有效旧版精调稿（`Fine2`–`Fine29`）保留原有布局与精调键。
- **跨行二维数学定界符随内容高度手写伸缩**：在 `crates/handwriting-core` 的 `LayoutVersion::Fine30` 中，为包裹分式、堆叠、方框或矩阵等二维结构的 `()`、`[]`、`{}`、半开区间 `( ... ]`/`[ ... )`、`|...|`、`||...||`/`‖...‖`、`⌊⌋`、`⌈⌉`、`⟨⟩`、`〚〛`、`⟪⟫` 及内部条件分隔竖线 `|` 按内容实际墨迹高度绘制手写伸缩括号（同时补齐默认字体下二维取整括号的可见笔迹），并保持对称水平留白、整体不可拆断换行与尾随上下标贴合右定界符上下肩；单行公式与含中文/英文散文的普通括号维持原有字形与布局键，有效旧版精调稿（`Fine2`–`Fine29`）完整保留原字形与边界。
- **交错张量指标排版与 `tensor` 宏包转写**：新增 `app/lib/utils/tensor_latex.dart` 支持 `\tensor`/`\tensor*` 与 `\indices`/`\indices*`（保留 `panache.quantum-dirac` 三参 `\tensor{T}{\mu}{\nu}` 兼容，拒绝非空前置指标及非法/未闭合参数），在 `latex_ast.dart` 与 `text_tools.dart` 中使用不可见槽位分隔符保留 `R^{\mu}{}_{\nu\rho\sigma}`、`F_{\mu}{}^{\nu}` 等交错上下标顺序并保护二次清洗；在 `crates/handwriting-core` 的 `LayoutVersion::Fine30` 中保留相邻 `Node::Scripts` 分列并将后续脚标垂直锚定到张量基底基线，支持斜线分式整体操作数与独立交错指标打包，同时完整保留 `Fine2`–`Fine29` 历史精调键。
- **紧凑斜线分式相邻函数与大型算子操作数分组**：修复 `app/lib/utils/latex_ast.dart` 中紧凑斜线 `/` 紧邻前缀函数（`FunctionNode`，如 `\ker`、`\sin`、`\cos`、`\log`、`\dim`、`\det`、`\gcd`、`\operatorname{Im}`、`\lim`）或大型算子（`NaryOperatorNode`，如 `\sum`、`\prod`、`\int`）时未正确分组或分离操作数的问题；分母与分子不再被空格拆散，`1/\sin(x)` 与 `c/\gcd(a,b)` 不额外添加外层括号，`\sin(x)/x` 与 `1/\log_b(x)` 完整保留函数调用范围并加括号保护，`\lim_{x\to 0}\sin x/x`、`\lim_{x\to 0}{2\sin x}/x` 与 `\sum_{k=1}^n 1/k` 等作用域算子继续作用于整个商并避免与上下标粘连，仅在非空分母字符后紧跟函数（如 `a/b\sin x`）时补齐分隔空格；不修改无斜线表达、空格斜线与 Rust 渲染器。
- **CTAN `derivative` 与 `commath` 微积分、变分、流体、雅可比及区间宏**：新增有界线性规范化模块，支持 `\odv`/`\fdv`/`\mdv`/`\adv`/`\gdv`/`\jdv`、`*` 算子形式、阶数列表与 `\odif`/`\pdif`/`\fdif`/`\mdif`/`\adif`/`\gdif`，以及 `commath` 的 `\od`/`\tod`/`\dod`/`\pd`/`\tpd`/`\dpd`/`\md`/`\tmd`/`\dmd`、`\dif`/`\Dif`/`\Del`、`\del`/`\rbr`/`\sbr`/`\cbr`/`\envert`/`\enVert`/`\eval`/`\sVert` 与 `\intoo`/`\intcc`/`\intoc`/`\intco`；同时保留 `\verb`/`\text`/`\ce` 字面保护和自定义 `TexPackage` 覆盖优先级，不支持的键值选项（如 `[style-inf=d]`）与畸形调用整式保留原文。
- **`\cfrac[l|c|r]` 连分数对齐修复与 `amsmath`/`mathtools` 多行推导宏**：新增有界线性规范化模块，修复 `\cfrac[l|c|r]{num}{den}` 被误解析为 `([)/(l)]...` 的静默损坏（非法选项整式保留原文），并支持 `\intertext`/`\shortintertext`（含行内公式与转义文本）、`\MoveEqLeft`、`\Aboxed`（对接 `panache.boxed` 手写方框）、`multlined` 环境与 `\shoveleft`/`\shoveright`、`\smash`（含 `[t|b|tb|bt]` 与上下标分组保护）以及 `\sqrt` 前的 `\uproot`/`\leftroot` 偏移修饰；保护 `\verb`/`\text` 字面环境并尊重自定义 `TexPackage` 覆盖优先级。
- **LaTeX 表格与 booktabs 三线表转写**：支持将常见 `\begin{tabular}`、`\begin{tabular*}`、`\begin{tabularx}`、`\begin{table}` / `\begin{table*}`（含 `\caption`、`\centering`、`\label`）、`booktabs` 三线规则（`\toprule`、`\midrule`、`\bottomrule`、整行 `\cmidrule`/`\cline`/`\cdashline`、`\addlinespace`、`\specialrule`）以及 `array` 列重复（`*{N}{cols}`）、`p`/`m`/`b`/`w`/`W`/`X`/`S`、`>{$}c<{$}` 与单列 `\multicolumn{1}{...}` 转为可编辑的二维手写表格，保留单元格内中英文混排、数学公式、`\ce`/`\SI`/`\si`/`\num` 与 `\verb` 字面量；多列合并、局部横线、重复分隔线、可见 `@` 分隔符及超预算表格保持原样不丢信息。
- **`subequations`、`eqnarray`/`eqnarray*` 与 `displaymath`/`math` 数学环境转写**：新增 `math_environment_latex.dart` 并接入文本扫描、整理转写、公式预览与 Markdown 表格单元格解包，支持 `amsmath` 方程组包装 `subequations`（剥离外层及子公式内有效 `\label{...}`/`\nonumber`/`\notag` 并保留混合正文）、经典三列 `{rcl}` 推导环境 `eqnarray`/`eqnarray*`（含 `\lefteqn{...}`、`\cr`、间距参数校验、内嵌矩阵/分段函数与 `\text{...}` 内 `&` 转义），以及 `displaymath`/`math` 陈列与行内环境；同步保护 `\verb`/`\verb*`、代码字面量与 `preparedCode` 帧，对超列数、空体、嵌套包装与未闭合结构完整保留源码，`subequations` 组内失败子公式保留源码、子体均未成功转写时回退整块包装。
- **形式逻辑与类型系统推理规则及证明树转写**：新增 `app/lib/utils/inference_latex.dart` 并接入文本整理与公式转换流水线，支持 `mathpartir`（`\inferrule`/`\inferrule*`/`mathpar`，含 `left=`/`right=`/`lab=`/`label=` 与 `\textsc`/`\TirName`/`\TirNameStyle` 等标签）、`proof.sty`（`\infer`）以及 `bussproofs`（`prooftree` 环境及 `\AxiomC`..`\QuinaryInfC`、`\LeftLabel`/`\RightLabel`、`\DisplayProof` 与常用缩写），统一转写为手写引擎支持的堆叠分数横线与侧标签；跳过规则内 `%` 注释，保留 `\verb`、字面量盒与未支持语法（如 `\infer*`、`\noLine`、`\doubleLine`、未知结构选项），并支持裸文本边界保护与斜线分式整体分组。
- **AMS `amscd` 与正交 `xypic` 交换图转写**：新增 `app/lib/utils/commutative_diagram_latex.dart` 并接入文本分段、宏包展开前处理与课程规范化流水线，支持 `\begin{CD}...\end{CD}`（`@>`、`@<`、`@V`、`@A`、`@=`、`@|`、`@.`、`@@`、`@(`/`@)`）与正交 `\xymatrix{...}`（`[r]`/`[l]`/`[d]`/`[u]` 与 `->`/`<-`/`<->`/`=>`/`<=`/`<=>`/`<==>`/`=` 样式及 `^`/`_` 标签），统一转为无边框 `\begin{matrix}` 并复用可扩展手写箭头渲染；跳过 `%` 注释与 `\label{...}`，保护 `\verb`/字面量盒，对斜向、跨格、弯曲、虚线/钩头箭头及未知修饰符保留源码。
- **环路曲面积分、复变基数、几何态射与对角省略号手写补字**：在 `crates/handwriting-core` 的 `LayoutVersion::Fine29` 中为 18 个随包字体高缺失符号（`∯ ∰ ∲ ∳`、`℘ ℜ ℑ ℶ ℷ ℸ`、`∟ ⊿ ⊶ ⊷ ⊸ ⊹ ⋰ ⋱`）提供按主字体笔宽、字高、轴线与斜率绘制的手写补字及潦草变体；工整模式保留悠哉手写体原生 18/18、霞鹜文楷 6/18 与霞鹜漫黑 4/18 可见字形，补齐云烟体等 0/18 缺字字体及随包李国夫手写体；有效旧版精调稿完整保留原有字形与布局键。
- **定向环路与重积分、扩展冒号定义、对应关系与反对角省略号宏**：在 `normalizeCourseLatex` 中支持 25 个常用无参宏——定向环路与高重积分 `\ointclockwise`/`\varointclockwise`（`∲`）、`\ointctrclockwise`/`\varointctrclockwise`（`∳`）、`\iiiint`（`∬∬`）、`\idotsint`（`∫···∫`），扩展冒号定义与近似 `\coloneq`（`≔`）、`\eqcolon`（`≕`，有意覆盖 `flutter_math_fork` 沿用 `colonequals`/`mathtools` 的 `∹` 映射，如需 `∹` 可继续使用 `\minuscolon`）、`\Coloneqq`/`\Coloneq`（`∷=`）、`\Eqqcolon`/`\Eqcolon`（`=∷`）、`\colonapprox`（`:≈`）、`\Colonapprox`（`∷≈`）、`\colonsim`（`:~`）、`\Colonsim`（`∷~`）（统一采用 `txfonts`/`newtxmath`/`unicode-math` 冒号约定），以及对应关系、冠等、态射与反对角省略号 `\corresponds`/`\wedgeq`（`≙`）、`\veeeq`（`≚`）、`\stareq`（`≛`）、`\eqdef`（`≜`）、`\origof`（`⊶`）、`\imageof`（`⊷`）、`\iddots`/`\adots`（`⋰`）；积分宏按后续是否紧跟 `\limits`/`\nolimits`/上下标保留极限附着与单参 `\overset` 结构，并保护新增宏与课程宏（`\ce`/`\num`/`\si`/`\qty`）不受 `\verb`/`\verb*` 与 `\text`/`\textrm`/`\texttt`/`\mbox`/`\fbox` 等字面文本命令误改写。
- **过滤字体非 Unicode MacRoman `cmap` 子表**：`FontBook::load` 在交由 `fontdue` 解析前仅针对存在映射冲突（或非 Format 0/6 子表）的混合编码字体剔除非 Unicode 的 `cmap` 编码记录（如 `platform_id=1, encoding_id=0`），修复 `云烟体.ttf`、`华阳手写体.ttf` 等字体将未覆盖的 `Å`（`U+00C5`）、`¬`（`U+00AC`）、`½`（`U+00BD`，见于 `华阳手写体.ttf`）、`É`（`U+00C9`）、`Ö`（`U+00D6`）、`ä`（`U+00E4`）误映射为 `≈`/`¨`/`Ω`/`…`/`÷`/`‰` 而绕过备用字体的缺陷；无冲突字体（如 `李国夫手写体.ttf`）保留原始字节与 `file_hash`，主字体 Unicode `cmap` 已有字符及仅含非 Unicode 记录的传统字体保持原样。
- **哥特体数学字母与内部备用字库**：支持 `\mathfrak`、`\frak` 与 `yfonts` `\textfrak`（含 52 个大小写哥特体字母及多字母李代数/函子无多余括号的下标排版），并在 `crates/handwriting-core` 中新增基于 KaTeX Fraktur（SIL OFL 1.1）的按需内部子集字库 `PanacheMathFraktur.ttf`（不映射 ASCII、保留主字体原生 `ℭℌℑℜℨ` 覆盖）与多字母哥特体防断词换行支持；含数字、空白、运算符或未转义 `%` 时安全回退源文。
- **黑板粗体 BMP 常用数集补字**：`FontBook::with_text_fallbacks` 与新增的 `with_request_fallbacks` 现在将 7 个 BMP 字母样符号（`ℂ ℍ ℕ ℙ ℚ ℝ ℤ`）与 19 个增补区黑板大写（`U+1D538`–`U+1D550`，跳过 6 个未分配空洞）共 26 个黑板粗体大写统一交由内部 AMS 子集 `HandwritingMathSymbols.ttf` 补字（仍优先保留用户所选主字体如 `悠哉手写体.ttf` 的已有可见字形）；这 7 个黑板字符本身不再在其余 8/9 随包字体（含 `李国夫手写体.ttf` 空轮廓 cmap 项）下绕过内部子集冷加载全部 4 个外部大字体（约 45.6 MiB），也消除 `ℙ`/`ℝ` 与 `𝔼`/`𝔻` 风格割裂。同时引入 `LayoutVersion::Fine29` 并接入 `handwriting-bridge`、`handwriting-server`、`panache-mcp`，保证已保存的 `Fine28` 及更早 `fine_edit` 精调草稿沿用原有回退字形与锚点。
- **避免无括号中文斜线词组被误排为上下分式**：Rust 文本解析新增 `NonCjkDenominator` 模式并由新布局版本 `Fine29` 启用（保留旧稿 `fine_edit` 回放兼容），使 `烯烃/炔烃`、`输入/输出`、`12元/kg`、`60km/小时` 等无括号中文斜线词组保持行内 `/`，同时继续支持正文中的 `1/2`、`x/2`、括号分式 `(路程)/(时间)` 与 `\frac{\text{路程}}{\text{时间}}` 上下分式。
- **导数撇号与下标同列叠放及基线锚定**：修复 `$y'_0$`、`$y''_{n,m}$`、`$f'_{n+1}(x)$`、`$(u+v)'_{x=a}$` 等公式中撇号脱离基底漂移至下标右侧的问题，以及 `y″₀`、`f′_(n+1)(x)`、`′₀`、`f′_(0)^(2)` 中撇号后下标悬空的问题；在 `LayoutVersion::Fine29` 下将撇号与下标同列紧凑叠放并锚定到基底基线，同时保持 `Fine2`–`Fine28` 历史精调键与普通引号、无下标撇号不变。
- **内置算子与分布宏的无花括号写法**：默认内置包中的 `\expect`、`\Var`、`\Cov`、`\Prob`、`\Normal`、`\Uniform`、`\Binom`、`\Pois`、`\Exp`、`\Bern`、`\tr`、`\rank`、`\diag`、`\spanop`、`\kerop`、`\imop`、`\proj`、`\dd`、`\Res`、`\powerset`、`\bigO`、`\bigOmega`、`\bigTheta`、`\sinc`、`\rect`、`\stepfn`、`\impfn` 在未被用户覆写时支持标准函数调用、上下标与前缀操作数写法（如 `\Var(X + Y)`、`\Cov(X, Y)`、`\expect_{P}[X \mid Y]`、`\dd x`、`\dd[3]{r}`、`\Res_{z=0}\frac{\sin z}{z^2}`、`\bigO(n\log n)`），并同步兼容混合裸公式整理。


- **工程单位角度、区间、列表与乘积量转写**：支持 `siunitx` 的度分秒与科学计数法角度（`\ang`）、带宏单位与负端点的数值及量纲区间（`\numrange` / `\SIrange` / `\qtyrange`）、多值列表（`\numlist` / `\SIlist` / `\qtylist`）及尺寸乘积量（`\numproduct` / `\SIproduct` / `\qtyproduct`），并让 `\qtyerr` 复用同一套单位解析以支持宏单位和简写单位；消除 `30;15;45°` 等生硬硬转与源码泄漏。

- **否定偏序、不正规子群、力迫符号与波浪箭头手写补字**：为 9 套随包字体中仅 `悠哉手写体` 涵盖（其余 8 套含 `霞鹜文楷`、`霞鹜漫黑`、`李国夫手写体`、`云烟体` 均为 `0/18`）的 18 个代数/逻辑/拓扑符号（`⊀ ⊁ ⋪ ⋫ ⋬ ⋭ ≁ ≄ ≉ ⊩ ⊪ ⊮ ⊯ ⋔ ≬ ⇜ ⇝ ↭`）提供按主字体笔宽、轴线、字高与斜率采样的手写补绘与潦草变体（`⋔` 三齿朝下、单柄朝上；`⊩`/`⊪`/`⊮`/`⊯` 显式保证多竖杠净空），保留 `悠哉手写体` 原生工整字形，并通过 `LayoutVersion::Fine29` 隔离旧版精调稿。

### 函数图与辅助线

- **支持初等函数图像采样与虚线辅助线绘制**：Rust `circuitikz` 绘图新增有界递归下降表达式解析（`sin`/`cos`/`tan`/`exp`/`ln`/`sqrt`/`abs`、常数 `pi`/`\pi`/`e`、`+ - * / ^` 与隐式乘法、`domain=-pi:pi` 常量端点）以及区间极点/定义域校验，并新增 `\draw[dashed]` / `[densely dashed]` 虚线线段与虚线曲线（通过新布局版本 `Fine29` 启用，保留 `Fine27`/`Fine28` 旧稿回放兼容）。
- **CircuiTikZ 可调元件、受控源与独立命名节点**：新增可调电阻（`vR` / `variable resistor`）、可调电容（`vC` / `variable capacitor`）、菱形受控电压源（`cV` / `cvsource` / `controlled voltage source` / `american controlled voltage source`）与受控电流源（`cI` / `cisource` / `controlled current source` / `american controlled current source`），以及顶层 `\node[...] (可选名称) at (x,y) {标签};` 与路径内可选命名节点 `node[...] (名称) {标签}`，支持在电路与流程图中直接按节点名连线；相关语法归入 `LayoutVersion::Fine29` 以保留历史精调草稿（`Fine28` 及更早版本）。
### 电路图与标注排版

- **CircuiTikZ 支路 `node[midway]` 与垂直向外锚定**：支持在 `to[open]`、`to[R]`、`to[C]`、`to[L]` 等非 `short` 元件支路后紧跟 `node[midway]`（及方位锚点）而不导致整块电路解析失败；为 `node[above]`/`node[below]`（含 `above left`/`above right`/`below left`/`below right`）与水平/缓斜支路标签（`l=`/`a=`/`v=`/`i=`）引入垂直向外锚定（底边/顶边朝远离导线或元件方向生长），避免高分式与双层下标压线穿板，并通过 `LayoutVersion::Fine29` 隔离旧版已保存电路精调稿。
### 函数图与几何图形

- **CircuiTikZ `plot coordinates`、`rectangle` 与 `circle`**：在非 `[flowchart]` 的 `circuitikz` 环境中支持 `\draw plot coordinates { (x1,y1) (x2,y2) ... };`（2–128 点、绝对值不超过 1000、每图最多 16 条曲线或圆）、`(x1,y1) rectangle (x2,y2)` 矩形路径与 `(cx,cy) circle (r)` / `circle[radius=r]` 圆形路径（半径 `0.05`–`500`、圆周极值不超过 1000、64 段闭合折线且当前点留在圆心），并通过 `LayoutVersion::Fine29` 隔离旧版已保存电路精调稿。
- **手写取整括号与尖括号**：新增取整符号 `⌊ ⌋ ⌈ ⌉`（`U+2308`–`U+230B`）与内积/狄拉克尖括号 `⟨ ⟩`（`U+27E8`–`U+27E9`）的主字体取样单笔手绘笔迹，工整与潦草模式共用笔画配方（潦草模式另按出现位置调整倾斜与起收笔触感），解决全部 9 个随包字体缺失 `⌊ ⌋ ⌈ ⌉` 可见墨迹（导致符号消失及角标落位异常）与 8/9 字体缺失 `⟨ ⟩` 需回退印刷字形的问题；归入 `LayoutVersion::Fine29` 以保留历史精调草稿（`Fine28` 及更早版本）。
### 数学算子与手写补字

- **带圈大算子、余积、杯帽积与元素映射手写补字**：针对随包字体缺失或轮廓为空白的 `⨁`（`\bigoplus`）、`⨂`（`\bigotimes`）、`⨀`（`\bigodot`）、`⨿`（`\amalg`）、`∐`（`\coprod`）、`⌣`（`\smile`）、`⌢`（`\frown`）、`↦`（`\mapsto`）与 `⟼`（`\longmapsto` 及直接 Unicode 输入），新增采样自所选主字体的 `MathPen` 手写笔路（保留主字体原生可见字形，支持工整与潦草笔势），并通过 `LayoutVersion::Fine29` 隔离旧精调稿布局键。

- **斜体、严格与近似序关系手写补字**：针对随包手写字体普遍缺失的 `⩽`（`\leqslant`）、`⩾`（`\geqslant`）、`⪕`（`\eqslantless`）、`⪖`（`\eqslantgtr`）、`⪇`（`\lneq`/`\nleqslant`）、`⪈`（`\gneq`/`\ngeqslant`）、`⪅`（`\lessapprox`）、`⪆`（`\gtrapprox`）、`⪉`（`\lnapprox`）、`⪊`（`\gnapprox`）、`⪵`（`\precneqq`）、`⪶`（`\succneqq`）、`⪷`（`\precapprox`）、`⪸`（`\succapprox`）、`⪹`（`\precnapprox`）与 `⪺`（`\succnapprox`），新增采样自所选主字体的 `MathPen` 手写笔路（工整模式下按所选主字体判断：如主字体为 `霞鹜文楷` 则保留其原生 `⩽`/`⩾`，主字体为 `云烟体` 等缺字手写体时全部 16 个符号均直接手写补绘，避免回退印刷字体或留空；支持工整、潦草与模拟笔压），并通过 `LayoutVersion::Fine29` 隔离旧精调稿布局键。
### 数学符号补字

- **逻辑推演、偏序与代数结构关系符手写补字**：为 9 套随包字体中仅 1–2 套涵盖的 18 个高频离散数学、数理逻辑、近世代数与数据库符号（`⊢ ⊣ ⊬ ⊨ ⊭ ≺ ≻ ≼ ≽ ⋠ ⋡ ⊲ ⊳ ⊴ ⊵ ⋈ ⋉ ⋊`）提供按主字体笔宽、轴线、字高与斜率采样的手写补绘与潦草变体（保留 `悠哉手写体` 原生工整字形、`霞鹜文楷` 原生工整 `⊢ ⊣` 以及潦草模式既有 `⊢ ⊨` 笔路），并通过 `LayoutVersion::Fine29` 隔离旧版精调稿。

- **态射、嵌入、弱收敛鱼叉与并行箭头手写补字**：为 9 套随包字体中仅 1–2 套涵盖的 17 个高频泛函分析、实变函数与近世代数箭头（`↦ ↪ ↩ ↠ ↞ ↣ ↢ ⇀ ⇁ ↼ ↽ ↾ ↿ ⇉ ⇇ ⇄ ⇆`）提供按主字体笔宽、轴线、字高与斜率采样的手写补绘与潦草变体（保留 `悠哉手写体` 原生工整字形与 `霞鹜文楷` 原生工整 `⇄ ⇆`），并通过 `LayoutVersion::Fine29` 隔离旧版精调稿。

- **定义、等价变体、覆写偏序与圈框二元算子手写补字**：为 9 套随包字体中仅 1–3 套涵盖的 19 个高频线代/信号/逻辑符号（`≔ ≕ ≜ ⋖ ⋗ ≊ ≂ ≎ ≏ ≆ ≇ ⊕ ⊖ ⊗ ⊘ ⊞ ⊟ ⊠ ⊡`）提供按主字体笔宽、轴线、字高与斜率采样的手写补绘与潦草变体（区分 `≆` 仅划消下方 `=` 与 `≇` 贯穿划消三划；保留 `悠哉手写体` 原生工整字形、`霞鹜文楷` 原生工整 `≜ ≂ ⊕ ⊖ ⊗ ⊘ ⊞ ⊠` 与 `霞鹜漫黑` 原生工整 `≜`），并通过 `LayoutVersion::Fine29` 隔离旧版精调稿。
- **角引号、双括号、几何角、转置星号、渐近同阶与旋转箭头手写补字**：为随包 9 套字体高度缺失的 18 个符号（`⌜ ⌝ ⌞ ⌟` `0/9`、`⟪ ⟫` 仅 `霞鹜文楷`、`〚 〛` 与 `↶ ↷` 仅 `悠哉手写体`/`霞鹜文楷`、`∡ ∢ ⊺ ⋆ ≍ ≭ ↺ ↻` 仅 `悠哉手写体`；默认 `云烟体`、`李国夫手写体`、`霞鹜漫黑` 等 7 套均为 `0/18`）提供按主字体笔宽、轴线、字高与斜率采样的手写补绘与潦草变体；工整模式保留 `悠哉手写体` 12/18 与 `霞鹜文楷` 6/18 原生可见字形；通过 `LayoutVersion::Fine29` 隔离旧版精调稿并对 `U+2100..=U+22FF` 之外的 8 个定界符（`⌜ ⌝ ⌞ ⌟ ⟪ ⟫ 〚 〛`）的潦草笔势做 `written_corners` 门控以保护旧稿 `symbol_index`。
- **不整除、不平行、成对不等号、点冠等号与条件独立符号手写补字**：为随包 9 套字体高度缺失的 18 个符号（`⫫` 为 `0/9`，`≰ ≱ ≗ ≘ ≙ ≚ ≛ ∹` 仅 `悠哉手写体`，`≶ ≷ ⋚ ⋛ ≑` 仅 `悠哉手写体`/`霞鹜文楷`，`∤ ∦ ≒ ≓` 仅 `悠哉手写体`/`霞鹜文楷`/`霞鹜漫黑`；默认 `云烟体`、`李国夫手写体` 等均为 `0/18`）提供按主字体笔宽、轴线、字高与斜率采样的手写补绘与潦草变体；工整模式保留 `悠哉手写体` 17/18、`霞鹜文楷` 9/18、`霞鹜漫黑` 4/18 原生可见字形；通过 `LayoutVersion::Fine29` 与 `written_divisibility` 隔离旧版精调稿（全部码位均位于 `U+2100..=U+22FF` 或 `U+2A00..=U+2AFF` 内，不改动 `character_gesture`）。
- **高阶与反向撇号、手写字母基数及复合圈算子手写补字**：为 19 个随包字体缺失或容易空白的符号（`′ ″ ‴ ⁗ ‵ ‶ ‷`、`ℓ ℵ ℧`、`∘ ∙ ⋄ ⋇ ≀ ⊙ ⊚ ⊛ ⊝`）补齐随主字体笔宽、轴线、字高与斜率的手写字形及潦草变体；工整模式保留主字体已有的可见原生字形，补全 `⁗` 及缺乏这些符号的手写字体；既有旧版精调稿保持原有字形与布局不变。
### 数学公式与手写结构

- **水平花括号与上下居中堆叠标注**：`\overbrace` / `\underbrace`（含可选上下说明）不再丢弃花括号或被硬转为幂上标/右下标，改为绘制手写水平花括号（`⟦ brace[over]: ... ⟧`、`⟦ brace[under]: ... ⟧`）；`\overset` / `\stackrel` / `\underset`（含双侧嵌套，`lim` 简单极限保持既有格式）改为输出居中堆叠结构 `⟦ stack: ... ⟧`，修复 `=^(L'H)`、`(=_(n→∞))⁽¹⁾` 等违背手写习惯的表达。
### 数学公式与排版

- **任意根指数与幂乘根式辨析**：新增 `⟦ root: body ; index=... ⟧` 结构语法（复用现有 `Node::Radical`），修复 `\sqrt[k]{|a_k|}`、`\sqrt[n+1]{x_n}`、`\sqrt[2k]{a}`、`\sqrt[p]{...}` 根指数脱落、拆裂或抛错暴露源码的问题；同时在 Rust `radical_prefix` 增加前驱基底保护并在 Dart 转换中隔开前驱基底与 Unicode 根指数，彻底修复 `$x^3\sqrt{x}$` 幂次被误吞成立方根 `$x\sqrt[3]{x}$` 及 `$a^2\sqrt[3]{b}$` 误变为 `a²³√(b)` 的算式篡改，并通过 `LayoutVersion::Fine29` 保留既有精细编辑草稿的回放键。

- **定积分与导数求值竖线（牛顿-莱布尼茨记号）**：新增 `Node::EvalBar` 及 `⟦ eval: ... ; lower=... ; upper=... ⟧` / `⟦ eval[double]: ... ⟧` 结构语法，将 `\left. ... \right|_a^b`、`\right\|_1^e`、`\evalat{...}{...}{...}` 与 `F(x)\Big|_a^b` 等求值竖线渲染为随被求值式自适应拉伸的手绘单/双竖线并对齐上下限（消除 `((x³)/(3)|)₀¹` 硬套括号与短竖线塌缩），并通过 `LayoutVersion::Fine29` 隔离既有 `fine_edits` 回放键。

- **二项式系数上下堆叠圆括号排版**：新增 `Node::Binomial` 及 `⟦ binom: upper ; lower ⟧` 结构语法，将 `\binom`、`\dbinom`、`\tbinom` 与 `{n \choose k}` 由编程式 `C(n, k)` 改为复用手绘伸缩圆括号的上下堆叠居中排版（无分数线），并通过 `LayoutVersion::Fine29` 隔离既有 `fine_edits` 回放键。
- **手写约分与划消线**：支持 `\cancel`、`\bcancel`、`\xcancel` 转为 `⟦ cancel: ... ⟧`、`⟦ cancel[back]: ... ⟧`、`⟦ cancel[cross]: ... ⟧`，由 Rust 引擎在公式墨迹上叠加随手绘自然度微微弯曲的对角划消线；覆盖分式约分、裂项相消、量纲消去与旁观离子表达式，并保持 `fine_edits` 旧稿按 `panache-fine-29` 隔离回放。`\sout` 继续保留原文回退。
### 核物理与化学同位素记号

- **支持同位素与核反应前置上下标（`⟦ prescript: ... ⟧`）**：Rust 引擎新增 `Node::Prescript` 与右对齐前置脚标排版（与 `units.rs` 绑定为同一换行单元并支持后置电荷/下标），Dart LaTeX 与 `\ce{...}` 解析器支持 `MultiscriptsNode` 前置脚标、空基底 `${}^{235}_{92}\mathrm{U}` / `3{}^{1}_{0}\mathrm{n}` / `${}^{4}_{2}\mathrm{He}^{2+}` 与 `\ce{^{14}_{6}C}`、`\ce{^{14}C}`、`\ce{^{1}_{0}n}`，并通过 `LayoutVersion::Fine29` 保留旧稿回放兼容。
- **试卷填空题空白下划线与薄横线手写渲染**：支持 `\underline{\hspace{...}}`、`\underline{\hspace*{...}}`、`\underline{\quad...}`、`\underline{\ \ \ }`、`\underline{~~~}`、`\underline{\text{   }}`/`\underline{\text{　　}}`、`\underline{\phantom{...}}`、`\underline{\rule[shift]{w}{h}}` 及独立薄横线 `\rule[shift]{w}{h}`（行内与裸公式均可），按实际长度换算为等比例手写下划线；Rust 引擎修复无墨迹空白基底的 `Node::Accent` 坍缩为 1 像素点的问题，按 `body.advance` 与 `'x'` 字形基线绘制连续手写下划线。粗实心矩形（如 `\rule{1cm}{1cm}`）、大幅位移横线及含未知命令的 `\phantom` 保留源码回退。
### 数学重音与符号

- **定界括号基底重音与扩展重音**：`\overline`、`\underline` 等上下重音始终保留外层 `()`、`[]`、`{}`、`⟨⟩` 定界括号并横跨完整括号宽度；补齐 `\mathring` / `\r`（空心圆圈）、`\AA` / `\aa`（含 `\text{\AA}` 及直接输入的 `Å`/`Å`/`å` 归一化）、`\dddot` / `\ddddot`（三点/四点导数）、`\widecheck`、`\overleftarrow` 与 `\overleftrightarrow` 的端到端转写、预览兼容、Word 公式导入、裸文本识别与手写路径绘制。
### 数学符号与扩展包

- **可扩展长箭头与长等号**：在 `panache.mhchem-arrows` 内置包、扩展包 Schema/校验脚本与 Rust 引擎 `ArrowKind` 中新增 `\xleftrightharpoons`（`rev<=>`）、`\xmapsto`（`|->`）、`\xhookrightarrow`（`hook->`）、`\xhookleftarrow`（`<-hook`）与 `\xlongequal`（`==`），支持可选上下标注、裸文本参数扫描、工整/潦草手写笔迹与公式预览；同步在 `latex_ast.dart` 补齐 `\longmapsto`（`⟼` → `↦`），无包模式仍保持既有退化行为。
- **`rcases` 与右大括号方程组**：在 `crates/handwriting-core` 新增 `TableKind::RightCases`（解析 `⟦ rcases: ... ⟧`、支持 OMML 空左边界右大括号导入、仅绘制右侧朝右大括号并折叠单列空条件留白），同步在 `app/lib/utils/latex_ast.dart` 将 `rcases`/`drcases` 与 `\left.\begin{aligned|matrix|array}...\right\}` 转为两列 `⟦ rcases: ... ⟧`（复用 `_matrixCell` 的括号配平、首尾空白、控制字符与保留前缀保护），带分隔线、超过两列或含嵌套多行控制字符的结构继续保留源码。
- **双中括号协议防碰撞与扩展定界符尺寸支持**：将 `\llbracket` / `\rrbracket` 输出从会与内部结构协议冲突的 `⟦` / `⟧`（`U+27E6`/`U+27E7`）改映射为 `〚` / `〛`（`U+301A`/`U+301B`），不影响 `⟦ matrix: ... ⟧` 等结构协议；新增 `\llangle` / `\rrangle` → `⟪` / `⟫`；支持 `\llbracket`、`\rrbracket`、`\llangle`、`\rrangle`、`\ulcorner`、`\urcorner`、`\llcorner`、`\lrcorner` 8 个扩展定界符搭配 `\left` / `\middle` / `\right` 与 `\big`..`\Bigg`（含 `l`/`r`/`m` 变体），保留 `\verb`/`\verb*` 与文本模式参数原文，并在 `_group` 中识别上述配对括号以避免多余外层圆括号。
- **文本盒、字体变体命令与 `\verb` 字面量保护**：支持 `\mbox`、`\hbox`、`\emph`、`\textsl` 与 `\textsc`（ASCII 字母转大写并保留内嵌数学模式与 `\verb` 大小写）转写，补齐裸公式中的无外层花括号文本样式上下标解析（如 `A^\textup{T}`、`\sigma_\textsf{eff}^2`、`x_\mbox{max}`）；将 `\textsf`、`\textnormal`、`\textup`、`\textmd`、`\textsl`、`\textsc`、`\emph`、`\mbox`、`\hbox` 及同行定界符形式的 `\verb`/`\verb*` 统一纳入物理/课程归一化、公式 `&` 转义、Markdown 表格切分与 TeX 扩展包循环校验的字面量保护范围，避免字面量内的宏被误展开或表格列被竖线拆裂。
### 修复

- **云端开发环境初始化**：复用匹配的工具链，支持在 Linux x64 安装独立 SDK。没有系统安装权限时可单独准备 Web 开发环境，官网与 MCP 依赖使用独立 Python 环境。
- **粘贴公式控制符号与转义 Markdown 清洗**：聊天/文档复制的双重或四重转义公式（如 `\\(a\\_1 + b\\_2 = c\\_3\\)`、`\\(A = \\{1, 2, 3\\}\\)`、`\\(\\|v\\| = 1\\)`、`\\(50\\%\\)`、`\\(x\\;y\\)`）不再要求必须出现字母控制词（整段转义同时还原 `\ `），混合转义时同步还原间距命令（`\,`、`\;`、`\:`、`\!`）与非多行/矩阵/表格环境下的控制符号；无 `\\[` 标记时也正常清洗转义标题（`\#`–`\######`）、成对转义粗体/下划线（`\*\*\*...\*\*\*`、`\*\*...\*\*`、`\_\_\_...\_\_\_`、`\_\_...\_\_`）及硬换行 `\`，并按反斜杠奇偶性保护字面 `\*`/`\_`（含避免 `x\_1`、`x\_{a{b}}` 误转为下标）。
- **重音上下标去括号与 `limsup`/`liminf`/`\operatorname` 下标修复**：去除单字符重音基底带上下标时的多余括号（如 `\hat{\theta}_{\mathrm{MLE}}` → `θ̂_(MLE)`、`\bar{X}_n` → `X̄ₙ`、`\vec{v}_0` → `v⃗₀`、`\dot{\vec{r}}_0` → `r⃗̇₀`，保留多字符 `\overline{AB}_1` 与 `\underbrace{a+b}_n` 分组）；修复 `flutter_math_fork` 将 `\limsup_{k\to\infty} a_k`、`\liminf`、`\argmin` 与 `\operatorname{Var} X_i^2` 后续操作数上下标错误挂到整个算子外侧的问题（同时保留 `{\sin x}^2`、`{\ln x}^2`、`{\det A}^2` 等显式花括号分组），并消除 `lim sup`/`lim inf`/`arg min` 与 `\max` 等算子的多余括号。
- **裸成对定界符尾随上下标保护与 `\left` 扫描边界修复**：`bareDelimiterEnd` 在 `\right<定界符>` 后继续涵盖可选空载组 `{}`、导数撇号 `'` 与链式上下标（如求值线、范数、内积与 `\middle|` 条件式），防止 `cleanMarkdown` 误剥离尾随 `_..._`；同时严格匹配 `\left` 词边界与转义边界、禁止跨越换行或未转义 `` ` ``/`$`，避免 `\leftrightarrow` 等箭头吞掉后续行内 `$...$` 公式或未闭合 `\left` 污染下一行。
- **重复整理文本时的显式上下标与星号算子幂等**：裸公式扫描跳过已转写的 `^(...)`/`_(...)` 结构并拒绝将括号表达式后紧接的 `^(` / `_(` 当作 TeX 裸上下标重解，避免二次整理将 `e^(-x/2)`、`x_(i,j)`、`(cos x)^(1+cot² x)` 损坏为 `e⁽-x/2)`、`x₍i,j)`、`⁽1+cot²x)`；Markdown 强调清洗改为使用独立占位符按线性时间保护带合法基底（含 UTF-16 代理对数学字母与导数撇号）的显式上下标与 `^*`/`_*`，并将单星号/单下划线边界扩展至非 CJK 字母数字、组合音标、闭合定界符与脚标占位符，避免嵌套占位符泄漏与误剥离双下标（如 `⟨u,v⟩_(H)=⟨Tu,Tv⟩_(K)`）、卷积星号（如 `α*β=β*α`、`f_(b)*(g_(c)+h_(d))`）与 `(f₁+f₂)*(g₁+g₂)`，同时修复裸 `\left( A^* + B^* \right)` 转换并保留正常斜体与链接清洗。
- **physics 混合偏导、狄拉克记号与矢量宏**：支持 2–4 变量混合偏导（如 `\pdv{u}{x}{y}`、`\pdv[3]{f}{x}{y^2}`，校验总阶数一致性并继续保留 `\dv{f}{x}{y}`）、修复双参数 `\braket{a}{b}` 泄露右括号外的问题、兼容 1/2 参 `\expval`（含内置量子包共存）、补充 `\ketbra`、`\mel`/`\matrixel`、`\comm`、`\acomm`、`\va`、`\vb`、`\vu`。
- **左大括号方程组与半开区间单元格**：修复 `\left\{\begin{aligned}...\right.`（含 `alignedat`/`gathered` 等改写环境）报错回退源码，以及 `\left\{\begin{array}{l}...\right.` / `{rcl}` 等非两列无分隔线数组输出非法 `cases:` 协议的问题；现在按两列 `⟦ cases: ... ⟧` 结构转写（含多 `&` 条件列、空行过滤与单元格默认 `'standalone'` 单空格模式），带分隔线的左大括号 `array` 继续安全保留源码。同时向 `_needsCellQuotes` 新增未配对括号（如半开区间 `x ∈ [0, 1)`、`x ∈ (0, 1]`）与首尾空白的 JSON 引号保护，在 `_matrixCell` 拒绝控制字符以防嵌套多行 `aligned` 撕裂协议，并让 `_casesRow` 复用 `_matrixCell` 补齐 `──`/`╌╌` 与保留前缀保护。
- **常用 STEM 数学算子与幂次括号清理**：在 `normalizeCourseLatex` 中将 `flutter_math_fork` 未内置的 23 个常见无参数学算子（反三角与双曲：`arccot`/`arcsec`/`arccsc`/`sech`/`csch`/`arcsinh`/`arccosh`/`arctanh`/`arccoth`/`arcsech`/`arccsch`/`arsinh`/`arcosh`/`artanh`/`arcoth`/`arsech`/`arcsch`；数论、向量微积分与分析：`sgn`/`lcm`/`rot`/`erf`/`erfc`/`supp`）规范化为 `\operatorname{...}`，同时在重写前跳过 `\verb` / `\verb*` 字面段并新增 `_guardOperatorNameArguments` 规避 `\operatorname` 后接重音（如 `\vec{F}`）、`\sqrt`、`\left`/`\right`、显式空白、`\\` 换行或连写算子时的 `greediness: 1` 解析失败；并在 `_multiscript` 中补齐 `cosec`/`tg`/`ctg`/`cotg`/`th`/`cth`/`sh`/`ch`/`arctg`/`arcctg`，避免 `\tg^2 x`、`\sh^2 x` 等出现多余括号。
- **公式环境 `equation`/`equation*` 与编号标签**：补齐 `\begin{equation}` / `\begin{equation*}` 映射（含双反斜线复制识别），在 `normalizeCourseLatex` 中将 `\tag{...}` / `\tag*{...}` 转为带上下文间距的 `\text{(...)}` / `\text{...}`（转义内部未转义 `&` 防拆列），剥离 `\nonumber`、`\notag` 与 `\label{...}` 并跳过 `\verb`/`\verb*` 与 `\text` 等字面文本段；若剥离后公式为空（如独立 `$\nonumber$`、`$\label{eq:1}$` 或空 `equation`/`align`）则保留源码不变。同时在裸公式扫描中补齐 `\tag`/`\tag*` 参数识别。
- **mathtools 小矩阵、星号对齐矩阵、文本条件分段与重叠下标**：支持 `psmallmatrix`/`bsmallmatrix`/`Bsmallmatrix`/`vsmallmatrix`/`Vsmallmatrix`、带可选 `[l|c|r]` 对齐参数的 `smallmatrix*` 与 `[pbBvV]?matrix*`、第二列为文本模式并支持内嵌 `$...$`/`\(...\)` 公式的 `cases*`/`dcases*`，以及 `\mathclap`/`\mathllap`/`\mathrlap`；行内单 `$` 定界符扫描追踪花括号与环境深度，避免拆分 `$\begin{dcases*} ... $x \ge 0$ ... \end{dcases*}$` 与 `$\text{当 $x>0$ 时}$`。非法列对齐选项与三列 `cases*` 保留源码回退。
### 公式整理与 LaTeX 转换

- **否定关系、同余间距与多词算子下标**：在公式标准化中新增 `\nmodels` / `\not\models`（`⊭`）、`\not\preceq`（`⋠`）与 `\not\succeq`（`⋡`）支持（并将 `\not` 纳入裸公式单参扫描，保留 `\text{...}`/`\verb` 原文）；修复 `\mod` 因连续细空格输出 `"mod  m"` 双空格的问题；放宽多词正体算子标签（如 `\operatorname*{arg\,max}`、`ess sup`、`lim inf`、`lim sup`）的无括号判断，并修正 `flutter_math_fork` 将 `\liminf_{n\to\infty} a_n` 等尾随下标错误包裹到整个算子外部的问题。
- **siunitx 简写单位、不确定度与斜线字面单位**：支持 `\m`、`\s`、`\celsius`、`\GHz`、`\uF`、`\mA`、`\kohm`、`\kPa`、`\MPa`、`\GPa`、`\mL`、`\angstrom` 等常用简写宏（阻止重复前缀如 `\kilo\kohm`）、宏单位后 `^2`/`^{-3}` 幂次、显式 `+-`/`\pm` 不确定度（含科学计数法并按规范加括号），以及无点号的有界斜线字面单位（如 `\qty{0.10}{mol/L}`、`m/s^2`、`J/(mol K)`）。`\num{1.23(4)}` 与点号单位 `\SI{9.81}{m.s^{-2}}` 仍保留原文回退。
- **反向映射、左波浪箭头、等价否定与双冒号比例宏**：支持 `\mapsfrom` / `\longmapsfrom` → `↤`、`\leftsquigarrow` → `⇜`、`\napprox` → `≉`、`\nsimeq` → `≄`、`\nequiv` → `≢`、`\Colon` → `∷`，并修正 `\ncong` 被上游映射为 `≆` 的码位问题，与 `\not\cong` 统一输出标准全等否定 `≇`（`U+2247`）；上述别名不改写 `\verb`/`\verb*` 同行定界内容以及 `\text`/`\textrm`/`\textbf`/`\textit`/`\texttt`/`\textnormal`/`\textsf`/`\textup`/`\textmd`/`\mbox`/`\hbox`/`\fbox` 花括号内原文。
- **电化学原电池图示、罗马数字氧化态与扩展相态记号**：`mhchem` `\ce{...}` 转换支持顶层相界竖线 `|`、盐桥双竖线 `||` 与共相逗号 `,`，元素级花括号罗马数字/零价氧化态（`^{0}`、`^{[+-]?I..IX}`，并兼容络合物尾随电荷），以及 `cr`/`cd`/`fl`/`lc`/`vit`/`am`/`sln`/`ads`/`mon`/`pol`/`sat.`/`conc.`/`dil.`/`graphite`/`diamond` 等扩展相态与带浓度、压强、温度和 pH 参数的相态修饰；液接界 `:`/`⋮`、自由基离子 `O2^.-`、偏置平衡箭头 `<=>>`/`<<=>` 与核素前置上下标仍保守保留原文。
- **`gensymb`、`xfrac`、`units.sty` 与标准态宏**：在 `normalizeCourseLatex` 中支持 `\AA`/`\angstrom`（`Å`）、`\celsius`/`\textcelsius`（`°C`）、`\fahrenheit`/`\textfahrenheit`（`°F`）、`\ohm`/`\textohm`（`Ω`）、`\micro`/`\textmu`/`\upmu`（`μ`）、`\textdegree`（`°`）、`\perthousand`/`\permil`/`\textperthousand`（`‰`）与 `\plimsoll`/`\standardstate`（`⊖`），并在非 `\texttt` 文本盒中转写 `\AA`、`\textcelsius`、`\textfahrenheit`、`\textohm`、`\textmu`、`\textdegree`、`\textperthousand` 这 7 个常用文本单位宏（跳过 `\verb`、`\texttt` 及课程参数宏内部，含带可选 `[...]` 的 `siunitx` 宏）；支持 `\nicefrac`/`\sfrac`（拒绝可选 `[...]` 并保持裸除法分子/分母操作数分组）以及 `units.sty` 的 `\unit[val]{u}` 与 `\unitfrac[val]{num}{den}` / `\unitfrac{num}{den}`（支持点乘单位与传统单位宏归一化并委托 `siunitx` 校验；无 `[val]` 的 `\unit{u}` 仍严格沿用 `siunitx` 语法，非法选项与歧义单位保留原文，带可选 `[...]` 的 `\SI`/`\qty`/`\si`/`\num` 整段原样保留）。
- **`amsmath` `\genfrac`、斯特林数与 `\atop` 无分数线堆叠**：在 `normalizeCourseLatex` 中规范化 6 参数 `\genfrac{L}{R}{bar}{style}{num}{den}`（支持空线宽默认值、零/正尺寸校验、0–3 字号样式与常用对称/非对称/单侧定界符，同步修复 `Math.tex` 实时预览回退）；在 `latex_ast.dart` 中支持第一/二类斯特林数（`{n \brack k}`、`{n \brace k}` 及等价 `\genfrac`）、带竖线/双竖线/尖括号/取整括号及单侧定界符的无分数线堆叠，以及无定界符 `{a \atop b}`（正文输出 `⟦ matrix: a ; b ⟧`，上下标内输出 `a, b` 与 `\substack` 一致），保留 `\genfrac{(}{)}{0pt}{}{n}{k}` 与 `\binom{n}{k}` 的现有 `C(n, k)` 语义，并在 `latex.dart` 补齐裸行内 6 参数 `\genfrac` Arity 与紧邻斜线保护。
- **`amsmath` 极限算子变体与 `\mathscr` 花体大写字母**：在 `normalizeCourseLatex` 中支持 `\varliminf`、`\varlimsup`、`\injlim`、`\projlim`、`\varinjlim`、`\varprojlim`（按后续 `\limits`/`\nolimits`/上下标隔离作用域，避免 `\operatorname*` 下标错挂并同步修复 `Math.tex` 预览）；在 `latex_ast.dart` 中让 `Script` 字体族复用现有 `calligraphicCapitals` 手写花体回退链（同步修复 `\mathscr{A..Z}` 与公式内直写 Unicode `ℬℰℱℋℐℒℳℛ`），去除 `(lim)̲`/`(lim)̄`/`lim_(→)`/`lim_(←)` 外层冗余括号，并在 `latex.dart` 补齐裸行内 `mathscr` Arity。
- **相角、宽下标求和、双侧算子脚标与算法伪代码过程宏**：在 `normalizeCourseLatex`（新增有界递归深度与 `_argument` 内 `\verb` 跳过）中支持 `\phase{...}`（`steinmetz`，按顶层加减运算符自动补括号）、`\smashoperator[l|r|lr|rl]{...}`（`mathtools`）、`\sideset{pre}{post}\op`（`amsmath`，支持撇号与双侧上下标及大算子校验）以及 `\textproc{Name}`/`\Call{Name}{Args}`（`algorithmicx`/`algpseudocode`，支持嵌套调用并限制过程名安全字符集），并在 `app/lib/utils/latex.dart` 补齐裸行内扫描 Arity 与可选/尾随算子参数边界。
- **`systeme` 与 `spalign` 线性方程组及矩阵宏包**：新增 `app/lib/utils/linear_systems_latex.dart` 并接入 `normalizeCourseLatex` 与裸文本扫描，支持 `\systeme`/`\systeme*`（自动或 `[sort]` 排序线性左端项，非线性/函数项安全保留原序，支持 `@` 标注、`\sysautonum`、`\syssep`、`\syssubstitute` 及 `\sysdelim`）与 `\spalignmat`、`\spaligndet`、`\spalignaugmat`、`\spalignaugmatn`、`\spalignvec`、`\spalignsys`、`\spalignarray` 及 `\spaligndelims`；支持跨公式状态传播、失败回滚、独立声明行清理与 `%` 注释忽略，并遵循 32×32 行列上限与字面文本保护。
- **LaTeX 导言区宏定义与文档封装提取**：新增 `app/lib/utils/preamble_latex.dart`（接入 `prepareHandwritingText`、`prepareHandwritingTextDetailed`、`convertLatex` 与 `convertLatexDetailed` 且避免二次提取），在保护代码块、`\verb`/`\verb*`、数学环境、字面文本命令、注释行与公式内局部宏作用域的前提下，将文档级 `\newcommand`/`\renewcommand`/`\providecommand`（支持无参、多参、星号、无花括号目标与可选默认参数）、`\DeclareMathOperator`/`\DeclareMathOperator*` 编译为临时宏包规则供全文公式复用；同时剥离 `\documentclass`/`\usepackage`/`\RequirePackage`，解包成对顶层 `\begin{document}`/`\end{document}` 并在存在成对文档环境或 `\maketitle` 时展开 `\title`/`\author`/`\date`/`\maketitle`。循环定义、导言区内冲突重复定义、越界占位符、保留命令与未闭合文档环境均保守保留原文。
- **LaTeX 文档列表、定理证明环境与章节标题归一化**：新增 `document_latex.dart`，在启用公式转换的整理管线与 `convertLatex` 中解包 `\section`/`\subsection`/`\subsubsection`/`\paragraph`（含 `*` 与可选短标题、尾随 `\label`）、`enumerate`/`itemize`/`description` 列表（支持 4 层嵌套、短模板与受限 `enumitem` 选项、自定义 `\item[...]` 不计号及 Pandoc `\tightlist`）、常见定理类与 `proof`/`solution`/`answer` 环境（自动补 `□` 并避免显式 `\qed`/`\qedhere` 或子证明重复），以及 `center`/`quote`/`quotation`/`flushleft` 与 `\noindent`/`\par`；保护代码块、`\verb`、`verbatim`、`\texttt`、数学区间与正文百分号，不合法或超限结构保守保留原文。
- **LaTeX 散文交叉引用、文献引用、脚注与防断行波浪符**：新增 `app/lib/utils/prose_latex.dart` 并在 `_convertText` 入口调用 `normalizeProseLatex`，支持 `\eqref`/`\ref`/`\ref*`/`\pageref`/`\autoref`/`\nameref`/`\cref`/`\Cref`（结合同文档 `\tag`–`\label` 预关联、学术前缀解析、多键合并与前文类别词防重复）、`\cite`/`\citep`/`\citet`/`\citealt`/`\citealp`/`\citeauthor`/`\citeyear`/`\parencite`/`\textcite`/`\autocite`/`\nocite`（含单/双可选注记）、正文 `\footnote`/`\footnotetext`（中英文括号注记、句号去重并保留内部公式/引用转写；数学 `\text*` 盒内不展开脚注）、`\url`/`\href`、散文徽标与符号（`\LaTeX`、`\LaTeXe`、`\TeX`、`\S`、`\P`、`\copyright`/`\textcopyright`、`\textregistered`、`\texttrademark`、`\euro`/`\texteuro`、`\pounds`/`\textsterling`、`\yen`/`\textyen`、`\dag`/`\textdagger`、`\ddag`/`\textdaggerdbl`、`\textellipsis`）以及正文防断行 `~`（含紧邻数学片段与零参符号/徽标情形）转为空格，同时严格保护数值区间（如 `0~1`）、路径（`~/...`）、URL、代码块、行内反引号、`\verb`、`\texttt` 与现有内部占位符（`\uFDD0`/`\u2420`/转义 `\u2063`）。
- **算法伪代码环境转写**：支持 `algorithm`/`algorithm*` 浮动外壳与 `algorithmic`（兼容 `algpseudocode` 驼峰命令及旧式全大写命令）环境转写为带行号（`[step]`）、全角缩进层级与 `//` 注释的手写伪代码，并展开语句与行内公式中的 `\Call`、`\textproc`、`\textsc`、`\Return` 及逻辑关键词宏；代码块、`\verb`、数学字面量及不闭合/不匹配或 `algorithm2e` 等不支持写法保持原文。

## v1.28.0 (2026-12-22)

### 新手引导与实拍纸体验

- **实拍作业纸新手教程前置与入口增强**：将「用自己拍的作业纸，怎么写得像真的？」5 步可点击教程前置到新手教程第一屏，支持从教程直达「纸张」「字体排版」「笔迹」面板及「框选书写区域」；宽屏顶栏与空编辑态冷启动的「新手教程」入口更醒目。
- **清晰化横线对齐与通俗参数说明**：将中文按钮「不满意排版？」更名为「对齐横线与区域」；用更直白的日常语言补齐上传底纸前的拍纸小贴士、上传后的预览引导，以及「排版预设」「字迹滤镜」「笔迹扰动」「PNG 成稿柔化」与「透明 PNG」的说明，明确区分「字迹浓淡」与「透明 PNG」。
- **无损一键调自然**：上传纸张背景后与新手教程卡片提供「一键调自然 / 一键调成自然手写」（切换为作业笔记、浓淡 82%、边缘柔化 0.6 px、书写节奏 40%、光学字距 50%、字形变化 55%），严格保留已对齐的纸张尺寸、边距、行距与所选字体，并支持一键撤销。

### 作业排版与整理文本

- **整理文本题号与裸公式整理**：非图片 Markdown 链接剥离仅作用于真实链接目标，不再误吞 `[图片](7)`、`[图片](2)` 等括号题号，并清理行首复制残留的 `[图片]` 占位符；修复隐式乘积上标（如 `xe^{-x}`）、单侧极限上标（如 `0^+`）源码泄漏，折叠 `\,` / `\quad` 产生的多余空格、分离相邻算子（如 `\ln\cos x`），过滤 `aligned`/`gather` 末尾空行并保留推导续行行首的 `+`/`-` 符号。
- **作业笔记开箱断行与层级优化**：作业笔记模式（`LayoutStyle::Homework`）引入子句 > 词边界 > 公式关系符的分级断行优先级，避免将短公式、函数表达（如 `cos x`）与单侧极限从中间拆行，并保持一元负号与操作数一体、中文括号注释逐字自然排版；同步启用横线纸单行纵向适配消除冗余空横线，优化默认留白与版心宽度，补齐 `习题`/`例` 标题、`解：`/`证明：` 悬挂对齐、多步 `=` 推导缩进与 `·` 分情况层级（标准排版模式行为不变）。

## v1.27.1 (2026-12-21)

### 修复

- **裸 LaTeX 公式解析**：修复无定界符公式中含减号、斜线或花括号（如 `1-\frac{...}{...}`、`2-\sqrt{...}`、`x-1\sim`、`-t/2`）被误判为文件路径导致整行或局部源码外露的问题；支持混合正文中的 `\lim\limits_{...}`、带命令或嵌套花括号的裸上下标（如 `1^\infty`、`2^{\frac{1}{x}}`），并去除 `\cot^2`、`\csc^2`、`\sec^2` 等三角算子幂的多余括号，同时保持常规路径与历史解析兼容。

## v1.27.0 (2026-12-21)

### 书写质感与排版

- **汉字结构变化**：新增可调选项（默认关闭），可在工作台笔迹扰动设置或 MCP 中调整正文汉字内部的宽窄与重心。
- **连续书写节奏**（`writing_rhythm`）：新增 0–100 强度设置（默认关闭）。在断行后的连续汉字中，基线和字距一起缓慢收放；遇到标点、其他文字或换行后重新起笔。
- **光学字距**（`optical_spacing`）：新增 0–100 强度设置（默认关闭）。根据相邻字形每行实际墨迹的边缘和留白调整中文、常见句读标点、中英文开闭括号/引号/书名号以及中英文交界处的间隔，减少句读与括号周围的过大留白。
- **手绘格线**（`hand_drawn_tables`）：工作台「笔迹」新增开关（默认关闭），可为 Markdown 表格的实线添加手绘弧度和笔压变化，保留原有交点和单元格位置。

### 数学、电路与流程图

- **电表符号**：伏安法测电阻等电路题可在 CircuiTikZ 中使用 `to[ammeter]` 和 `to[voltmeter]`，手写预览与 MCP 导出中的 A、V 表头随支路接线，字母保持正立。
- **化学平衡箭头**：无条件化学平衡箭头 `⇌`、`⇋` 与带条件反应式共用手写笔路，工整和潦草模式均保留上下箭头的方向。
- **希腊字母 `κ`、`ϰ`**：工整模式下，李国夫手写体与缺字字体的 `κ`、`ϰ` 按正文笔宽补写；变体在两臂相交处回环，小字号改用开口写法。
- **微积分符号**：工整与潦草模式的 `∇`、`∂`、`ℏ` 按纸张字体的笔宽和字高书写，分式、上下标沿用局部字号。
- **椭圆流程图节点**：算法流程图支持用 `node[ellipse]` 绘制手写开始框和结束框，椭圆按标签宽高留白，斜向箭头停在框线上。
- **函数作图**：支持在同一手绘坐标系中绘制常数、一次和二次函数，可在正文或 MCP 的 `save_section` 中使用 [函数图示例](https://github.com/SXP-Simon/Panache/blob/v1.27.0/docs/math-support.md#函数图)，不支持的表达式整段保留原文。
- **混排与旧稿兼容**：同一份稿件可混排电表、椭圆流程图、函数图和上述手写符号。重新打开已精调的旧稿时，按保存时的规则绘制图形和符号，保留调整位置。

### 工作台与报错体验

- **分栏宽度调整**：宽屏工作台可拖动编辑区与预览之间的分隔条，调整文字和设置面板的宽度。松手后在本机记住栏宽，双击恢复默认；聚焦分隔条后也可用左右方向键调整，按 Enter 复位。
- **透明 PNG 裁切导出**：开启「透明 PNG（仅保留墨迹）」并刷新预览后，可选「裁去留白另存」，按当前页精调后的墨迹范围另存 PNG（四周最多保留 4 像素透明边距）。原稿、整页保存及 PDF 和 ZIP 导出保持不变。
- **参数校验报错细化**：当行距小于字号、字间距过小、参数超出允许范围，或纸张宽高不足以容纳当前边距和字号/行距时，前端和引擎会明确指明具体参数名称、当前值与有效范围，不再仅提示笼统的「参数超出范围」。

### 文档与安装入口

- 中英文 README 将下载表前置到工作台预览下方；Arch Linux 用户可在 README 和发布页找到社区维护的 AUR 包 `panache-app`。

## v1.26.0 (2026-12-11)

### 下载哪个安装包

打开 [本版发布页](https://github.com/SXP-Simon/Panache/releases/tag/v1.26.0)，展开 **Assets（资源）**，按设备选择文件名结尾与下表一致的安装包。

| 你的设备 | 安装包文件名结尾 |
| --- | --- |
| Windows 电脑（Intel 或 AMD，64 位） | `windows-x64.zip` |
| Mac（Apple M 系列芯片） | `macos-arm64.zip` |
| Linux 电脑（Intel 或 AMD，64 位） | `linux-x64.tar.gz` |
| 大多数安卓手机和平板 | `android-arm64-v8a.apk` |
| x86_64 安卓设备或模拟器 | `android-x86_64.apk` |

Windows、Mac 和 Linux 用户先解压，再从解压后的文件夹启动 Panache。安卓用户下载并打开 `.apk` 安装。不确定 Mac 的芯片时，可在「苹果菜单 → 关于本机」查看。

### 更新内容

- 桌面 MCP 支持直接导入本机 PDF 和 Word `.docx` 为手写稿。部分内容无法导入时先请用户确认，建稿后可用现有工具预览和导出。编辑导入节时保留公式、字面符号和题图。
- 移动端导入文档超出文件大小、PDF 页数或提取字符限制时，显示具体上限和处理办法。
- PDF 的混合扫描内容可能遗漏时先确认。分块扫描按同页可见图像覆盖范围判断，用户可改用原页填写。跨栏标题前后的双栏正文分别整理阅读顺序。
- Word 按段落样式绑定的标题和引用命名编号样式的列表保留多级自动编号，法律编号按十进制显示；无法导入的附加正文和专用字体符号给出提示。
- Android 文档选档读取失败时可从系统「文件」重选，取消保留草稿。
- 矩阵、行列式和分段函数的括号沿用正文采样笔宽及现有数学笔路；工整模式的根号转折、长顶线和分数线保留连续笔势，短线保持稳定。有效精调记录沿用旧笔迹和坐标。
- PDF 文字层中的常见指数和化学下标会结合基数位置保留为脚标，避免小字号指数被重排成独立一行。
- 修复斜线分式的分母上下标绑定，`m/s^{2}` 保持为每平方秒，显式 `(m/s)^{2}` 仍作用于整个分式；已有精调稿沿用保存时的脚标规则与笔迹。
- 简化 PDF 导入选项；扫描件可直接转入原页填写，Word 部分插图缺失时先确认再替换草稿，并为旧 `.doc` 提供转换提示。
- PDF 双栏识别兼顾常见窄栏距、中文短句和栏内局部表格；无文字层使用独立错误码以便切换原页填写。
- Word 内嵌题图可按正文顺序进入手写渲染，覆盖 DrawingML、VML 及脚注图片；无法保留的插图返回结构化提示，限制解码内存与重复引用开销。
- 修复 Word 理工科公式的组合数、分段函数、矩阵空项、函数与求和范围、向量和上下标注；隐藏占位不再泄漏或拼接数字。嵌套公式超出正文额度时有界退出。
- 改进 Word 正文导入，保留段落与表格的原始顺序、嵌套表格、列表编号、修订结果、文本框、脚注尾注和常见 Office 数学公式。
- 改进 PDF 文字层导入的分栏阅读顺序、旋转文字、嵌套内容和重复文字处理；无文字层的扫描件给出导入提示并保留当前草稿。
- 实线、虚线和双线答案框沿带轻微转折的笔路书写，保留框内留白和虚线、双线之间的间距。已有精调稿沿用保存时的边框笔迹。
- 更正 MCP 工作流程指南中的工具数量，说明实验工具开关以及宿主如何按需加载工具定义。

## v1.25.0 (2026-12-07)

### 数学手写笔形

- 在应用的「字体选择 → 数学符号笔形」可选「工整」或「潦草」。工整是默认值，适合讲义和誊写。潦草适合速记和演算，∃、Σ、积分和希腊字母沿各自的笔路书写，连写时起收笔会有轻微变化。ξ、ζ、ν 单独写或进入公式时都保留可辨的折返，小字号下的 β、π 留出辨认笔画的空隙。
- 两种根号都按根内文字取笔宽。工整模式的根钩和顶线衔接一致，潦草模式从短钩折回上升并连写到顶线。长分数线带起笔、行笔和收笔变化，较短的横线保持平稳。嵌套分式用分数线的长度区分层级，嵌套根式按实际墨迹留出间距。[同题笔迹和整页对照](https://github.com/SXP-Simon/Panache/pull/110)
- MCP 会提示代理为讲义选 `neat`（默认），为速记选 `loose`。建稿用 `save_section.style.math_writing_style`，改稿用 `tune_handwriting.changes.math_writing_style`。模式与整稿笔画粗细分别设置，建稿也可传 `style.ink_thickness`。应用可在「字迹滤镜 → 笔画粗细」同时调整正文和公式的轻重。

### 公式整理与旧稿

- 从聊天复制的极限和求和写法，例如 `lim _n→∞`、`lim n→∞` 和 `∑(k=1)ⁿ`，经「整理文本」后保留上下限。多行 TeX 即使带重复转义，也会保留极限、求和、代入竖线的下标和推导分行。
- 修复斜线紧邻 LaTeX 分式时的分组。比如 `a/\frac{b}{c}` 会把整个 b/c 放在分母，乘在分式旁边的项也会留在分式外。
- 分式、根式和希腊字形调整后，带有效精调记录的旧稿仍沿用原来的布局、字形和调整位置。切换模式时，精调按对应的布局生效。

## v1.24.1 (2026-12-04)

### 工作台与即时预览

- 预览队列限流结束后，即时预览会自动重试。等待期间点过手动预览，或一直按住排版滑块，都能在队列恢复后看到更新。继续改稿时，旧稿的报错和上一次松开滑块触发的预览都不会覆盖当前稿件。
- 整理 Markdown 后，可以交替使用工具栏和键盘快捷键撤销、重做。预览会跟随编辑器，代码中的公式等标记仍按原文显示。
- 即时预览读取结果时可以继续插入分页符。打开文件选择器的同时点击预览、导出 PDF 或 ZIP 时，工作台会优先处理文件选择，避免导出完成后错过保存窗口。

### 聊天公式整理与诊断

- 从聊天中复制分部积分等多行推导后，「整理文本」能还原重复转义的行内公式、块公式和 TeX 命令，保留微分前的间距、推导换行，以及矩阵和数组的行列。
- 只有等式、没有条件列的分段方程也能保留左大括号。通过 MCP 建稿时，分段方程中的嵌套分式可以正常整理和导出。
- 排查粘贴问题时，可在工作台或 MCP 启用 `PANACHE_TRACE_TEXT`，逐字符对照整理前后的完整文本。全文记录默认关闭。[启用方式与日志位置](https://github.com/SXP-Simon/Panache/blob/ff679e01/app/README.md#文本整理诊断)

## v1.24.0 (2026-12-03)

### 工作台与即时预览

- 字号、行距和字距都可以用滑块调节，也可以输入精确数值。开启即时预览后，拖动时先看当前页的效果，松手后按选定范围重新分页。
- 粘贴新稿后，即使即时预览正在渲染，也可以打开「整理文本」并应用。整理完成后，预览会更新为新稿。

### Markdown、公式与电路

- 同一页可以同时展示电路和它的 TeX 源码。整理 Markdown 后，行内代码和围栏代码保留字面内容，其中的公式、电路、插图标记和分页符都会照抄。编辑器按屏幕上的文字计算光标、字数和精调选区，复制时保留可见的代码边界。开启英文词距后，含代码的表格也能保持原列数。
- 从聊天中粘贴公式时，「整理文本」能识别重复转义的成对块公式定界符，保留 Unicode 求和符号的上下限，并修复整行公式被误当作换行间距移除的问题。
- 小字号下，直接嵌套的两层根号顶线接触时会自动拉开。正文与公式中的 43 个集合记号按所选字体书写，包括花括号、并交和集合关系符。李国夫手写体使用采样笔迹，其他字体优先使用原生字形，小字号的双弧和双横之间保留间距。
- 电路标签支持 `\qty`、`\unit` 以及单位中的 `µ`、`Ω` 和显式 `\mu`，常用单位写法不会让整张电路退回源码。正体微单位中的命令分隔空格会被忽略，例如 `\mathrm{\mu F}` 显示为 `μF`，显式指定的空格仍会保留。带有效精调记录的旧稿沿用原布局和字形位置。

### MCP 建稿与精调

- 建稿时可以直接选择透明字样并导出 PNG。上传底图后，可按艺术创作、清晰笔记或实拍纸选择处理方式。清晰横线纸上的笔记默认使用较稳定的字形，可通过 `style.relaxed_handwriting=true` 增加大小和倾斜变化。对有明显透视、阴影或焦差的照片，保留逐行和局部复核。
- 正文中夹有 Markdown 代码时，也可以通过 MCP 按原文核对并移动指定字形。

### 官网导览

- 首页新增滚动导览和真实样张，依次演示写作、字体、配色、TeX 扩展包、照片底纸、导出和连接 AI。滚轮、触控和方向键可以逐步浏览，开启系统「减少动态效果」时会关闭动画。[访问官网](https://heliannuits.me/Panache/)

## v1.23.0 (2026-12-02)

### 工作台与字体

- 「应用设置 → 主题配色」新增「靛蓝赤铜」和「琥珀石青」，均适配深浅模式。原生启动页分别提示引擎启动和工作台载入，启动失败可直接重试。
- 生成预览和导出文件时，进度条跟随引擎上报的进度。引擎完成后会继续提示正在读取结果，直到预览或文件可用。PDF 翻页等待时显示目标页码。
- 字体排版新增可编辑的实时笔迹样张。在字体选择画廊中，可以用同一句话对比内置、导入和英文字体。

### 公式与 TeX 扩展包

- 工作台新增 TeX 扩展包管理器，可按学科筛选、查看公式样张、编辑宏与绘图规则，并导入或导出包。演练场可以对照公式预览与真实手写效果。文本整理和公式预览共用草稿中的包定义，重新打开稿件时沿用原来的规则。
- 默认启用十个内置包，涵盖工程单位、热化学与电化学、电路与信号处理、量子与张量记号等内容。自定义规则支持带上下标注的反应箭头、单线或双线边框，以及可嵌套的上下标注。
- 包作者可用 JSON Schema 补全字段，用零依赖 Python CLI 检查规则和跨包冲突。管理器内提供中英文指南与可复制的 AI 编写提示。[扩展包指南与三个可导入示例](https://github.com/SXP-Simon/Panache/blob/v1.23.0/docs/tex-packages.md)
- 正文、公式和电路标签优先采用主字体的希腊字形。常用变量、单位和 θ/ϑ、φ/ϕ 等变体缺字时，按主字体笔迹补绘；随包李国夫手写体也对这组字符采用笔绘。已有精调键的旧稿保留原来的字形与位置。

### 照片排版、精调与导出

- 手工标定横线纸后，正文从实测线端开始，编号保留小缩进；弯曲横线可以补充中间测点。整页复查可逐行查看起笔位置、字高与下方横线的间距，也可核对流程图四角所在的格子。
- 倾斜表格压住下方正文时自动避让，轻触表框时保持原位置。已有精调记录的稿件保留原布局。已建立纸面投影的照片稿可让新增笔迹随局部纸色或两点柔化设置变化，默认关闭。
- 正文、公式和图表在缩放、旋转时保留笔画边缘的灰度，改善细笔和斜线的锯齿。透明 PNG 的预览、复制、保存与 ZIP 导出保留一致的彩色边缘。精调拖动字块时只重绘受影响区域，减少重复采样与内存分配。
- 新版精调稿可在上一版继续调整位置和角度。旧版重存后再升级，也可恢复原布局与透明度渐变，并保留旧版最后一次字块调整。

### MCP 写稿、复查与交付

- 新稿默认启用内置 TeX 包，也可选用配置中的自定义包。可按中英文学科词、包 ID 或命令查写法，续写沿用稿件保存的定义。保存含公式或 TeX 命令的节后，可从回执进入局部验收。
- 作业经验支持按题面或主题跨会话检索。导出时可记录实际采用的经验 ID，按文件和版本追溯。检索与验证可识别行内公式、根式和分式，并提示核对细分标签的适用范围。
- PDF 导出回执逐页核对本次成品与同版整页检查单的像素。从透明预览转为含底纸 PDF 时会说明比对范围；纯文本经验回执最多列出四页引用。复杂标记阻止局部文本替换时，首次返回即给出恢复方法。
- 实验性多轮选稿可记录候选稿、预览证据与取舍，按选定版本导出。报告区分首次交付即匹配和后续才匹配，并支持独立稿件的配对对照。设置 `PANACHE_MCP_RSI=1` 可启用。

## v1.22.0 (2026-11-27)

### 照片作业与手写排版

- 作业模式默认优先采用李国夫手写体，并给字形加上轻微变化。可在同一张原纸、同一处正文上比较当前字体和最多两款备选，再应用选中的字体。上传底纸后，工作台纸张设置会显示照片中的制造商、设备型号、镜头和 ISO。
- 在照片上指定一行的起止点，`natural_line` 会沿基线等比排字，短行自然留白。原生流程图的节点标签沿用正文字体，框线和箭杆按正文笔宽绘制；新作业的嵌入图可沿用正文用墨。复查能并排查看图与附近文字的原尺寸笔迹，也能对照图框四边与纸面方向，连同标签、箭头一起校正透视。[两张实拍作业与局部对照](https://github.com/SXP-Simon/Panache/pull/68)
- 在工作台的「纸张 → PNG 成稿柔化」中，可选清晰、均匀或两点渐变。切换档位时复用同一份笔迹，便于比较页首柔化和下方细字。MCP 支持用同组参数预览原尺寸裁区并导出 ZIP。精修后可直接导出 PDF，即使 PNG 渐变的两个端点暂时重合，也能保留字形调整。

### 用 MCP 写稿、复查与交付

- 可以先看指定用途的小样，再沿用选中的稿件版本。支持按字体家族名搜索内置字体；替换字体文件后，用 `fresh=true` 可重新渲染指定页。试验性的 `replace_section_text` 支持替换符合条件的独立正文行，无需重传节内图片。按编号调字时可传 `expected_texts` 核对原字，避免改错位置。
- 在稿件中直接或按组调参，可读回指定笔迹参数修改前后的有效值。等值设置会保留版本和手摆位置；需要保留精修时可传 `preserve_local_adjustments=true`。照片复查还会给出用于比较当地印字、手写墨色和边缘柔化的裁区。
- 多节稿导出会列出缺少整页复查的节和页。ZIP 回执会报告成品像素与最近检查单的匹配情况；启用导出柔化时会单独标明比对范围。可按版本、节、页或检查单编号找回历史记录，也可查某段补记加入前的末页。回执注明首次归档版本，以及末页是否来自重新分页。`PANACHE_MCP_PRESERVE_REVIEWS=1` 可在改稿和打印时保留已有检查记录。
- 支持附件的 MCP 客户端可用 `include_file=true` 随回复取得不超过 512 KiB 的完整 PDF 或 ZIP。较大文件保存在运行 Panache 的电脑上，回执注明取件位置。

### Linux 桌面版

- Linux x64 安装包改用 Ubuntu 24.04 构建，修复 v1.21.0 随包渲染服务和 MCP 在 Debian 13 上因要求 `GLIBC_2.43` 而无法启动的问题。发布流程会检查包内程序的 glibc 要求，并用随包 MCP 试跑预览和导出。

## v1.21.0 (2026-11-24)

- 在「关于与反馈 → 支持作者」可查看随应用提供的微信赞赏码。官网首页也可直接扫码支持 Simon。

- 桌面更新恢复时，若系统拒绝退出，助手释放后会显示“重新启动”，可直接重试。Windows 在窗口启动和销毁期间也能处理系统字体通知，调试控制台只会重定向成功打开的输出流。
- Android 更换 Activity 时会结束原宿主上的安装校验，离开前发出的权限请求不会在新宿主上触发安装。
- 不完整的电路数学标签会随原文保留。整理 Markdown 时，原文中的私用区字符和已配对的行内代码会保留，前面单独出现的反引号不影响后面的代码段。化学式的非零分母无论长度都按原数字转写。实时预览开启时，文本整理完成后会自动生成整理后的草稿。

- 内部重构涵盖工作台的文本整理、设置、预览和主题，桌面更新助手，以及 Rust 引擎的文档提取、段落换行、字形绘制与导出。HTTP、移动端和 MCP 的请求处理与后台任务分别归入对应模块。物理公式参数、LaTeX 节点输出和 Markdown 表格分隔各有独立入口。HTTP 任务存储统一管理下载租约，直到最后一个下载响应释放才允许清理成品。

- 纸张设置只在已上传底纸时显示「底纸拍摄设备」。展开填写后可继续向下滚动到页边距。

- MCP 续稿时可按节和评语来源筛选历史。用 `read_section(view="trajectory", section=2, feedback_origin="user_quote")` 可直接找回第 2 节记录的用户原话、关联版本和复盘 ID。轨迹支持用游标续读，翻页时补录的评语会在下一轮查询中出现。

## v1.20.0 (2026-11-23)

### PDF 与字体

- 导入 PDF 时，选「提取纯文字」可重新分页；选「按原页排手写」可保留分栏和表格，点按原行修改文字；选「在原页上填字」可在表单或扫描件上拖出矩形填写。难以可靠替换的文字会保留在底图。两种原页模式都需在关闭前导出，成品是按原打印尺寸生成的图片 PDF，文字无法搜索或复制。[界面与两页 PDF 样例](https://github.com/SXP-Simon/Panache/pull/15)
- 使用桌面自带引擎时，在「字体排版 → 本机字体库」按名称搜索已安装字体。要批量添加，打开「我的字体」文件夹，复制字体后刷新。Web 和移动端可用「从文件导入字体」。
- 本地 MCP 与桌面共享字体目录。用 `list_fonts(source="system", query="楷", limit=8)` 搜索，把 `entries[].id` 交给建稿的 `style.font` 或调稿的 `changes.font`。新稿的英文和数字默认跟随主字体。选用的个人或系统字体随稿保存，移走源文件后仍可预览旧版。

### 用 MCP 校准、复查与回看手稿

- 整页写偏时，用 `tune_handwriting(paper_guides=…)` 在原稿上重设参考线。只有一栏或几个字偏移时，用 `preview_handwriting(view="layout", region=…)` 圈选，再用 `adjust_glyphs` 的 `place_center` 移动，或用 `target_quad` 把字块放进纸面上的四个目标角。
- 导出前，用 `preview_handwriting(view="review")` 对照底纸、成品和参考线叠图，检查墨迹是否可见、指定区域以外是否有变化。传入 `region` 和 `compare_revision` 可放大同一区域对照两版。导出时会提示当前版本已复查的页面。
- 用 `annotate_review` 分别记录用户原话和模型观察；下次用 `read_section(view="trajectory")` 找回各版的修改理由和逐页复查结果。需要腾出空间时，先用 `storage_usage` 查用量，再用 `plan_cleanup` 预览、`apply_cleanup` 清理选中的废弃临时文件。已交付的 PDF、ZIP 和稿件历史都会保留。[MCP 工具与用法](https://github.com/SXP-Simon/Panache/blob/v1.20.0/crates/panache-mcp/README.md)

### 纸张、排版与导出

- 要把手写字叠在其他图片上，在「纸张」打开「透明 PNG（仅保留墨迹）」并刷新预览，再保存单页 PNG 或导出整稿图片 ZIP。MCP 可设置 `transparent_background`。半透明墨迹和精修会保留，PDF 仍带原底纸。
- 底纸照片中的相机与曝光信息会写入单页 PNG、ZIP 内每页的 EXIF，以及 PDF 属性的「主题」。缺失的制造商、机型、镜头和 ISO 可在「纸张 → 底纸拍摄设备」或 MCP 的 `camera` 参数组补录，导出会标明补录项。GPS、拍摄时间、序列号和缩略图不会随文件导出。移动端快速切换底纸时，也会保留最后选定的图片。[拍摄设备与导出指南](https://github.com/SXP-Simon/Panache/blob/v1.20.0/website/content/zh/guide/preview-export.md)
- 标准排版会把行末放不下的英文整词移到下一行，让常见闭合标点跟随前文。超过一行宽度的长词仍可逐字换行，原文中的显式换行会保留。
- 手写表格的实线外角可轻微出头，流程框、箭头和电路导线可随笔迹扰动轻微弯曲。将水平、垂直和旋转扰动归零可恢复齐整线条。小字号和无格纸上旋转后的细斜线也能保持连通。[图表笔迹对照](https://github.com/SXP-Simon/Panache/pull/9)

### 构建与升级

- 修复 Windows 打包时找不到 `flutter.bat` 的问题，更新器使用同一 Flutter SDK 的 Dart。
- Rust 调用方若使用完整结构体字面量，构造 `Parameters` 时需补上 `transparent_background: false` 和 `camera: Default::default()`，构造 `EncodedInkPage` 时需补上 `camera_exif: None`。已有序列化参数可按默认值读取。
- 普通说明文档的 PR 可跳过应用构建；版本提交仍在同一 SHA 上验证 Flutter UI、Rust 后端和 Flutter Mobile 后再发布。

## v1.19.0 (2026-11-22)

- 横线纸上的原生表格和流程图按纸面方向落笔，整图不会再因随机旋转偏离纸上的横线。

- 原生流程图的边框和连线随正文字体与字号取笔宽，支持用两笔短线画出开口箭头。

- App 与 MCP 的精细编辑支持导入的手绘插图。可单独调整能分离的图内标签与框线的粗细、柔化、墨色和浓度。

- MCP 导入斜拍信纸时保留原照片，按纸上横线投影字迹和插图；客户端可查看原底纸、自定参考线，并按字形微调剪切和透视。

- AI 客户端可按组查询手写参数、用补丁调整整稿，或在单页内按字形编号精修；旧版本可复查和导出。

- 桌面版随附本地 MCP，在「应用设置 → 连接 AI 客户端」可复制配置，支持从本地图片导入纸张并识线、分节保存 Markdown、回查旧稿、按页预览和导出手写 PDF 或图片 ZIP。
- 正文中的斜线旁有空格时保留行内写法。编辑分式简写时，输入框下方会提示两种写法。

## v1.18.1 (2026-11-22)

- 移动端参数输入框可完整显示百分比、小数和单位，并适应放大字号。
- Android 应用内更新改用独立任务启动安装器，改善覆盖安装后点击「打开」的体验。
- 官网与 README 新增 48 秒展示视频和双语入门入口。[观看展示片](https://heliannuits.me/Panache/journal/ink-on-paper/)
- 本版起 Panache 采用 AGPL-3.0-only。旧版及第三方代码、算法、字体保留原有许可。

## v1.18.0 (2026-11-21)

- 鸢尾主题以花瓣紫为主色，并微调工作台底色。参数控件和选中状态跟随自定义辅助色。
- 预览区使用随主题变化的矢量占位插画，恢复鸢尾花饰。深色工作台改用半透明黑。

[正式发布于北京时间 2026-11-21 21:08](https://github.com/SXP-Simon/Panache/releases/tag/v1.18.0) · [构建源码 9f12198](https://github.com/SXP-Simon/Panache/commit/9f12198f601b4e2a698d877861c6bc1cfdbddc01)

# 上游项目历史

# [1.34.0](https://github.com/14790897/handwriting-web/compare/v1.33.1...v1.34.0) (2026-10-03)


### Features

* make the three workspace columns resizable and remembered ([#91](https://github.com/14790897/handwriting-web/issues/91)) ([316e1d8](https://github.com/14790897/handwriting-web/commit/316e1d8a81683b2bbe5bd4f16a3ca93ed2dc9da7)), closes [#c8d4e3](https://github.com/14790897/handwriting-web/issues/c8d4e3) [#9db3](https://github.com/14790897/handwriting-web/issues/9db3)

## [1.33.1](https://github.com/14790897/handwriting-web/compare/v1.33.0...v1.33.1) (2026-10-03)


### Bug Fixes

* **backend:** 钉住 opencv-python<5 修复识别接口 500，并补齐三处测试空白 ([#85](https://github.com/14790897/handwriting-web/issues/85)) ([ee8075b](https://github.com/14790897/handwriting-web/commit/ee8075b62a2080e7e9164a4f34780dc00a9f44f3))

# [1.33.0](https://github.com/14790897/handwriting-web/compare/v1.32.3...v1.33.0) (2026-10-03)


### Features

* **desktop:** 增加 macOS 打包（arm64、未签名） ([#88](https://github.com/14790897/handwriting-web/issues/88)) ([1a85571](https://github.com/14790897/handwriting-web/commit/1a85571442797a32532b307781e5d6db8cc94b39))

## [1.32.3](https://github.com/14790897/handwriting-web/compare/v1.32.2...v1.32.3) (2026-10-03)


### Bug Fixes

* **desktop:** 桌面版图标改用站点图标，并把重模块移出启动路径 ([#84](https://github.com/14790897/handwriting-web/issues/84)) ([4e05cfb](https://github.com/14790897/handwriting-web/commit/4e05cfbcb8c7400ba9c6d937f3dd3dd6c7b399e5))

## [1.32.2](https://github.com/14790897/handwriting-web/compare/v1.32.1...v1.32.2) (2026-09-29)


### Performance Improvements

* reduce first-screen load time by deferring non-critical startup work ([#63](https://github.com/14790897/handwriting-web/issues/63)) ([2cedc37](https://github.com/14790897/handwriting-web/commit/2cedc370152b240df8b955938d771f7531c3d1ac))

## [1.32.1](https://github.com/14790897/handwriting-web/compare/v1.32.0...v1.32.1) (2026-09-29)


### Bug Fixes

* **desktop:** 构建脚本里的 Python 输出强制走 UTF-8，修发版构建失败 ([#79](https://github.com/14790897/handwriting-web/issues/79)) ([739803b](https://github.com/14790897/handwriting-web/commit/739803b5cfe6bc8db862a057d64eb80134894d0e))

# [1.32.0](https://github.com/14790897/handwriting-web/compare/v1.31.0...v1.32.0) (2026-09-29)


### Features

* add a Windows desktop build (Electron shell + packaged backend) ([#78](https://github.com/14790897/handwriting-web/issues/78)) ([1c01574](https://github.com/14790897/handwriting-web/commit/1c01574cab75e94cc5797591f278b6cf010379c6))

# [1.31.0](https://github.com/14790897/handwriting-web/compare/v1.30.1...v1.31.0) (2026-09-29)


### Features

* restructure home page into a top action bar and three columns ([#77](https://github.com/14790897/handwriting-web/issues/77)) ([890eb98](https://github.com/14790897/handwriting-web/commit/890eb985c3e7a59db4cc4bd782604e394a9192ce)), closes [#0056b3](https://github.com/14790897/handwriting-web/issues/0056b3) [#003d73](https://github.com/14790897/handwriting-web/issues/003d73)

## [1.30.1](https://github.com/14790897/handwriting-web/compare/v1.30.0...v1.30.1) (2026-09-29)


### Performance Improvements

* shrink PDF exports by lowering the embedded JPEG quality ([#61](https://github.com/14790897/handwriting-web/issues/61)) ([45c9f9e](https://github.com/14790897/handwriting-web/commit/45c9f9e77ab3d3bc5fb1821f7754b00ca70fb833))

# [1.30.0](https://github.com/14790897/handwriting-web/compare/v1.29.0...v1.30.0) (2026-09-29)


### Features

* add one-click Chinese letter formatting ([#67](https://github.com/14790897/handwriting-web/issues/67)) ([f41b350](https://github.com/14790897/handwriting-web/commit/f41b350ca7be56c5f4595509058e3980a363c611)), closes [#007](https://github.com/14790897/handwriting-web/issues/007) [#0056b3](https://github.com/14790897/handwriting-web/issues/0056b3) [#003d73](https://github.com/14790897/handwriting-web/issues/003d73)

# [1.29.0](https://github.com/14790897/handwriting-web/compare/v1.28.0...v1.29.0) (2026-07-28)


### Features

* add a persistent built-in letter preset ([#68](https://github.com/14790897/handwriting-web/issues/68)) ([af7f063](https://github.com/14790897/handwriting-web/commit/af7f063b37b43f2116e646a6a2e5e0ff6ce8f78d))

# [1.28.0](https://github.com/14790897/handwriting-web/compare/v1.27.2...v1.28.0) (2026-07-28)


### Features

* add manual page breaks and right-aligned lines ([#66](https://github.com/14790897/handwriting-web/issues/66)) ([3bcc098](https://github.com/14790897/handwriting-web/commit/3bcc098e770efb30a7b756ce29c2192983f7e3b0))

## [1.27.2](https://github.com/14790897/handwriting-web/compare/v1.27.1...v1.27.2) (2026-07-27)


### Bug Fixes

* remember full preview preference ([#65](https://github.com/14790897/handwriting-web/issues/65)) ([90b79dd](https://github.com/14790897/handwriting-web/commit/90b79dd89a69eaf2d96332a5aa06ad9dd5c495ea))

## [1.27.1](https://github.com/14790897/handwriting-web/compare/v1.27.0...v1.27.1) (2026-07-27)


### Bug Fixes

* prevent closing punctuation from starting a line ([#64](https://github.com/14790897/handwriting-web/issues/64)) ([0aaff84](https://github.com/14790897/handwriting-web/commit/0aaff84fecc6904a5d0c5acc96615e8a249cf0bd))

# [1.27.0](https://github.com/14790897/handwriting-web/compare/v1.26.0...v1.27.0) (2026-05-30)


### Features

* add SW update prompt and optimize caching strategy ([6a0feab](https://github.com/14790897/handwriting-web/commit/6a0feab456d1c7e53d37b4e9925a6619b16b22ec))

# [1.26.0](https://github.com/14790897/handwriting-web/compare/v1.25.2...v1.26.0) (2026-04-25)


### Features

* integrate PWA support with Workbox and remove legacy service worker ([fc83a58](https://github.com/14790897/handwriting-web/commit/fc83a58261337622e558a33818e5877401381414))

## [1.25.2](https://github.com/14790897/handwriting-web/compare/v1.25.1...v1.25.2) (2026-04-24)


### Bug Fixes

* update URLs to point to the new domain for the handwriting generation site ([e761196](https://github.com/14790897/handwriting-web/commit/e7611969ec86a0bbf86c2ec2c15ea37cb9814634))

## [1.25.1](https://github.com/14790897/handwriting-web/compare/v1.25.0...v1.25.1) (2026-04-22)


### Bug Fixes

* ensure SPA entry file is not cached for latest resource indexing ([9c7e02e](https://github.com/14790897/handwriting-web/commit/9c7e02e46cafc16ead85219233155db927309210))

# [1.25.0](https://github.com/14790897/handwriting-web/compare/v1.24.0...v1.25.0) (2026-04-22)


### Features

* add axios-retry for automatic request retries on network errors ([6298968](https://github.com/14790897/handwriting-web/commit/6298968593935f8a0fbdc81524893e5e18fef214))

# [1.24.0](https://github.com/14790897/handwriting-web/compare/v1.23.0...v1.24.0) (2026-04-21)


### Features

* add conditional rendering for preview header based on image availability ([fc83555](https://github.com/14790897/handwriting-web/commit/fc83555ddac9068019568d458756b55107cd6ab9))

# [1.23.0](https://github.com/14790897/handwriting-web/compare/v1.22.0...v1.23.0) (2026-04-21)


### Features

* replace alert messages with Swal toast notifications for improved user experience ([23f3427](https://github.com/14790897/handwriting-web/commit/23f34279cf0f0329ba45a2d328a9e31f0e69a7a5))

# [1.22.0](https://github.com/14790897/handwriting-web/compare/v1.21.1...v1.22.0) (2026-04-21)


### Features

* add BookSplash component with splash animation and user interaction ([2aebc96](https://github.com/14790897/handwriting-web/commit/2aebc966f12fe168c56207fe67dc6e88d226ed9f))

## [1.21.1](https://github.com/14790897/handwriting-web/compare/v1.21.0...v1.21.1) (2026-04-18)


### Bug Fixes

* 类型判断错误，导致图片参数无法识别 ([1b35ce8](https://github.com/14790897/handwriting-web/commit/1b35ce8498178cae25e090dde01d88a24a15e86b))

# [1.21.0](https://github.com/14790897/handwriting-web/compare/v1.20.4...v1.21.0) (2026-04-18)


### Features

* add custom 422 error response for improved field validation feedback ([7e073d3](https://github.com/14790897/handwriting-web/commit/7e073d31c51184890e82691effda2ccbde31c4de))

## [1.20.4](https://github.com/14790897/handwriting-web/compare/v1.20.3...v1.20.4) (2026-04-18)


### Bug Fixes

* sw 有网 → 用最新代码，同时写入缓存 → 离线 → 用缓存兜底 , 解决了更新后用户无法使用新页面的问题 ([5368cd4](https://github.com/14790897/handwriting-web/commit/5368cd489805cc512518da26e92ab1c9458eea50))

## [1.20.3](https://github.com/14790897/handwriting-web/compare/v1.20.2...v1.20.3) (2026-04-17)


### Bug Fixes

* enhance PWA install prompt handling to remember user dismissal ([17a100f](https://github.com/14790897/handwriting-web/commit/17a100f9f3dac991256c75448ff996177c4a75d1))

## [1.20.2](https://github.com/14790897/handwriting-web/compare/v1.20.1...v1.20.2) (2026-04-17)


### Bug Fixes

* update Sentry integration to remove middleware type specification ([ad9dc1a](https://github.com/14790897/handwriting-web/commit/ad9dc1afdb1be11082b5c3a8382e9150412dbf4b))

## [1.20.1](https://github.com/14790897/handwriting-web/compare/v1.20.0...v1.20.1) (2026-04-17)


### Bug Fixes

* update Sentry integration to use ASGI middleware type ([8ab319f](https://github.com/14790897/handwriting-web/commit/8ab319f74403de08301943dcd0fcb633a433a731))

# [1.20.0](https://github.com/14790897/handwriting-web/compare/v1.19.0...v1.20.0) (2026-04-17)


### Features

* refactor GenerateHandwritingParams and add form dependency generator ([20991ad](https://github.com/14790897/handwriting-web/commit/20991ad8975f6915f6b744115b19d951cc5a09e6))

# [1.19.0](https://github.com/14790897/handwriting-web/compare/v1.18.4...v1.19.0) (2026-04-17)


### Bug Fixes

* use run_in_threadpool for handwrite and generate_pdf to improve concurrency ([26ab988](https://github.com/14790897/handwriting-web/commit/26ab988475be0caab17182c74e92e02b378a45d9))
* 格式验证错误 ([96ab634](https://github.com/14790897/handwriting-web/commit/96ab634811267223303914aa7ee988e74e836bca))


### Features

* add queue management for handwriting generation with active task count and user feedback and semaphore ([f93ee91](https://github.com/14790897/handwriting-web/commit/f93ee91e2f8f4d47a12debecfc4ea14be6dc45b4))
* implement SQLite task storage for cross-process task management ([f02e50b](https://github.com/14790897/handwriting-web/commit/f02e50b11177cae5de075a565d4aa04b862b138b))
* implement task management for handwriting generation with WebSocket support ([b4a8259](https://github.com/14790897/handwriting-web/commit/b4a82591ec4493becb1efa93308a22482cd8f618))

## [1.18.4](https://github.com/14790897/handwriting-web/compare/v1.18.3...v1.18.4) (2026-03-11)


### Bug Fixes

* Failed to execute 'put' on 'Cache': Request method 'POST' is unsupported ([6dbbf73](https://github.com/14790897/handwriting-web/commit/6dbbf732e6f7fbfc518641a95f64432428c5ee2a))

## [1.18.3](https://github.com/14790897/handwriting-web/compare/v1.18.2...v1.18.3) (2026-02-09)


### Bug Fixes

* clean up temp directory PDF files ([1a48070](https://github.com/14790897/handwriting-web/commit/1a4807081e85488a02dfad66388d2302015c1d73)), closes [#56](https://github.com/14790897/handwriting-web/issues/56)

## [1.18.2](https://github.com/14790897/handwriting-web/compare/v1.18.1...v1.18.2) (2025-12-26)


### Bug Fixes

* update exposed port from 5000 to 5005 in Dockerfile ([e07b8c7](https://github.com/14790897/handwriting-web/commit/e07b8c7a13cfdad97c577327685fdc1d54538e1a))

## [1.18.1](https://github.com/14790897/handwriting-web/compare/v1.18.0...v1.18.1) (2025-12-26)


### Bug Fixes

* update gunicorn binding port from 5000 to 5005 in Dockerfile ([c55a7c0](https://github.com/14790897/handwriting-web/commit/c55a7c029d5ebca53f264d39deae6cfe3859bee7))

# [1.18.0](https://github.com/14790897/handwriting-web/compare/v1.17.1...v1.18.0) (2025-12-26)


### Features

* add multi-platform support for frontend Docker images in GitHub Actions workflow ([dadcc22](https://github.com/14790897/handwriting-web/commit/dadcc2208d605d316807e7bb64140250c58754f5))

## [1.17.1](https://github.com/14790897/handwriting-web/compare/v1.17.0...v1.17.1) (2025-12-26)


### Bug Fixes

* update backend port to 5005 in app.py, docker-compose.yml, and nginx.conf ([a9bf448](https://github.com/14790897/handwriting-web/commit/a9bf4488d8e30db5b36140f229686c4e1d7ef60c))

# [1.17.0](https://github.com/14790897/handwriting-web/compare/v1.16.0...v1.17.0) (2025-12-26)


### Features

* sync font assets and update docker-compose configuration ([535170d](https://github.com/14790897/handwriting-web/commit/535170deb0c4c5270d4bfd7d0df2b62e29dfba68))

# [1.16.0](https://github.com/14790897/handwriting-web/compare/v1.15.2...v1.16.0) (2025-12-26)


### Features

* chatwoot客服 ([26f23cf](https://github.com/14790897/handwriting-web/commit/26f23cf06019a91ed894ea1d6549864f86af2bc2))

## [1.15.2](https://github.com/14790897/handwriting-web/compare/v1.15.1...v1.15.2) (2025-12-26)


### Bug Fixes

* 将字体文件直接放入后端镜像 ([4bfe2c1](https://github.com/14790897/handwriting-web/commit/4bfe2c1a068d8aa92a5fe9620635552f17be9b55))

## [1.15.1](https://github.com/14790897/handwriting-web/compare/v1.15.0...v1.15.1) (2025-12-26)


### Bug Fixes

* update backend port mappings in docker-compose and nginx configuration ([c9864cd](https://github.com/14790897/handwriting-web/commit/c9864cd00b912324b9817b21685582cb93dabd76))

# [1.15.0](https://github.com/14790897/handwriting-web/compare/v1.14.0...v1.15.0) (2025-12-26)


### Features

* add full preview toggle for development environment in HomeView ([bc4afd4](https://github.com/14790897/handwriting-web/commit/bc4afd45ded75fd201565e97ac0e59db15aff414))

# [1.14.0](https://github.com/14790897/handwriting-web/compare/v1.13.4...v1.14.0) (2025-12-26)


### Features

* add environment-based preview mode ([813406f](https://github.com/14790897/handwriting-web/commit/813406fbbb2bb0bffb2441b48be9f7f886936127))
* implement multi-page preview and update backend port to 5001 ([bc54039](https://github.com/14790897/handwriting-web/commit/bc540393298f863c6cb4e9265933528c03cddad5))
* 实现多页预览模式并优化环境配置 ([1d494fb](https://github.com/14790897/handwriting-web/commit/1d494fbe6c6a843d575df33a9cc2fb355be1b640))

## [1.13.4](https://github.com/14790897/handwriting-web/compare/v1.13.3...v1.13.4) (2025-12-09)


### Bug Fixes

* 下载pandoc ([90a3f31](https://github.com/14790897/handwriting-web/commit/90a3f31f869ceca74e9ab76065b320625bc502fe))

## [1.13.3](https://github.com/14790897/handwriting-web/compare/v1.13.2...v1.13.3) (2025-12-09)


### Bug Fixes

* install pandoc ([e6497c3](https://github.com/14790897/handwriting-web/commit/e6497c33078d39d7f16373d3a52dcc1a511a7a27))

## [1.13.2](https://github.com/14790897/handwriting-web/compare/v1.13.1...v1.13.2) (2025-12-05)


### Bug Fixes

* 镜像过时 ([91bd115](https://github.com/14790897/handwriting-web/commit/91bd1156f151e2a934c4809fddb7790cedd203cf))

## [1.13.1](https://github.com/14790897/handwriting-web/compare/v1.13.0...v1.13.1) (2025-09-18)


### Bug Fixes

* seo ([106dd90](https://github.com/14790897/handwriting-web/commit/106dd908fd613f6fde2a1b06271456c89174bd1e))

# [1.13.0](https://github.com/14790897/handwriting-web/compare/v1.12.0...v1.13.0) (2025-07-12)


### Features

* text统一命名 ([0b92dc2](https://github.com/14790897/handwriting-web/commit/0b92dc25684aec61b1023716b7d67df21da5a20c))

# [1.12.0](https://github.com/14790897/handwriting-web/compare/v1.11.1...v1.12.0) (2025-07-12)


### Features

* 一键启动tasks.json ([bedde2b](https://github.com/14790897/handwriting-web/commit/bedde2b7e2a3fa6f19e92d06a7d604134ab415de))

## [1.11.1](https://github.com/14790897/handwriting-web/compare/v1.11.0...v1.11.1) (2025-07-08)


### Bug Fixes

* 响应式 ([caed098](https://github.com/14790897/handwriting-web/commit/caed09833a3ea65d102f01b70e04b34977116676))

# [1.11.0](https://github.com/14790897/handwriting-web/compare/v1.10.3...v1.11.0) (2025-07-08)


### Features

* cooldown ([04884d2](https://github.com/14790897/handwriting-web/commit/04884d2eba610d48ee6475c9c2d7fb2daf81fa24))

## [1.10.3](https://github.com/14790897/handwriting-web/compare/v1.10.2...v1.10.3) (2025-07-08)


### Bug Fixes

* rm zip ([ee944c8](https://github.com/14790897/handwriting-web/commit/ee944c8c207ec95a65fa198157df099c8ae9a5af))

## [1.10.2](https://github.com/14790897/handwriting-web/compare/v1.10.1...v1.10.2) (2025-07-08)


### Bug Fixes

* 截断 ([054003f](https://github.com/14790897/handwriting-web/commit/054003f93729dedb63f115ab5341b3e0e425ff0e))

## [1.10.1](https://github.com/14790897/handwriting-web/compare/v1.10.0...v1.10.1) (2025-07-08)


### Bug Fixes

* 后端清理文件失败 ([7b97483](https://github.com/14790897/handwriting-web/commit/7b97483a11aa42b45a2fa8abe2c3c150ec5f7569))

# [1.10.0](https://github.com/14790897/handwriting-web/compare/v1.9.0...v1.10.0) (2025-07-08)


### Features

* 主站最多一次十页 ([25bad47](https://github.com/14790897/handwriting-web/commit/25bad4771f53b4960c789eb40e85a5cce8a218cf))

# [1.9.0](https://github.com/14790897/handwriting-web/compare/v1.8.0...v1.9.0) (2025-07-08)


### Features

* pwa ([cfe12ad](https://github.com/14790897/handwriting-web/commit/cfe12ad0215ea1eb3c33564d30c7974edb4cbb66))

# [1.8.0](https://github.com/14790897/handwriting-web/compare/v1.7.2...v1.8.0) (2025-07-08)


### Features

* icon manifest ([d96989e](https://github.com/14790897/handwriting-web/commit/d96989e649e0a7524ae9d3d8fa3045c4486bd1c6))

## [1.7.2](https://github.com/14790897/handwriting-web/compare/v1.7.1...v1.7.2) (2025-07-07)


### Bug Fixes

* 容器目录挂载 ([7921a79](https://github.com/14790897/handwriting-web/commit/7921a793ff6fed75a1d924f956035a2e6d810bf7))

## [1.7.1](https://github.com/14790897/handwriting-web/compare/v1.7.0...v1.7.1) (2025-07-07)


### Bug Fixes

* 404 not found because nginx rule ([a95d3af](https://github.com/14790897/handwriting-web/commit/a95d3afb9a559c5d23be06abc28dddbd03e25042))

# [1.7.0](https://github.com/14790897/handwriting-web/compare/v1.6.0...v1.7.0) (2025-06-19)


### Features

* seo ([1018480](https://github.com/14790897/handwriting-web/commit/1018480968dcebbb1461b2f4121473549ea26564))

# [1.6.0](https://github.com/14790897/handwriting-web/compare/v1.5.3...v1.6.0) (2025-05-27)


### Features

* 增加arm平台构建 ([5012446](https://github.com/14790897/handwriting-web/commit/50124467831188cb5b116230de1347dabf17fcfe))

## [1.5.3](https://github.com/14790897/handwriting-web/compare/v1.5.2...v1.5.3) (2025-05-27)


### Bug Fixes

* pdf图片大小应该为原图格式 ([e28383d](https://github.com/14790897/handwriting-web/commit/e28383d411a254fccfdfd434ed1a1aa7c440e181))

## [1.5.2](https://github.com/14790897/handwriting-web/compare/v1.5.1...v1.5.2) (2025-02-19)


### Bug Fixes

* 防止邮件重复发送，以及提示免费 ([3dad59c](https://github.com/14790897/handwriting-web/commit/3dad59cfb5697610bb26c9f256d4c4eea5f62343))

## [1.5.1](https://github.com/14790897/handwriting-web/compare/v1.5.0...v1.5.1) (2025-02-15)


### Bug Fixes

* 重置时不清空text ([c7aac8b](https://github.com/14790897/handwriting-web/commit/c7aac8bbdd2e9097525aac480a94348c7f40c668))

# [1.5.0](https://github.com/14790897/handwriting-web/compare/v1.4.0...v1.5.0) (2025-02-14)


### Bug Fixes

*  反馈邮件发送地址 ([e2f906d](https://github.com/14790897/handwriting-web/commit/e2f906d6e60ed88b22b33cc4d468e858af0abbd7))
* clarity不能有报错才能运行 ([75760a1](https://github.com/14790897/handwriting-web/commit/75760a13e9a8a0d13bcd02cc23d5b8e683361ba1))
* clartity需要两个脚本开启 ([fb78b2e](https://github.com/14790897/handwriting-web/commit/fb78b2ec20d7489d50384e0e7e219cfd66609b1b))
* seo ([8c551f0](https://github.com/14790897/handwriting-web/commit/8c551f0fb959cc95aad92f5a6c23f117f66c4263))
* version update ([80f7ad0](https://github.com/14790897/handwriting-web/commit/80f7ad0f97cd3fb2cc59b845ae24eb06a7e01a41))
* 一个日志格式化错误 ([aee6b20](https://github.com/14790897/handwriting-web/commit/aee6b206402e3795399f0c1e3b3bb9f03bfabca8))
* 不支持doc文件 ([6b0864a](https://github.com/14790897/handwriting-web/commit/6b0864ad0af49e892647a542af95a243aac5de17))
* 依赖冲突 ([325a5b9](https://github.com/14790897/handwriting-web/commit/325a5b92eb6670a1839ffc3fcd4ec88cf1c6d43d))
* 依赖问题 ([84d6d8d](https://github.com/14790897/handwriting-web/commit/84d6d8d9f325ee4f4764fe2014ddbe4c2db3d41e))
* 修复alpha通道问题 ([c8c6f43](https://github.com/14790897/handwriting-web/commit/c8c6f43738e61b47c37662fa5a261b74f997e4dc))
* 完成任务后删除文件还有减少内存消耗 ([2bc6253](https://github.com/14790897/handwriting-web/commit/2bc6253ffe6b09d637a7103199b3bfa3391a3ee8))
* 延长超时时间 ([e6acd5a](https://github.com/14790897/handwriting-web/commit/e6acd5a1373bf5236e7e108f5519ce491b21f654))
* 文件删除冲突 ([8f7cc6a](https://github.com/14790897/handwriting-web/commit/8f7cc6a47d0c75b36fc71983771096315497bea3))
* 生成环境用hash ([52c650f](https://github.com/14790897/handwriting-web/commit/52c650fce13662e37b154d7d43830aa455453393))
* 错误显示 ([bf0080f](https://github.com/14790897/handwriting-web/commit/bf0080fdec4783e7aec8a114725b84e4503dacc5))


### Features

* CPU usage限制，字数限制 ([af9e8e1](https://github.com/14790897/handwriting-web/commit/af9e8e1d3875bbd0c39d5874000e230cf321a876))
* og  tc ([e3a22b9](https://github.com/14790897/handwriting-web/commit/e3a22b9aa6517c972ca2c50c884123f8ac15c994))
* seo ([f25f7a3](https://github.com/14790897/handwriting-web/commit/f25f7a3452dc99b1e2372bb45f40fbb9bdc9643b))
* 取消预览文本长度限制 ([8dea082](https://github.com/14790897/handwriting-web/commit/8dea0828e9fc6b0a949c5ae942b57ab0829f7fc7))
* 增加介绍页面 ([6412fc9](https://github.com/14790897/handwriting-web/commit/6412fc97d19ba5fedf879aac486672d9ef5275e6))
* 增加重置设置按钮 ([4137f91](https://github.com/14790897/handwriting-web/commit/4137f9136c77c3d1215637473f4eb1660ac0efdd))
* 字体大小检查 ([024eefe](https://github.com/14790897/handwriting-web/commit/024eefe241c259665be06926f0a0d08e4b61fa4d))
* 对上传的图像去除第四通道 ([fea1846](https://github.com/14790897/handwriting-web/commit/fea1846ffe4ecc05c9fca0f8dc08158bab74dd58))
* 文件读取报错处理 ([8c25b53](https://github.com/14790897/handwriting-web/commit/8c25b53adec5f90b71ea5811322a08d907d1eb54))
* 读取docx文件时保留原始格式 ([90fe128](https://github.com/14790897/handwriting-web/commit/90fe128f86d5b80c5cf79b57aeca4527eb39218d))
