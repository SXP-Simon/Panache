# 数学转写与验证

Flutter 使用 `flutter_math_fork` 的语法树把受支持的 LaTeX 转为手写结构文本，
Rust 引擎负责分式、根式、上下标、重音、二维手写表格和纸张布局。界面的公式预览与最终手写图片
经过不同的渲染路径，因此转写测试和真实引擎测试需要同时运行。

## 语义边界

正文中，`a/b` 和 `(a+b)/(2c)` 是上下分式。斜线任意一侧有普通空格时保留行内写法，例如 `mol / L`；无括号的中文/CJK 斜线词组与中文单位（例如 `输入/输出`、`12元/kg`）同样保持行内 `/`；需要中文上下分式时请用 `(路程)/(时间)` 或 `\frac{\text{路程}}{\text{时间}}`。整理 LaTeX 时可用 `\frac{a}{b}` 明确指定分式。紧邻斜线的显式分式保留整个操作数，例如 `a/\frac{b}{c}` 表示 a 除以整个 b/c。连续多个除法建议用括号或嵌套的 `\frac` 写明层级。
正文中，`a/b` 和 `(a+b)/(2c)` 是上下分式。紧凑斜线两侧对称支持函数调用（如 `P(AB)/P(B)`、`f(x)/g(x)`）、括号基底后缀（如 `(x+1)²/2`、`1/(z+w)̄`、`(M)/(n+1)!`）、组合重音与导数撇号（如 `1/x̄`、`y′/y`、`f′′(x)/f′(x)`）、数值或单字母阶乘（如 `xⁿ/n!`、`1/2!`）及偏导与分析符号（如 `∂y/∂x`、`∂²u/∂x²`、`1/℘(z)`、`1/∞`）；系数与中文前缀（如 `2(x+1)/3`、`求(x+1)/2`）、相邻独立分式（如 `(1)/(2)(3)/(4)`）、普通英文词后的 `!`（如 `yes/no!`）及 `!=` 保持原有边界。斜线任意一侧有普通空格时保留行内写法，例如 `mol / L`。整理 LaTeX 时可用 `\frac{a}{b}` 明确指定分式。紧邻斜线的显式分式保留整个操作数，例如 `a/\frac{b}{c}` 表示 a 除以整个 b/c。连续多个除法建议用括号或嵌套的 `\frac` 写明层级。
正文中，`a/b` 和 `(a+b)/(2c)` 是上下分式。斜线任意一侧有普通空格时保留行内写法，例如 `mol / L`。整理 LaTeX 时可用 `\frac{a}{b}` 明确指定分式。紧邻斜线的显式分式、前缀函数与大型算子会保留各自操作数（例如 `a/\frac{b}{c}`、`G/\ker\varphi`、`\sin x/\cos x`、`1/\sum_{i=1}^n x_i`）；位于斜线左侧的极限/最值与求和/积分等作用域算子作用于整个商而非充当分子（例如 `\lim_{x\to 0}\sin x/x`）。连续多个除法建议用括号或嵌套的 `\frac` 写明层级。

- 转写保留分组、积分与求和上下限、矩阵行列、向量重音和离子电荷。
- 上下重音（如 `\overline{(a,b)}`、`\overline{[a,b]}`、`\underline{(x+1)}`）保留外层定界括号并横跨完整括号；引擎绘制空心圆圈（`\mathring`、`\r`、`\AA`/`\aa` 与 `Å`/`Å`/`å`）、三点/四点导数（`\dddot`、`\ddddot`）、反向尖角（`\widecheck`）、左箭头（`\overleftarrow`）与双向箭头（`\overleftrightarrow`）。
- 直立元素符号与标签不额外添加括号；表达式的必要分组仍保留。
- Unicode 没有对应字形的上下标使用显式 `^(...)` / `_(...)` 结构交给引擎排版。
- 手写引擎优先使用所选字体并按其 Unicode `cmap` 判定覆盖范围（当混入的 MacRoman 等非 Unicode 编码记录存在映射冲突或为非 Format 0/6 子表时剔除非 Unicode 记录，避免未覆盖字符被误映射到错误字形，同时保持无冲突字体原始字节不变）；缺字时按需使用随包备用字体，界面字体不覆盖纸张字体。
- 根指数为简单数字或 `n` 时沿用紧凑写法（如 `³√(x)`、`ⁿ√(x)`），若前侧紧邻字母、数字、下标或上标会自动留白以防 `$x^3\sqrt{x}$` 与 `$x\sqrt[3]{x}$` 混淆；其它任意根指数（如 `\sqrt[k]`、`\sqrt[n+1]`、`\sqrt[p]`）输出 `⟦ root: body ; index=... ⟧` 交给引擎按完整结构排版，并通过 `Fine29` 隔离旧版 `fine_edits` 回放。
- 定积分与导数求值竖线（如 `\left.\frac{x^3}{3}\right|_0^1`、`\left.\frac{u^2+1}{u}\right\|_1^e`、`\evalat{x^2}{0}{1}`、`F(x)\Big|_a^b`）输出 `⟦ eval: ... ; lower=... ; upper=... ⟧` 或 `⟦ eval[double]: ... ⟧` 交给引擎绘制自适应高度的手绘单/双竖线与上下限，同时不劫持成对绝对值、范数与 `\Bigm|` 条件竖线，并通过 `Fine29` 隔离旧版 `fine_edits` 回放。
- 二项式系数（`\binom{n}{k}`、`\dbinom`、`\tbinom`、`{n \choose k}`）输出 `⟦ binom: n ; k ⟧` 交给引擎按上下堆叠无分数线并包裹手绘伸缩圆括号排版，并通过 `Fine29` 隔离旧版 `fine_edits` 回放。
- Unicode 没有对应字形的上下标使用显式 `^(...)` / `_(...)` 结构交给引擎排版。重复执行整理文本时，裸公式扫描与 Markdown 强调清洗会保护这些显式上下标、`^*`/`_*` 与紧邻非 CJK 符号或闭合定界符的 `*` 算子（如卷积 `α*β`），普通斜体强调（如 `*说明*`、`_(note)_`）仍正常清理。
- 手写引擎优先使用所选字体；缺字时按需使用随包备用字体，界面字体不覆盖纸张字体。
- 黑板粗体大写（`\mathbb`）在当前 `Fine30` 布局下由 `MathPen` 按主字体笔宽、字高与倾角单线手写绘制（内部 AMS 子集仅保留用于字体覆盖兼容与 `< Fine30` 旧精调稿回放）；无对应字形的小写与数字样式保留源文。
- 哥特体（`\mathfrak`、`\frak`、`yfonts` `\textfrak`）支持全部 52 个大小写 Unicode 哥特体字母（多字母标识后接上下标不额外加括号，标准排版断行时不拆开标识且不粘连相邻带脚标因子），在当前 `Fine30` 布局下跨所有字体由 `MathPen` 按单线手写绘制（`PanacheMathFraktur.ttf` 仅保留用于字体覆盖兼容与 `< Fine30` 旧精调稿回放）；含数字、空白、运算符或未转义 `%` 等内容时保留源文。
- 手写引擎优先使用所选字体；缺字时按需使用随包备用字体，界面字体不覆盖纸张字体。
- 全部 26 个黑板粗体大写（含 7 个 BMP 字母样符号 `ℂ ℍ ℕ ℙ ℚ ℝ ℤ` 与 19 个增补区 `U+1D538`–`U+1D550`，跳过 6 个未分配空洞）在当前 `Fine30` 布局下统一由 `MathPen` 按单线手写绘制，不触发外部大字体冷加载；有效 `Fine29` 及更早精调草稿沿用保存时的回退字形（其中 `Fine28` 及更早版本使用原有字体回退）；无对应字形的小写与数字样式保留源文。
- 公式内按实际墨迹宽度排字，上下标参考实际基底定位；复合结构作为整体换行与扰动，正文汉字仍保留原书写节奏。
- 公式内按实际墨迹宽度排字，上下标参考实际基底定位；导数撇号与下标同列叠放，撇号后的下标锚定到基底基线（如 `y₀′`、`y″₀`、`fₙ₊₁′(x)`、`f′_(0)^(2)`），复合结构作为整体换行与扰动，正文汉字仍保留原书写节奏。
- 公式内按实际墨迹宽度排字，上下标参考实际基底定位；带下伸笔画的拉丁与希腊字母（如 `f g j p q y` 与 `β γ ζ η μ ξ ρ φ χ ψ` 及其重音形式）的上标锚定于基线以上的字身高度而不再随下伸笔画下沉，下标位置与有效旧版精调稿布局保持不变；复合结构作为整体换行与扰动，正文汉字仍保留原书写节奏。
- 包裹分式、堆叠标注、方框、多行矩阵或带上下标箭头的二维数学表达式时，外围 `()`、`[]`、`{}`、半开区间 `( ... ]`/`[ ... )`、`|...|`、`||...||`/`‖...‖`、`⌊⌋`、`⌈⌉`、`⟨⟩`、`〚〛`、`⟪⟫` 及内部条件分隔竖线 `|` 按内容墨迹高度绘制随笔形伸缩的手写定界符（左右保持对称水平留白，尾随上下标贴合右定界符上下肩，整段结构在作业与网格模式下作为同一换行单元）；含中文、全角标点或连续英文散文单词的普通括号及单行表达式维持原有字体字形，有效旧版精调键（`Fine2`–`Fine29`）沿用保存时的字形。
- 公式内按实际墨迹宽度排字，上下标参考实际基底定位；交错张量指标（如 `R^{\mu}{}_{\nu\rho\sigma}`、`F_{\mu}{}^{\nu}`）及 `tensor` 宏包 `\tensor`/`\tensor*`、`\indices`/`\indices*` 会保留水平槽位顺序并锚定至基底基线（有效旧精调稿沿用原布局；带非空前置指标的可选参数暂留原文）。复合结构作为整体换行与扰动，正文汉字仍保留原书写节奏。
- 未识别的命令、不能安全转换的结构和超出解析预算的公式保留原文。
  常用工程单位（含 `\m`、`\s`、`\celsius`、`\GHz`、`\uF`、`\kohm`、`\GPa` 等简写宏、显式 `+-`/`\pm` 不确定度及 `\qty{0.10}{mol/L}` 等有界斜线字面单位；不含括号不确定度 `\num{1.23(4)}` 与点号单位 `m.s^{-2}`）、部分 `mhchem` 反应式（含紧邻箭头的单/双条件与带空格的方括号配合物、有机单/双/三键 `-`/`=`/`#`、物种开头后接元素或括号的 `cis-`/`trans-`/`sec-`/`tert-` 前缀——手写渲染统一为正体——及中性自由基点 `^.`/`^{.}`；自由基离子如 `O2^.-` 与核素前置上下标暂留原文）、有限 CircuiTikZ 电路、`tikzcd` 与显式坐标 `tikzpicture` [交换图](#交换图)以及定向环路与高重积分（`\ointclockwise`/`\varointclockwise`、`\ointctrclockwise`/`\varointctrclockwise`、`\iiiint`、`\idotsint`）、扩展冒号定义与近似（`\coloneq`、`\eqcolon`、`\Coloneqq`/`\Coloneq`、`\Eqqcolon`/`\Eqcolon`、`\colonapprox`/`\Colonapprox`、`\colonsim`/`\Colonsim`；其中冒号定义按 `txfonts`/`newtxmath`/`unicode-math` 约定输出 `≔`/`≕`/`∷=`/`=∷`，覆盖 `flutter_math_fork` 的 `colonequals`/`mathtools` 映射，如需 `∹` 可继续使用 `\minuscolon`）、对应与冠等关系及态射/反对角省略号（`\corresponds`/`\wedgeq`、`\veeeq`、`\stareq`、`\eqdef`、`\origof`、`\imageof`、`\iddots`/`\adots`）有专门处理。任意 `siunitx` 选项和完整 TikZ/TeX 扩展仍不在支持范围。
- 普通矩阵和多行环境转为文本化结构，不保证复现 TeX 的所有对齐、字号和装饰效果。矩阵、分段函数（`cases`）与正合列矩阵在同一行内按共同基线与数学轴对齐（使上下伸字母、分式与带上下标注的水平箭头杆保持平齐），同时按整行基线相对纵向并集计算行高以保留上下留白。
- 带明确分隔线的独立 `array`、分布律转为可编辑表格结构，生成时按真实字形测量共同列宽及行基线并保持单元格视觉居中，绘制二维手写单元格与分隔线。省略花括号的分数和外层 `boxed` 一并转写；过宽表格整体缩小、换页时不拆散单元格。表格结构标记与矩阵本来的方括号区分，生成时不绘制结构标记。
  常用工程单位（含 `\m`、`\s`、`\celsius`、`\GHz`、`\uF`、`\kohm`、`\GPa` 等简写宏、显式 `+-`/`\pm` 不确定度及 `\qty{0.10}{mol/L}` 等有界斜线字面单位；不含括号不确定度 `\num{1.23(4)}` 与点号单位 `m.s^{-2}`）、部分 `mhchem` 反应式（含紧邻箭头的单/双条件与带空格的方括号配合物、有机单/双/三键 `-`/`=`/`#`、物种开头后接元素或括号的 `cis-`/`trans-`/`sec-`/`tert-` 前缀——手写渲染统一为正体——及中性自由基点 `^.`/`^{.}`；自由基离子如 `O2^.-` 与核素前置上下标暂留原文）与有限 CircuiTikZ 电路有专门处理。任意 `siunitx` 选项和完整 TikZ/TeX 扩展仍不在支持范围。
  常用工程单位、部分 `physics` 别名（含 2–4 变量混合 `\pdv`、双参 `\braket`、1/2 参 `\expval`、`\ketbra`、`\mel`/`\matrixel`、`\comm`/`\acomm` 与 `\va`/`\vb`/`\vu`；当前手写转写不保留 `\vb` 的粗体样式，需要显式矢量记号时可使用 `\va`）、部分 `mhchem` 反应式与有限 CircuiTikZ 电路有专门处理。任意 `siunitx` 选项和完整 TikZ/TeX 扩展仍不在支持范围。
  常用工程单位、部分 `mhchem` 反应式与有限 CircuiTikZ 电路有专门处理。任意 `siunitx` 选项和完整 TikZ/TeX 扩展仍不在支持范围。
  常见反三角、双曲及工程算子（`arccot`、`arcsec`、`arccsc`、`sech`、`csch`、`arcsinh`/`arsinh`、`arccosh`/`arcosh`、`arctanh`/`artanh`、`arccoth`/`arcoth`、`arcsech`/`arsech`、`arccsch`/`arcsch`、`sgn`、`lcm`、`rot`、`erf`、`erfc`、`supp`）按直立算子转写（后接 `\vec` 等重音、`\sqrt`、`\left`/`\right`、连写算子或换行时一并兼容），`tg`/`ctg`/`cotg`/`th`/`cth`/`sh`/`ch`/`cosec`/`arctg`/`arcctg` 等算子幂次不加多余括号。
  常用工程单位（含 `\m`、`\s`、`\celsius`、`\GHz`、`\uF`、`\kohm`、`\GPa` 等简写宏、显式 `+-`/`\pm` 不确定度、`\qty{0.10}{mol/L}` 等有界斜线字面单位，以及 `\ang` 度分秒/科学计数法角度、`\numrange`/`\SIrange`/`\qtyrange` 区间、`\numlist`/`\SIlist`/`\qtylist` 列表、`\numproduct`/`\SIproduct`/`\qtyproduct` 乘积量与复用同一套单位语法的 `\qtyerr`；不含括号不确定度 `\num{1.23(4)}` 与点号单位 `m.s^{-2}`）、部分 `mhchem` 反应式（含紧邻箭头的单/双条件与带空格的方括号配合物、有机单/双/三键 `-`/`=`/`#`、物种开头后接元素或括号的 `cis-`/`trans-`/`sec-`/`tert-` 前缀——手写渲染统一为正体——及中性自由基点 `^.`/`^{.}`；自由基离子如 `O2^.-` 与核素前置上下标暂留原文）与有限 CircuiTikZ 电路有专门处理。任意 `siunitx` 选项和完整 TikZ/TeX 扩展仍不在支持范围。
  常用工程单位（含 `\m`、`\s`、`\celsius`、`\GHz`、`\uF`、`\kohm`、`\GPa` 等简写宏、显式 `+-`/`\pm` 不确定度及 `\qty{0.10}{mol/L}` 等有界斜线字面单位；不含括号不确定度 `\num{1.23(4)}` 与点号单位 `m.s^{-2}`）、部分 `mhchem` 反应式（含紧邻箭头的单/双条件与带空格的方括号配合物、有机单/双/三键 `-`/`=`/`#`、物种开头后接元素或括号的 `cis-`/`trans-`/`sec-`/`tert-` 前缀——手写渲染统一为正体——中性自由基点 `^.`/`^{.}`、电化学相界/盐桥/共相分隔符 `|`/`||`/`,`、元素级罗马数字与零价氧化态 `^{0}`/`^{[+-]?I..IX}`、以及扩展与带参数相态如 `(cr)`/`(ads)`/`(sat.)`/`(graphite)`/`(aq, 0.10 M)`/`(g, 100 kPa)`/`(g, 25^\circ C)`；液接界 `:`/`⋮`、自由基离子如 `O2^.-`、偏置平衡箭头 `<=>>`/`<<=>` 与核素前置上下标暂留原文）、有限 CircuiTikZ 电路以及定向环路与高重积分（`\ointclockwise`/`\varointclockwise`、`\ointctrclockwise`/`\varointctrclockwise`、`\iiiint`、`\idotsint`）、扩展冒号定义与近似（`\coloneq`、`\eqcolon`、`\Coloneqq`/`\Coloneq`、`\Eqqcolon`/`\Eqcolon`、`\colonapprox`/`\Colonapprox`、`\colonsim`/`\Colonsim`；其中冒号定义按 `txfonts`/`newtxmath`/`unicode-math` 约定输出 `≔`/`≕`/`∷=`/`=∷`，覆盖 `flutter_math_fork` 的 `colonequals`/`mathtools` 映射，如需 `∹` 可继续使用 `\minuscolon`）、对应与冠等关系及态射/反对角省略号（`\corresponds`/`\wedgeq`、`\veeeq`、`\stareq`、`\eqdef`、`\origof`、`\imageof`、`\iddots`/`\adots`）有专门处理。任意 `siunitx` 选项和完整 TikZ/TeX 扩展仍不在支持范围。
  常用工程单位（含 `\m`、`\s`、`\celsius`、`\GHz`、`\uF`、`\kohm`、`\GPa` 等简写宏、显式 `+-`/`\pm` 不确定度及 `\qty{0.10}{mol/L}` 等有界斜线字面单位；不含括号不确定度 `\num{1.23(4)}` 与点号单位 `m.s^{-2}`）、常用 `gensymb`/标准态与文本单位宏（`\AA`/`\angstrom`、`\celsius`/`\textcelsius`、`\fahrenheit`/`\textfahrenheit`、`\ohm`/`\textohm`、`\micro`/`\textmu`/`\upmu`、`\textdegree`、`\perthousand`/`\permil`/`\textperthousand`、`\plimsoll`/`\standardstate`，以及非 `\texttt` 文本盒内的 `\AA`、`\textcelsius`、`\textfahrenheit`、`\textohm`、`\textmu`、`\textdegree`、`\textperthousand`；跳过 `\verb`、`\texttt` 与含可选 `[...]` 的课程参数宏内部）、斜分数 `\nicefrac`/`\sfrac`（带可选 `[...]` 或空参数保留原文）与 `units.sty` 的 `\unit[val]{u}`、`\unitfrac[val]{num}{den}` / `\unitfrac{num}{den}`（支持 `\cdot`/`·` 点乘与 `\AA`/`\textcelsius`/`\textdegree`/`\textohm`/`\textmu`/`\upmu` 单位宏归一化；斜线后未加括号的点乘沿用 `siunitx` 字面斜线单位分组规则，无 `[val]` 的 `\unit{u}` 仍严格沿用 `siunitx` 语法，带可选 `[...]` 的 `\SI`/`\qty`/`\si`/`\num` 及无效选项与歧义单位整段保留原文）、部分 `mhchem` 反应式（含紧邻箭头的单/双条件与带空格的方括号配合物、有机单/双/三键 `-`/`=`/`#`、物种开头后接元素或括号的 `cis-`/`trans-`/`sec-`/`tert-` 前缀——手写渲染统一为正体——及中性自由基点 `^.`/`^{.}`；自由基离子如 `O2^.-` 与核素前置上下标暂留原文）、有限 CircuiTikZ 电路以及定向环路与高重积分（`\ointclockwise`/`\varointclockwise`、`\ointctrclockwise`/`\varointctrclockwise`、`\iiiint`、`\idotsint`）、扩展冒号定义与近似（`\coloneq`、`\eqcolon`、`\Coloneqq`/`\Coloneq`、`\Eqqcolon`/`\Eqcolon`、`\colonapprox`/`\Colonapprox`、`\colonsim`/`\Colonsim`；其中冒号定义按 `txfonts`/`newtxmath`/`unicode-math` 约定输出 `≔`/`≕`/`∷=`/`=∷`，覆盖 `flutter_math_fork` 的 `colonequals`/`mathtools` 映射，如需 `∹` 可继续使用 `\minuscolon`）、对应与冠等关系及态射/反对角省略号（`\corresponds`/`\wedgeq`、`\veeeq`、`\stareq`、`\eqdef`、`\origof`、`\imageof`、`\iddots`/`\adots`）有专门处理。任意 `siunitx` 选项和完整 TikZ/TeX 扩展仍不在支持范围。
  常用工程单位（含 `\m`、`\s`、`\celsius`、`\GHz`、`\uF`、`\kohm`、`\GPa` 等简写宏、显式 `+-`/`\pm` 不确定度及 `\qty{0.10}{mol/L}` 等有界斜线字面单位；不含括号不确定度 `\num{1.23(4)}` 与点号单位 `m.s^{-2}`）、部分 `mhchem` 反应式（含紧邻箭头的单/双条件与带空格的方括号配合物、有机单/双/三键 `-`/`=`/`#`、物种开头后接元素或括号的 `cis-`/`trans-`/`sec-`/`tert-` 前缀——手写渲染统一为正体——及中性自由基点 `^.`/`^{.}`；自由基离子如 `O2^.-` 与核素前置上下标暂留原文）、有限 CircuiTikZ 电路、有界 `derivative` / `commath` 宏子集（`\odv`/`\fdv`/`\mdv`/`\adv`/`\gdv`/`\jdv` 及 `*` 算子形式与阶数列表、`\odif`/`\pdif`/`\fdif`/`\mdif`/`\adif`/`\gdif`、`\od`/`\tod`/`\dod`/`\pd`/`\tpd`/`\dpd`/`\md`/`\tmd`/`\dmd`、`\dif`/`\Dif`/`\Del`、`\del`/`\rbr`/`\sbr`/`\cbr`/`\envert`/`\enVert`/`\eval`/`\sVert` 及 `\intoo`/`\intcc`/`\intoc`/`\intco`；不含 `[style-inf=d]` 等任意键值选项、越界阶数或多余参数）以及定向环路与高重积分（`\ointclockwise`/`\varointclockwise`、`\ointctrclockwise`/`\varointctrclockwise`、`\iiiint`、`\idotsint`）、扩展冒号定义与近似（`\coloneq`、`\eqcolon`、`\Coloneqq`/`\Coloneq`、`\Eqqcolon`/`\Eqcolon`、`\colonapprox`/`\Colonapprox`、`\colonsim`/`\Colonsim`；其中冒号定义按 `txfonts`/`newtxmath`/`unicode-math` 约定输出 `≔`/`≕`/`∷=`/`=∷`，覆盖 `flutter_math_fork` 的 `colonequals`/`mathtools` 映射，如需 `∹` 可继续使用 `\minuscolon`）、对应与冠等关系及态射/反对角省略号（`\corresponds`/`\wedgeq`、`\veeeq`、`\stareq`、`\eqdef`、`\origof`、`\imageof`、`\iddots`/`\adots`）有专门处理。任意 `siunitx` 选项和完整 TikZ/TeX 扩展仍不在支持范围。
  常用工程单位（含 `\m`、`\s`、`\celsius`、`\GHz`、`\uF`、`\kohm`、`\GPa` 等简写宏、显式 `+-`/`\pm` 不确定度及 `\qty{0.10}{mol/L}` 等有界斜线字面单位；不含括号不确定度 `\num{1.23(4)}` 与点号单位 `m.s^{-2}`）、部分 `mhchem` 反应式（含紧邻箭头的单/双条件与带空格的方括号配合物、有机单/双/三键 `-`/`=`/`#`、物种开头后接元素或括号的 `cis-`/`trans-`/`sec-`/`tert-` 前缀——手写渲染统一为正体——及中性自由基点 `^.`/`^{.}`；自由基离子如 `O2^.-` 与核素前置上下标暂留原文）、有限 CircuiTikZ 电路、有界 `amsmath`/`mathtools` 推导与布局修饰（`\cfrac[l|c|r]` 对齐连分数、多行环境内的 `\intertext`/`\shortintertext`、对齐环境内的 `\MoveEqLeft`、`\Aboxed`——无 `&` 时退化为 `\boxed`——、`multlined` 以及 `multline`/`multline*`/`multlined` 内的 `\shoveleft`/`\shoveright`、`\smash[t|b|tb|bt]` 及 `\sqrt` 前的 `\uproot`/`\leftroot`；非法选项、环境外误用或未闭合字面结构整式保留原文）以及定向环路与高重积分（`\ointclockwise`/`\varointclockwise`、`\ointctrclockwise`/`\varointctrclockwise`、`\iiiint`、`\idotsint`）、扩展冒号定义与近似（`\coloneq`、`\eqcolon`、`\Coloneqq`/`\Coloneq`、`\Eqqcolon`/`\Eqcolon`、`\colonapprox`/`\Colonapprox`、`\colonsim`/`\Colonsim`；其中冒号定义按 `txfonts`/`newtxmath`/`unicode-math` 约定输出 `≔`/`≕`/`∷=`/`=∷`，覆盖 `flutter_math_fork` 的 `colonequals`/`mathtools` 映射，如需 `∹` 可继续使用 `\minuscolon`）、对应与冠等关系及态射/反对角省略号（`\corresponds`/`\wedgeq`、`\veeeq`、`\stareq`、`\eqdef`、`\origof`、`\imageof`、`\iddots`/`\adots`）有专门处理。任意 `siunitx` 选项和完整 TikZ/TeX 扩展仍不在支持范围。
  常用工程单位（含 `\m`、`\s`、`\celsius`、`\GHz`、`\uF`、`\kohm`、`\GPa` 等简写宏、显式 `+-`/`\pm` 不确定度及 `\qty{0.10}{mol/L}` 等有界斜线字面单位；不含括号不确定度 `\num{1.23(4)}` 与点号单位 `m.s^{-2}`）、部分 `mhchem` 反应式（含紧邻箭头的单/双条件与带空格的方括号配合物、有机单/双/三键 `-`/`=`/`#`、物种开头后接元素或括号的 `cis-`/`trans-`/`sec-`/`tert-` 前缀——手写渲染统一为正体——及中性自由基点 `^.`/`^{.}`；自由基离子如 `O2^.-` 与核素前置上下标暂留原文）、有限 CircuiTikZ 电路、形式逻辑与类型系统推理规则（`mathpartir` 的 `\inferrule`/`\inferrule*`/`mathpar`、`proof.sty` 的 `\infer` 与 `bussproofs` 的 `prooftree` 及 `\AxiomC`..`\QuinaryInfC` + `\DisplayProof` 和常用缩写，含 `\doubleLine`、`\noLine`、`\singleLine`/`\solidLine`，输出 `⟦ infer: ... ⟧` / `⟦ infer[double]: ... ⟧` / `⟦ infer[none]: ... ⟧` 交由引擎绘制手绘推理横线；`\infer*` 与未知结构选项保留源码）以及定向环路与高重积分（`\ointclockwise`/`\varointclockwise`、`\ointctrclockwise`/`\varointctrclockwise`、`\iiiint`、`\idotsint`）、扩展冒号定义与近似（`\coloneq`、`\eqcolon`、`\Coloneqq`/`\Coloneq`、`\Eqqcolon`/`\Eqcolon`、`\colonapprox`/`\Colonapprox`、`\colonsim`/`\Colonsim`；其中冒号定义按 `txfonts`/`newtxmath`/`unicode-math` 约定输出 `≔`/`≕`/`∷=`/`=∷`，覆盖 `flutter_math_fork` 的 `colonequals`/`mathtools` 映射，如需 `∹` 可继续使用 `\minuscolon`）、对应与冠等关系及态射/反对角省略号（`\corresponds`/`\wedgeq`、`\veeeq`、`\stareq`、`\eqdef`、`\origof`、`\imageof`、`\iddots`/`\adots`）有专门处理。任意 `siunitx` 选项和完整 TikZ/TeX 扩展仍不在支持范围。
  常用工程单位（含 `\m`、`\s`、`\celsius`、`\GHz`、`\uF`、`\kohm`、`\GPa` 等简写宏、显式 `+-`/`\pm` 不确定度及 `\qty{0.10}{mol/L}` 等有界斜线字面单位；不含括号不确定度 `\num{1.23(4)}` 与点号单位 `m.s^{-2}`）、部分 `mhchem` 反应式（含紧邻箭头的单/双条件与带空格的方括号配合物、有机单/双/三键 `-`/`=`/`#`、物种开头后接元素或括号的 `cis-`/`trans-`/`sec-`/`tert-` 前缀——手写渲染统一为正体——及中性自由基点 `^.`/`^{.}`；自由基离子如 `O2^.-` 与核素前置上下标暂留原文）、有限 CircuiTikZ 电路、交换图（AMS `amscd` 的 `\begin{CD}...\end{CD}` 与正交 `xypic` 的 `\xymatrix{...}`，含水平/垂直单双线箭头与标签；垂直箭头输出 `⟦ varrow: ... ⟧` 并按箭杆中心对齐矩阵列；斜向、跨格、弯曲、虚线/钩头等未支持箭头与未知修饰符保留源码）以及定向环路与高重积分（`\ointclockwise`/`\varointclockwise`、`\ointctrclockwise`/`\varointctrclockwise`、`\iiiint`、`\idotsint`）、扩展冒号定义与近似（`\coloneq`、`\eqcolon`、`\Coloneqq`/`\Coloneq`、`\Eqqcolon`/`\Eqcolon`、`\colonapprox`/`\Colonapprox`、`\colonsim`/`\Colonsim`；其中冒号定义按 `txfonts`/`newtxmath`/`unicode-math` 约定输出 `≔`/`≕`/`∷=`/`=∷`，覆盖 `flutter_math_fork` 的 `colonequals`/`mathtools` 映射，如需 `∹` 可继续使用 `\minuscolon`）、对应与冠等关系及态射/反对角省略号（`\corresponds`/`\wedgeq`、`\veeeq`、`\stareq`、`\eqdef`、`\origof`、`\imageof`、`\iddots`/`\adots`）有专门处理。任意 `siunitx` 选项和完整 TikZ/TeX 扩展仍不在支持范围。
- 普通矩阵和多行环境转为文本化结构，不保证复现 TeX 的所有对齐、字号和装饰效果。
- 普通矩阵和多行环境转为文本化结构，不保证复现 TeX 的所有对齐、字号和装饰效果。`equation`/`equation*` 与 `\tag`/`\tag*` 会保留公式及可读编号（如 `(1)`），`\nonumber`/`\notag`/`\label{...}` 在有效公式内略去，独立出现时保留源码。
- 支持 CTAN `systeme`（`\systeme`/`\systeme*`、`[sort]`、`@` 标注、`\sysdelim`、`\syssep`、`\sysautonum`、`\syssubstitute`）与 `spalign`（`\spalignmat`、`\spaligndet`、`\spalignaugmat`、`\spalignaugmatn`、`\spalignvec`、`\spalignsys`、`\spalignarray`、`\spaligndelims`）；仅对无非线性乘积/幂次/函数调用冲突的线性方程左端重排，文档级声明跨公式生效并在公式解析失败时回滚，单行独立声明不留空行，行列上限为 32。
- 普通矩阵和多行环境转为文本化结构，不保证复现 TeX 的所有对齐、字号和装饰效果。`subequations` 方程组外层包装、`eqnarray`/`eqnarray*` 三列 `{rcl}` 推导（含 `\lefteqn{...}`）以及 `displaymath`/`math` 环境会转写为对应手写公式结构，其中有效方程组内的 `\label{...}`、`\nonumber`、`\notag` 会略去；超列数、空体、嵌套包装或未闭合结构保留源码，`\verb` 与代码字面量不受影响。
- 带明确分隔线的独立 `array`、分布律转为可编辑表格结构，生成时按真实字形测量共同列宽及行基线，绘制二维手写单元格与分隔线。省略花括号的分数和外层 `boxed` 一并转写；过宽表格整体缩小、换页时不拆散单元格。表格结构标记与矩阵本来的方括号区分，生成时不绘制结构标记。
- `\llbracket`/`\rrbracket` 转写输出 `〚`/`〛`（`U+301A`/`U+301B`），避免与内部 `⟦ ... ⟧` 结构标记冲突；支持 `\llangle`/`\rrangle` → `⟪`/`⟫`，并支持上述 4 个定界符及角引号 `\ulcorner`/`\urcorner`/`\llcorner`/`\lrcorner` 与 `\left`/`\middle`/`\right` 和 `\big`..`\Bigg`（含 `l`/`r`/`m` 变体）搭配。角引号 `⌜ ⌝ ⌞ ⌟` 的实际墨迹取决于所选纸张字体的字形覆盖。
- `\begin{cases}` 以及 `\left\{` 包裹的 `aligned`/`alignedat`/`gathered` 和无分隔线 `array` 均转为两列 `⟦ cases: ... ⟧` 结构（`aligned` 含 2 个及以上 `&` 时保留第二条件列，无分隔线单列或三列以上 `array` 归一为两列，带分隔线时保留源码）。单元格内含有半开区间（如 `[0, 1)`、`(0, 1]`）等未配对括号、首尾空白或协议保留前缀时自动使用 JSON 引号保护。
- 重复分隔线若被第三方解析器合并则保留整段源码，避免改变增广列等含义。Markdown 清洗本身不执行 LaTeX 转换。
- 约分与划消命令 `\cancel{...}`、`\bcancel{...}`、`\xcancel{...}` 分别转为 `⟦ cancel: ... ⟧`、`⟦ cancel[back]: ... ⟧`、`⟦ cancel[cross]: ... ⟧`，引擎按被划消公式的实际墨迹边界叠加轻微弯曲的对角手写划消线；水平删除线 `\sout{...}`、空参数与非法写法继续保留原文。
- 填空题空白下划线（`\underline{\hspace{...}}`、`\underline{\hspace*{...}}`、`\underline{\quad...}`、`\underline{\ \ \ }`、`\underline{~~~}`、`\underline{\text{...}}` 全/半角空白、`\underline{\phantom{...}}`、`\underline{\rule[shift]{w}{h}}`）与独立薄横线（`\rule[shift]{w}{h}`，`0 < h ≤ 2.5pt` 且 `-6pt ≤ shift ≤ 3pt`）按宽度换算并由手写引擎绘制连续下划线，避免空白基底坍缩成单像素点；粗矩形、大幅位移与含未知命令的 `\phantom` 保留源码。
- `rcases`、`drcases` 及无分隔线的 `\left.\begin{aligned|matrix|array}...\right\}`（含 OMML 空左边界右大括号）转为两列 `⟦ rcases: ... ⟧`（引擎 `TableKind::RightCases`），仅绘制右侧朝右大括号并折叠单列空条件留白；带分隔线、超过两列或单元格含控制字符的结构保留源码。
- 文本盒与字体样式命令（`\text`、`\textrm`、`\textbf`、`\textit`、`\texttt`、`\textsf`、`\textnormal`、`\textup`、`\textmd`、`\textsl`、`\textsc`、`\emph`、`\mbox`、`\hbox`）及其中的字面量宏受保护，其中 `\mbox`/`\hbox` 归一为 `\text`、`\emph`/`\textsl` 归一为 `\textit`、`\textsc` 归一为大写的 `\textrm`（保留内嵌 `$...$`/`$$...$$`/`\(...\)` 数学模式、`\verb`、`\textnormal`/`\textrm`/`\texttt` 与常见带参命令的原样大小写）；同行定界符形式的 `\verb`/`\verb*`（非空白、非 ASCII 字母、非花括号且为 BMP 范围内非代理项定界符）在整理文本、公式转写、Markdown 表格与扩展包处理中保持原样字面量。
- 重复分隔线若被第三方解析器合并则保留整段源码，避免改变增广列等含义。Markdown 清洗本身不执行 LaTeX 转换，但会统一清理转义标题、成对转义粗体/下划线与硬换行，并按反斜杠奇偶性保留转义字面 `*`、`_`（正文 `x\_1`、`x\_{a{b}}` 不误转为下标）。
- 复制的双重或四重转义公式同时识别仅含 TeX 控制符号（`\{`、`\}`、`\|`、`\%`、`\&`、`\#`、`\$`、`\_` 与 `\,`、`\;`、`\:`、`\!`、`\ `）的片段；仅部分转义时还原间距命令（`\,`、`\;`、`\:`、`\!`），并保留矩阵、`aligned`/`alignat`/`alignedat`/`darray`/`subarray` 等多行环境的换行分隔符 `\\`。
- 正文中的裸成对 `\left...\right`（可含 `\middle`）会连同紧随其后的可选空载组 `{}`、导数撇号 `'` 与最多各一组上下标一并视为同一公式区域受清洗保护；扫描限定在单行内且严格校验 `\left` 词边界与转义，不会因 `\leftarrow`/`\leftrightarrow` 或未闭合 `\left` 越界跳过后续行内公式或代码。
- 支持 `mathtools` 的定界小矩阵（`psmallmatrix`、`bsmallmatrix`、`Bsmallmatrix`、`vsmallmatrix`、`Vsmallmatrix`）、带可选 `[l|c|r]` 列对齐的星号矩阵（`matrix*`、`pmatrix*`、`bmatrix*`、`Bmatrix*`、`vmatrix*`、`Vmatrix*` 与 `smallmatrix*` 系列）、第二列按文本模式处理的 `cases*`/`dcases*`（支持内嵌 `$...$`/`\(...\)` 与中文条件），以及 `\mathclap`/`\mathllap`/`\mathrlap`；非法列对齐、环境失配与超过两列的 `cases*` 保留源码。
- 广义分式 `\genfrac{L}{R}{bar}{style}{num}{den}`（支持空线宽默认值、零/正尺寸、0–3 字号样式与常用对称/非对称/单侧定界符）在 `normalizeCourseLatex` 中规范化为等价标准 TeX，手写转写与公式预览均支持勒让德/雅可比符号（如 `\genfrac{(}{)}{}{}{a}{p}`）、第一/二类斯特林数与无定界符无分数线堆叠（`\binom{n}{k}` 仍输出 `⟦ binom: n ; k ⟧`；`{n \brack k}`、`{n \brace k}`、`{a \atop b}` 及 `\genfrac` 零线宽变体输出 `⟦ binom[...]: ... ⟧` 由引擎绘制对应伸缩定界符与双层堆叠，上下标内的 `{a \atop b}` 输出 `a, b`）。`\genfrac{(}{)}{0pt}{}{n}{k}` 与 `\binom{n}{k}` 仍输出 `C(n, k)`；非法定界符、负数/非法线宽、非法样式、空上下项及字面 `\verb`/`\texttt` 保留原文。
- `amsmath` 扩展极限算子 `\varliminf`、`\varlimsup`、`\injlim`、`\projlim`、`\varinjlim`、`\varprojlim` 在 `normalizeCourseLatex` 中展开为等价 `\mathop{...}`（同时支持手写转写与 `Math.tex` 预览，其中 `Math.tex` 预览下 `\mathop{...}` 需显式 `\limits` 才将上下标排在上下方；保护 `\verb` 与 `\text*` 字面命令；无外层冗余括号的 `(lim)̲`/`(lim)̄` 保留完整底线/顶线，`\varinjlim`/`\varprojlim` 输出居中下堆叠 `⟦ stack: lim ; below=→ ⟧` / `⟦ stack: lim ; below=← ⟧`）。`\mathscr{A..Z}` 及公式内直写的 Unicode 花体大写字母（`ℬℰℱℋℐℒℳℛ`）在当前 `Fine30` 布局下由 `MathPen` 按单线连笔花体绘制（`PanacheMathScript.ttf` 仅保留用于字体覆盖兼容与 `< Fine30` 旧精调稿回放）；小写 `\mathscr{a..z}` 仍保留原文回退。
- 课程宏 `\phase{...}`（`steinmetz` 相角，顶层二元加减自动加括号）、`\smashoperator[l|r|lr|rl]{...}`（`mathtools`）、`\sideset{pre}{post}\op`（`amsmath` 大算子双侧脚标与撇号求和）及 `\textproc{Name}`/`\Call{Name}{Args}`（`algorithmicx`/`algpseudocode`）在 `normalizeCourseLatex` 中展开并保护 `\verb` 与字面文本命令；非法选项、重复上下标、非大算子目标与含任意 TeX 命令的过程名保留原文。
- 文档级 `\newcommand`/`\renewcommand`/`\providecommand`（最多 64 条、单次验证上限 128 次，支持 0–9 参数、星号、无花括号目标与首个可选默认参数）、`\DeclareMathOperator`/`\DeclareMathOperator*` 通过 `extractLatexPreamble` 单次转为临时 `TexPackage` 供全文公式复用（避免 `prepareHandwritingText` 二次提取）；`\documentclass`/`\usepackage`/`\RequirePackage` 按声明剥离，成对顶层 `\begin{document}`/`\end{document}` 与（存在成对文档环境或 `\maketitle` 时的）`\title`/`\author`/`\date`/`\maketitle` 一并解包。公式内/数学环境内局部 `\newcommand`、代码块、`\verb`/`\verb*`、字面文本命令与注释行不受影响；`\newcommand` 仅拒绝同导言区内的冲突重复定义（允许覆盖基础宏包如内置 `\R`），循环定义、越界占位符、保留命令、超限或未闭合 `document` 环境保守保留原文。
- 常见 LaTeX 表格环境 `\begin{tabular}`、`\begin{tabular*}`、`\begin{tabularx}` 与 `\begin{table}`/`\begin{table*}`（支持 `\centering`、`\label`、`\caption`）、`booktabs` 三线规则（`\toprule`、`\midrule`、`\bottomrule`、整行 `\cmidrule`/`\cline`/`\cdashline`、`\addlinespace`、`\specialrule`）以及扩展列声明（`*{N}{cols}`、`p`/`m`/`b`/`w`/`W`/`X`/`S`、空白 `@{}`、成对 `>{$}...<{$}` 和单列 `\multicolumn{1}{...}`）会归一化为上述 `array` 子集；单元格支持混排文本、行内公式、`\ce`/`\SI`/`\si`/`\num` 与 `\verb`。当前 Rust 渲染器对 `TableKind::Grid` 统一绘制完整横竖网格线，暂不区分无竖线三线表；同一表格若同时混用未识别自定义文本宏与带条件 `\ce` 反应箭头，预览态会保守保留原表。
- 重复分隔线若被第三方解析器合并则保留整段源码，避免改变增广列等含义；跨多列合并（`\multicolumn{k}` 且 `k > 1`）、局部 `\cmidrule`/`\cline`/`\cdashline`、可见 `@` 分隔符、单行带线表格、未识别的浮动体内容或输入/输出超过 16,000 字符、超出 32×32 行列限制的表格均保持原样。Markdown 清洗本身不执行 LaTeX 转换。
- 启用公式转换时，常见文档结构如 `\section`/`\subsection`/`\subsubsection`/`\paragraph`（含 `*` 变体）、`enumerate`/`itemize`/`description`（最多 4 层嵌套、200 项，支持常用短模板与受限 `enumitem` 选项、`\tightlist`）、常见定理类环境、`proof`/`solution`/`answer`（`proof` 末尾无显式 `\qed`/`\qedhere` 时补 `□`）、`center`/`quote`/`quotation`/`flushleft` 以及 `\noindent`/`\par` 会先解包再交由公式与 Markdown 管线处理，避免整段连同内嵌公式原样泄漏；未知选项、字母序号溢出、空环境或超出预算时保守保留原文。
- 正文与数学 `\text*` 盒内的常见 LaTeX 散文记号由 `normalizeProseLatex` 归一化：支持 `\eqref`/`\ref`/`\ref*`/`\pageref`/`\autoref`/`\nameref`/`\cref`/`\Cref`（优先读取同文档 `\tag`–`\label` 编号，其次剥离学术前缀并按中英文上下文与前文类别词防重复）、`\cite` 系列与 `\nocite`、正文 `\footnote`/`\footnotetext`（数学 `\text*` 盒内不展开脚注；中英文括号注记并继续转写内部公式与引用）、`\url`/`\href`、排版徽标与常用正文符号（`\LaTeX`、`\LaTeXe`、`\TeX`、`\S`、`\P`、`\copyright`/`\textcopyright`、`\textregistered`、`\texttrademark`、`\euro`/`\texteuro`、`\pounds`/`\textsterling`、`\yen`/`\textyen`、`\dag`/`\textdagger`、`\ddag`/`\textdaggerdbl`、`\textellipsis`）以及明确属于防断行连接符的 `~`（含紧邻数学片段与零参符号/徽标情形）；数值区间（如 `0~1`、`20~25`）、路径（`~/...`）、URL、代码块、行内反引号、`\verb`、`\texttt`、内部占位符与未闭合/非法键保留原文。
- `algorithm`/`algorithm*`（含 `\caption`、`\label` 与浮点位置选项）及 `algorithmic`（兼容 `algpseudocode` 与旧式全大写命令、可选 `[step]` 行号（1–100）、`\Require`/`\Ensure`/`\Input`/`\Output`、`\Function`/`\Procedure`、分支循环、`\State`/`\Statex`、`\Call` 与 `//` 行尾注释）转为缩进手写伪代码并继续转换内部公式；嵌套不闭合、分支错配、`algorithm2e` 指令及超出长度/深度/行数（256 行）预算时保留原文。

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

曲面与定向环路积分（`∯` `∰` `∲` `∳`）、经典分析与集合论基数符号（`℘` `ℜ` `ℑ` `ℶ` `ℷ` `ℸ`）、几何直角与直角三角形（`∟` `⊿`）、线性逻辑/态射与厄米共轭符号（`⊶` `⊷` `⊸` `⊹`）以及斜向省略号（`⋰` `⋱`）在主字体缺字时（以及随包李国夫手写体与潦草模式）按主字体笔宽、轴线、字高和斜率补绘；当前 `Fine30` 布局下，`∲` `∳`、`ℜ` `ℑ`（以及同页启用 `Fine30` 时的 `∯` `∰`）跨所有字体在工整与潦草模式统一使用 `MathPen` 单线手写笔迹，其中 `∲` `∳` 与 `∫` `∬` `∭` `∮` 共用右倾 S 弯积分干与宽倾斜开口环路及双翼切向方向箭头，避免退化为僵直竖杆或挤成 `φ`。有效旧版精调键（`Fine29` 及更早版本）沿用保存时的字形。
取整括号 `⌊ ⌋ ⌈ ⌉` 与内积/狄拉克尖括号 `⟨ ⟩`（对应 TeX 命令 `\lfloor`、`\rfloor`、`\lceil`、`\rceil`、`\langle`、`\rangle` 由客户端 `app/lib/utils/math_symbols.dart` 转换）同样按主字体笔宽、字高与倾斜单笔绘制。工整与潦草模式共用笔画配方，潦草模式另随出现位置调整倾斜与起收笔触感；绘制阶段不依赖备用字体补缺（`⌊ ⌋ ⌈ ⌉` 在全部 9 个随包字体中无可见墨迹，`⟨ ⟩` 仅 `霞鹜文楷.ttf` 可渲染，字体加载阶段仍保留备用回退以兼容历史稿）。带有效 `Fine28` 及更早精调键的旧稿保持原样回放。
当前 `Fine30` 布局下，`⨁`、`⨂`、`⨀`、`⊕`、`⊖`、`⊗`、`⊘`、`⊙`、`∐`、`∏`、`∑`、`Σ`、`ℵ`、`∞` 跨所有字体在工整与潦草模式统一由 `MathPen` 单线手写绘制（圈运算使用带自然起伏与轻微收口交叠的手绘闭合环，避免混入字体内嵌印刷宋体符号或机械正圆）；`⨿`、`⌣`、`⌢`、`↦`、`⟼` 在主字体缺字（或随包李国夫手写体与潦草模式）下由 `MathPen` 按主字体笔宽与字高补绘。`\longmapsto` 与直接输入的 Unicode 字符 `⟼` 均绘制为长映射箭头。有效 `Fine29` 及更早精调稿沿用保存时的字形与布局键。
高阶与反向导数撇号（`′` `″` `‴` `⁗` `‵` `‶` `‷`）、经典手写字母/基数/电导（`ℓ` `ℵ` `℧`）及复合、圈积与圈算子（`∘` `∙` `⋄` `⋇` `≀` `⊙` `⊚` `⊛` `⊝`）在主字体缺字或轮廓为空（例如随包 9 款字体均无可见墨迹的 `⁗`）时，以及随包李国夫手写体与潦草模式下，按主字体笔宽、轴线、字高和斜率补绘（其中 `ℵ` 与 `⊙` 在 `Fine30` 下跨所有字体统一走单线手写路径，空心环均使用自然手绘环）；工整模式保留其他已覆盖的原生字形。有效旧版精调键（`Fine29` 及更早版本）沿用保存时的字形与潦草手势序列。

## 人类手写笔形准则

纸张数学符号和特殊字母表不是印刷排版的字库搬运，而是与正文手写同笔同势的单线书写。当前 `Fine30` 布局（工整与潦草两种模式均生效，跨全部随包字体）统一遵循以下原则：

- **黑板粗体（`\mathbb`，全部 26 个大写 `𝔸..ℤ` 含 BMP `ℂℍℕℙℚℝℤ`）**：只写单线手写大写骨架加一条沿主干（左竖、主对角或左侧弧腹）平行偏移的副笔，禁止空心印刷双线轮廓与水平衬线横脚。
- **花体/手写体（`\mathcal`/`\mathscr`，全部 26 个大写 `𝒜..𝒵` 含 BMP `ℬℰℱℋℐℒℳℛ`）**：使用带自然右倾的单线连笔花体（如 `ℒ`、`ℋ`、`ℱ`、`ℰ` 的回环与收笔），禁止铜版印刷粗细渐变与衬线底座。
- **哥特体（`\mathfrak`，全部 52 个字母 `𝔄..ℨ` 与 `𝔞..𝔷` 含 BMP `ℭℌℑℜℨ`）**：参照简化的 Sütterlin / 数学家板书手写哥特体，以与主字体一致的单线折角尖顶与菱角弧腹体现辨识度（如 `𝔰`、`𝔩`、`𝔲`、`𝔬`、`𝔤`、`𝔥`、`𝔭`、`𝔮`、`𝔖`、`ℨ`），禁止哥特刻本宽笔丝带、方块菱头或分裂衬线。
- **大算子与积分（`∑`、`Σ`、`∏`、`∐`、`∫`–`∳`）**：`∑` 与 `Σ` 均采用「右上→左上→腰折→左下→右下」一笔连写（去掉悬浮分离顶帽与竖向印刷衬线小勾，潦草模式随位置改变腰深、倾角与尾横长短）；`∫`、`∬`、`∭`、`∮`、`∯`、`∰`、`∲`、`∳` 共用同一右倾 S 弯积分干；`∲`/`∳` 使用宽而微倾的开口椭圆环与双翼切向箭头以清晰区分顺/逆时针环路方向。
- **`ℵ`、`∞` 与圈运算（`⊕`、`⊖`、`⊗`、`⊘`、`⊙`、`⨁`、`⨂`、`⨀`、`∘`、`⊚`、`⊛`、`⊝`、`≗`）**：`ℵ` 采用与 `ℶ`、`ℷ`、`ℸ` 同笔重的三笔手写结构；`∞` 为微倾略不对称的一笔横八字；所有空心圈均从约 11 点钟方向起笔，带轻微起伏与自然收口交叠，交叉线锚定在实际环壁上，禁用机械 `0..TAU` 正圆。
- **历史精调稿兼容**：`PanacheMathFraktur.ttf`、`HandwritingMathSymbols.ttf`、`PanacheMathScript.ttf` 仍保留于字体加载链以兼容历史记录与测试；渲染分发通过 `written_fine30` 门控隔离有效 `< Fine30` 旧精调键，确保已保存草稿的字形与坐标原样回放。
- **出图核验**：新增或调整任何纸张符号、字母表或手绘图表时，须与随包手写体（含细笔与粗笔）在工整与潦草两种模式下混排出图，确认单线笔重一致、辨识清晰且无印刷轮廓泄漏。
## 否定关系、同余与多词算子

在公式标准化中，`\nmodels` 与 `\not\models` 会转为 `⊭`，`\not\preceq` 与 `\not\succeq` 分别转为 `⋠`、`⋡`（不含 `\text`/`\textrm`/`\textbf`/`\textit`/`\texttt`/`\verb*` 内原文，且当前不将 `\not\doteq` 硬转为组合斜划）；`\mod` 输出单空格 `mod m`；`\operatorname*{arg\,max}`、`\operatorname*{ess\,sup}`、`\liminf`、`\limsup` 等多词正体算子与尾随单字母下标（如 `a_n`、`x_n^2`）直接按书写习惯排版，不再额外包裹圆括号。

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
| 逻辑推出、先行偏序、正规子群与连接/半直积 | `⊢ ⊣ ⊬ ⊨ ⊭ ≺ ≻ ≼ ≽ ⋠ ⋡ ⊲ ⊳ ⊴ ⊵ ⋈ ⋉ ⋊` |

公式中用 `\{`、`\}` 写可见花括号。差集 `\setminus` 会转为 `∖`。大型方形交集可直接输入 Unicode 字符 `⨅`，当前公式转换器会保留未识别的 `\bigsqcap` 源文。上述逻辑推出、偏序与代数结构关系符在主字体缺字时（以及随包李国夫手写体和潦草模式下）按主字体笔宽与倾斜补绘；`悠哉手写体` 保留全部 18 个原生工整字形，`霞鹜文楷` 保留原生工整 `⊢ ⊣`，潦草模式沿用既有 `⊢ ⊨` 笔路；有效 `Fine28` 及更早精调稿沿用保存时的字形。

此外，针对随包手写字体普遍缺失的斜体、严格与近似序关系（`⩽ ⩾ ⪕ ⪖ ⪇ ⪈ ⪅ ⪆ ⪉ ⪊ ⪵ ⪶ ⪷ ⪸ ⪹ ⪺`），工整模式下按**所选主字体**判断是否含原生可见字形（以 `霞鹜文楷` 为主字体时保留其原生 `⩽`/`⩾`，以 `云烟体` 等缺字手写体为主字体时全部 16 个符号均采样主字体笔宽与字高进行手写补绘，避免回退印刷字体或留空），潦草模式下统一使用手写笔路；`⪕`/`⪖` 按 Unicode 约定将斜等横置于折角上方，`⪇`/`⪈` 与 `⪵`/`⪶`、`⪉`/`⪊`、`⪹`/`⪺` 的否定斜划仅穿过下方等号或波浪线。有效 `Fine28` 及更早精调稿沿用保存时的字形与布局键。
| 态射、嵌入、单侧鱼叉、限制与并行/往返箭头 | `↦ ↪ ↩ ↠ ↞ ↣ ↢ ⇀ ⇁ ↼ ↽ ↾ ↿ ⇉ ⇇ ⇄ ⇆` |

公式中用 `\{`、`\}` 写可见花括号。差集 `\setminus` 会转为 `∖`。大型方形交集可直接输入 Unicode 字符 `⨅`，当前公式转换器会保留未识别的 `\bigsqcap` 源文。上述态射、嵌入、单侧鱼叉、限制与并行/往返箭头在主字体缺字时（以及随包李国夫手写体和潦草模式下）按主字体笔宽与倾斜补绘；`悠哉手写体` 保留全部 17 个原生工整字形，`霞鹜文楷` 保留原生工整 `⇄ ⇆`；有效 `Fine28` 及更早精调稿沿用保存时的字形。
| 定义、覆盖关系、等价变体与圈框二元算子 | `≔ ≕ ≜ ⋖ ⋗ ≊ ≂ ≎ ≏ ≆ ≇ ⊕ ⊖ ⊗ ⊘ ⊞ ⊟ ⊠ ⊡` |

公式中用 `\{`、`\}` 写可见花括号。差集 `\setminus` 会转为 `∖`。大型方形交集可直接输入 Unicode 字符 `⨅`，当前公式转换器会保留未识别的 `\bigsqcap` 源文。上述定义、覆盖关系、等价变体与圈框二元算子在主字体缺字时（以及随包李国夫手写体和潦草模式下）按主字体笔宽与倾斜补绘；`悠哉手写体` 保留全部 19 个原生工整字形，`霞鹜文楷` 保留原生工整 `≜ ≂ ⊕ ⊖ ⊗ ⊘ ⊞ ⊠`，`霞鹜漫黑` 保留原生工整 `≜`；有效 `Fine28` 及更早精调稿沿用保存时的字形。
| 否定偏序、不正规子群、力迫与波浪箭头 | `⊀ ⊁ ⋪ ⋫ ⋬ ⋭ ≁ ≄ ≉ ⊩ ⊪ ⊮ ⊯ ⋔ ≬ ⇜ ⇝ ↭` |

公式中用 `\{`、`\}` 写可见花括号。差集 `\setminus` 会转为 `∖`。大型方形交集可直接输入 Unicode 字符 `⨅`，当前公式转换器会保留未识别的 `\bigsqcap` 源文。上述否定偏序、不正规子群、否定相似/渐近、力迫、横截、介于关系与波浪箭头共 18 个符号在主字体缺字时（以及随包李国夫手写体和潦草模式下）按主字体笔宽与倾斜补绘；`悠哉手写体` 保留全部 18 个原生工整字形（其余 8 套随包字体均无可见原生字形）；有效 `Fine28` 及更早精调稿沿用保存时的字形。
| 角引号、双括号、几何角与旋转箭头 | `⌜ ⌝ ⌞ ⌟ ⟪ ⟫ 〚 〛 ∡ ∢ ⊺ ⋆ ≍ ≭ ↺ ↻ ↶ ↷` |

公式中用 `\{`、`\}` 写可见花括号。差集 `\setminus` 会转为 `∖`。大型方形交集可直接输入 Unicode 字符 `⨅`，当前公式转换器会保留未识别的 `\bigsqcap` 源文。上述角引号（`0/9`）、双括号、几何角、转置、星算子、渐近同阶与旋转箭头共 18 个符号在主字体缺字时（以及随包李国夫手写体和潦草模式下）按主字体笔宽与倾斜补绘；工整模式保留 `悠哉手写体` 原生 12 个（`〚 〛 ∡ ∢ ⊺ ⋆ ≍ ≭ ↺ ↻ ↶ ↷`）与 `霞鹜文楷` 原生 6 个（`⟪ ⟫ 〚 〛 ↶ ↷`）；有效 `Fine28` 及更早精调稿沿用保存时的字形与潦草笔势序列。
| 不整除、不平行、成对不等号、点冠等号与条件独立 | `≰ ≱ ∤ ∦ ≶ ≷ ⋚ ⋛ ≑ ≒ ≓ ≗ ≘ ≙ ≚ ≛ ∹ ⫫` |

公式中用 `\{`、`\}` 写可见花括号。差集 `\setminus` 会转为 `∖`。大型方形交集可直接输入 Unicode 字符 `⨅`，当前公式转换器会保留未识别的 `\bigsqcap` 源文。上述不整除、不平行、成对不等号、点冠等号、余差与独立性共 18 个符号在主字体缺字时（以及随包李国夫手写体和潦草模式下）按主字体笔宽与倾斜补绘；工整模式保留 `悠哉手写体` 原生 17 个（`⫫` 为 `0/9` 全缺）、`霞鹜文楷` 原生 9 个（`∤ ∦ ≶ ≷ ⋚ ⋛ ≑ ≒ ≓`）与 `霞鹜漫黑` 原生 4 个（`∤ ∦ ≒ ≓`）；有效 `Fine28` 及更早精调稿沿用保存时的字形。

![李国夫手写体集合符号的实际引擎导出对照](assets/images/set-symbols-comparison.png)

要复核两个版本的实际导出，在仓库根目录运行下列命令，将前两个参数换为两份 MCP 可执行文件的路径。脚本使用仓库内的字体，检查透明 PNG 的字框与墨迹，并输出两种字体各自找回的字符。

```bash
uv run --script crates/panache-mcp/tests/set_symbols.py /path/to/baseline-mcp /path/to/candidate-mcp app/web/prepare-text-worker.js
```

## TeX 扩展包与手写结构

在工作台启用扩展包后，公式预览与手写转换共用同一组宏、正则变换和绘图定义。编写规则、导入包和检查冲突见[TeX 扩展包指南](tex-packages.md)。

- 不带条件的 `\ce{N2 + 3H2 <=> 2NH3}`、`\rightleftharpoons` 与直接输入 ⇌ 都把朝右的半箭头写在上方，`\leftrightharpoons` 与 ⇋ 则把朝左的半箭头写在上方。两种写法沿用带条件平衡箭头的笔路，跟随数学符号笔形。
- 默认启用的化学反应箭头包支持 `\ce{A <=>[H2O][OH-] B}`。紧邻 `->`、`<-`、`<->`、`<=>`（无空格）的两个方括号依次给出上、下条件，也可只写上条件；箭头后带空格的方括号按配合物物种解析。单个条件最多 256 个 UTF-16 单元，条件中含 `\SI`、控制字符、多余的第三组方括号或括号未闭合时保留原式。用绘图命令 `\xrightarrow[b]{a}` 时，可选方括号写下条件。
- 默认启用的化学反应箭头包支持 `\ce{A <=>[H2O][OH-] B}`。`->`、`<-`、`<->`、`<=>` 后的两个方括号依次给出上、下条件，也可只写上条件。单个条件最多 256 个 UTF-16 单元，条件中含 `\SI`、控制字符或括号未闭合时保留原式。用绘图命令 `\xrightarrow[b]{a}`、`\xleftrightharpoons[b]{a}`、`\xmapsto[b]{a}`、`\xhookrightarrow[b]{a}`、`\xhookleftarrow[b]{a}`、`\xlongequal[b]{a}` 等时，可选方括号写下条件。
- 启用「手写边框与堆叠」后，`\boxed{x}`、`\dashedbox{x}`、`\doublebox{x}` 分别绘制实线、虚线、双线方框。`\stackop{A}{n}{i}` 把 `n` 和 `i` 放在主体上下方。箭头、方框和堆叠均可嵌套；Rust 按主体和标注的实际尺寸排版。
- 默认启用的化学反应箭头包支持 `\ce{A <=>[H2O][OH-] B}`。`->`、`<-`、`<->`、`<=>` 后的两个方括号依次给出上、下条件，也可只写上条件。单个条件最多 256 个 UTF-16 单元，条件中含 `\SI`、控制字符或括号未闭合时保留原式。用绘图命令 `\xrightarrow[b]{a}` 时，可选方括号写下条件。
- 启用「手写边框与堆叠」后，`\boxed{x}`、`\dashedbox{x}`、`\doublebox{x}` 分别绘制实线、虚线、双线方框，`\stackop{A}{n}{i}` 把 `n` 和 `i` 放在主体上下方。箭头、方框、堆叠和水平花括号均可嵌套；Rust 按主体和标注的实际尺寸排版。
- 标准命令 `\overset`、`\stackrel`、`\underset`（双侧嵌套自动合并，简单 `\lim` 保留既有格式）始终输出 `⟦ stack: ... ⟧`。`\overbrace{x+y}^{2}`、`\underbrace{a+\cdots+a}_{n}` 始终输出 `⟦ brace[over]: ... ; above=... ⟧`、`⟦ brace[under]: ... ; below=... ⟧`，按正文实际墨迹宽度绘制手写水平花括号；字段含未配对括号（如 `[0,1)`）或协议分隔符时自动加引号保护。
- 支持核素与同位素前置上下标 `${}^{235}_{92}\mathrm{U}`、`${}^{4}_{2}\mathrm{He}^{2+}`、`\ce{^{14}_{6}C}`、`\ce{^14C}` 与 `\ce{3^{1}_{0}n}`，转为 `⟦ prescript: base ; above=... ; below=... ⟧` 并右对齐贴合元素符号左侧，避免错误吸附到前导 `+` 或系数上；`\ce` 前置同位素当前面向单原子核素与数值原子序数（含 β⁻/β⁺ 衰变电子/正电子 `^{0}_{-1}e`、`^{0}_{+1}e`），无花括号 `^` 仅匹配数字以避免误吞元素符号。
- 内置公式规范化支持 `\mapsfrom` / `\longmapsfrom` → `↤`、`\leftsquigarrow` → `⇜`、`\ncong` → `≇`（修正为与 `\not\cong` 一致的 `U+2247`）、`\napprox` → `≉`、`\nsimeq` → `≄`、`\nequiv` → `≢` 与 `\Colon` → `∷`；上述别名不改写 `\verb`/`\verb*` 同行定界内容以及 `\text`/`\textrm`/`\textbf`/`\textit`/`\texttt`/`\textnormal`/`\textsf`/`\textup`/`\textmd`/`\mbox`/`\hbox`/`\fbox` 花括号内原文。
- 默认内置包中未被覆写的算子、分布、微分与复杂度宏（`\expect`、`\Var`、`\Cov`、`\Prob`、`\Normal`、`\Uniform`、`\Binom`、`\Pois`、`\Exp`、`\Bern`、`\tr`、`\rank`、`\diag`、`\spanop`、`\kerop`、`\imop`、`\proj`、`\dd`、`\Res`、`\powerset`、`\bigO`、`\bigOmega`、`\bigTheta`、`\sinc`、`\rect`、`\stepfn`、`\impfn`）除花括号写法外也接受标准函数调用与前缀写法（如 `\Var(X + Y)`、`\Cov(X, Y)`、`\expect_{P}[X]`、`\dd x`、`\dd[3]{r}`、`\Res_{z=0}\frac{\sin z}{z^2}`、`\bigO(n\log n)`）。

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

- `domain=左端:右端` 指定递增的横坐标区间，端点支持数值、`pi`/`\pi` 与简单常量运算（如 `-pi:pi`、`-2*pi:2*pi`）。系数、横纵坐标的绝对值均不超过 1000。正方向为向右、向上，横纵单位等长。
- 纯数值区间上的二次多项式保持原有 64 段采样与顶点校验（系数可用整数或小数，乘法用星号，例如 `-0.5*\x^2+2*\x+1`，平方也可写成 `\x*\x`）；含常数表达式的区间走 96 段初等函数路径。
- 初等函数支持 `sin`、`cos`、`tan`、`exp`、`ln`、`sqrt`、`abs`、常数 `pi`/`\pi`/`e`、变量 `\x` 以及 `+ - * / ^`（含隐式乘法如 `2\x`、`2pi`；负号优先级低于 `^`，并支持 `e^{-\x}`、`e^-\x`、`\x^-1`）。三角函数默认按弧度计算（仅三角函数支持可选 `r` 后缀，例如 `sin(\x r)`），且要求总跨度不超过 25、单子区间相位步长不超过 `π/2` 以防混叠与角度/弧度混淆。
- 通过保守区间算术与采样点校验拦截除零及触零奇点（例如 `[-2, 2]` 上的 `1/\x`、`0.001/(\x-0.3)^2`、`ln((\x-0.3)^2)` 与跨越 `π/2 + kπ` 的 `tan(\x)`）、负对数、负平方根及越界函数，并整段保留源码。
- `\draw[dashed]` 与 `\draw[densely dashed]`（后者虚线与间距更密）支持普通直线（可与 `->` 组合，末端按周期均分与箭头自然衔接）与 `plot` 曲线（可与 `domain=...`、`thin`/`semithick`/`thick` 任意顺序组合）绘制手绘虚线辅助线与渐近线。
- 不在 `[flowchart]` 环境中使用 `plot`。未知宏和越界的图形仍使整段源码按原文保留。
- `domain=左端:右端` 指定递增的横坐标区间。系数、横纵坐标的绝对值均不超过 1000。正方向为向右、向上，横纵单位等长。
- 支持常数、一次、二次项，每种至多一项，用加减号连接。系数可用整数或小数，乘法用星号，例如 `-0.5*\x^2+2*\x+1`。平方也可写成 `\x*\x`。
- 按区间等分 64 段画抛物线，区间内的顶点另行校验并固定。直线直接连接两个端点。此语法用于手绘示意图。
- 不在 `[flowchart]` 环境中使用 `plot`。分式、三角函数、自定义宏和越界的图形都会使整段源码按原文保留。
- 实验数据折线可用 `\draw plot coordinates { (0,0) (1,0.5) (2,2) };`（可选 `thin`/`semithick`/`thick`，拒绝 `->`；2–128 个有限十进制坐标，绝对值不超过 1000）。矩形和圆可用 `(x1,y1) rectangle (x2,y2)` 与 `(cx,cy) circle (r)` 或 `circle[radius=r]`（均拒绝 `->`；矩形拆为 4 段固定转角连线并把当前点移至对角点，圆按 64 段闭合折线绘制且当前点留在圆心，半径范围 `0.05`–`500`、极值不超过 1000）。单图中 `domain=` 曲线上限仍为 8 条，`plot coordinates` 与 `circle` 计入总量最多 16 条；有效 `Fine28` 及更早电路精调稿沿用原解析行为。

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

支持常见电阻、可调电阻（`vR` / `variable resistor`）、电容、可调电容（`vC` / `variable capacitor`）、电感、电压源、电流源、菱形受控电压源（`cV` / `cvsource` / `controlled voltage source` / `american controlled voltage source`）、菱形受控电流源（`cI` / `cisource` / `controlled current source` / `american controlled current source`）、正弦源、电池、电流表、电压表、二极管、LED、开关与短路、开路支路。可调电阻与可调电容的斜向调节箭头固定指向右上角，不随支路绘制方向翻转。
线路可使用普通直线、`|-` / `-|` 正交折线、`cycle` 闭合路径，绝对坐标、`+` / `++` 相对坐标、`\coordinate` 命名坐标，以及顶层 `\node[选项] (可选名称) at (x,y) {标签};` 与路径内可选命名节点 `node[选项] (名称) {标签}`。节点名称仅支持 ASCII 字母、数字、下划线、连字符和点号（不超过 64 字节），与 `\coordinate` 共享 128 个名称上限且不可重复；`midway` 节点不可命名，单独使用 `\node` 而不包含支路/曲线（非流程图模式）仍按原文保留。
流程图可用 `\draw[->] (0,0) -| (3,-1);` 绘制末端开口的小箭头。框线、连线与箭头按当前正文字体和字号取笔宽。位置和旋转扰动控制线条中段的轻微弯曲；同一种子可复现，关闭扰动可画出直线。折点、箭尖和电路分支的连接点固定。
可标注元件名称、电流、电压，添加接点、开口端子与接地符号。符号和连线按电路共同布局，标签使用所选手写字体。
方向标注可用显式 `i>^=$i$` 等形式；省略方向的 `i/v` 需在环境里明确 `[RPvoltages]`（或 `[voltage dir=RP]`），避免不同隐含约定改变电路含义。
可标注元件名称、电流、电压，添加接点、开口端子与接地符号。符号和连线按电路共同布局，标签使用所选手写字体。`to[open]` 与电阻、电容等二端支路后支持直接附加 `node[midway]`（及 `above`/`below` 等方位锚点）；`node[above]`/`node[below]`（含 `above left`/`above right`/`below left`/`below right`）与水平/缓斜支路标签向外侧锚定，防止分式阻抗或双层下标压线穿板，有效 `Fine28` 及更早电路精调稿沿用原布局与标签位置。
方向标注可用显式 `i>^=$i$` 等形式；省略方向的 `i/v` 需在环境里明确 `[RPvoltages]`（或 `[voltage dir=RP]），避免不同隐含约定改变电路含义。

这不是完整 TeX 编译器：运放、任意 TikZ 图形、宏定义、自定义样式或未知结构选项会使整段电路保留为源码，避免少画一个元件后改变电路含义。
过大、未闭合和解析预算以外的电路也保留原文。复杂图形可继续用插图功能加入已有图片。

完整源码保留测试位于 `app/test/circuit_source_test.dart`，引擎的解析、几何和实际绘图用例位于 `crates/handwriting-core/`；新元件需同时验证源文边界、拓扑和最终墨迹。

## 算法流程图

在 `[flowchart]` 模式下，用 `node[ellipse]` 标记开始和结束，`node[rectangle]` 表示处理步骤，`node[diamond]` 表示判断。也可用顶层 `\node[ellipse] (start) at (0,0) {开始};` 命名节点后，再用 `\draw[->] (start) -- (step);` 连接。箭头的坐标写节点中心或节点名，绘制时会自动截到边框。请给节点和转折点留出间距。下面的例子取两个数的较大值。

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

## 交换图

把完整的 `tikzcd` 环境放在 `\[ … \]` 或 `$$ … $$` 中，也可以单独粘贴，点击生成预览。

```tex
\[
\begin{tikzcd}[row sep=large]
T \arrow[drr, bend left=20, "q_1"] \arrow[ddr, bend right=20, "q_2"']
  \arrow[dr, dashed, "{\exists!\,\langle q_1, q_2\rangle}" description] & & \\
& P \arrow[r, "p_1"] \arrow[d, "p_2"'] & X \arrow[d, "f"] \\
& Y \arrow[r, "g"'] & Z
\end{tikzcd}
\]
```

| 内容 | 支持的写法 |
| --- | --- |
| 箭头 | `\arrow[...]`、`\ar[...]` 与 `\rar` 等简写；`r l u d` 任意组合的斜向和跨格方向；`from=行-列, to=行-列` |
| 形状 | `bend left/right[=角度]`、`shift left/right[=步数或长度]`、`crossing over` |
| 标签 | `"f"`、`"f"'`、`swap`、`description`、`sloped`、`near start/end`、`pos=`；含逗号时写 `"{(f,g)}"` |
| 线型 | `dashed`、`dotted`、`equal`、`Rightarrow`、`hook`、`two heads`、`tail`、`maps to`、`leftrightarrow`、`dash`、`phantom` |
| 间距 | `row sep`、`column sep`、`sep`，取 `tiny` 至 `huge`、长度或 `{长度,between origins}` |

需要自己指定位置的图（例如棱柱投影）用 `tikzpicture`：先以 `\node (名称) at (x,y) {$…$};` 放置对象，再用 `\draw[->] (A) -- node[above] {$f$} (B);` 连线。`--`、`to[...]`、`edge[...]`、`scale`、`above right` 等标签方位和 `sloped` 均可使用。

客户端把源码解析为对象、态射和标签，写成 `⟦ diagram: {...} ⟧` 绘图标记；对象与标签使用和正文公式相同的转写规则与 TeX 扩展包。引擎按真实墨迹排版：同一行对象共用基线，标签与对象、其他标签或箭杆相碰时只放宽相关间距；页面过窄时先收紧间距，再缩小字号重新书写。显式坐标图始终保持各点的相对比例，必要时让标签沿箭杆稍作移动。

颜色、自环、命名标签、单元格样式、`\\[长度]`、节点锚点与相对定位等写法会使整张图保留源码，避免漏画或改变含义。网格最多 32 行 32 列，每张图最多 128 个对象和 128 条箭头。

`app/test/tikz_diagram_test.dart` 与 `crates/handwriting-core/tests/commutative_diagrams.rs` 共用 `crates/handwriting-core/tests/fixtures/commutative-diagrams.json`：前者核对源码到绘图标记，后者核对绘图标记到墨迹。人工检查可生成样张：

```bash
cargo run --locked -p handwriting-core --example commutative_diagram_gallery -- \
  target/commutative-diagrams
```
