# 希腊字母的形、连写与公式

使用产品提交 [4f7c0038](https://github.com/SXP-Simon/Panache/commit/4f7c0038a7434161280dcfbfd6abd0d1c648079d) 的 release MCP。共 68 次单页 ZIP 导出，保存了每一页的 RGBA 像素、原始输入、字号、种子、纸张选项和采样框。图中的产品列都从这些导出裁取。单字板关闭整字抖动，便于检查结构。五连写和整式保留正常的纸面扰动。[68 页原图](raw) · [参数、版面坐标与像素摘要](parameters.json)

## 独立字形

[24 个小写](lowercase.png) · [24 个大写](uppercase.png) · [9 个词尾或数学变体](variants.png) · [18 对希腊字与拉丁参照](latin.png)。文中“全集”指这 57 个现代常用希腊/数学码位。李国夫 46 px 中，潦草 γ 的下伸会回环，δ 以较大的下圈收住，Ξ 采用三横。两种 ρ 都是短圈接下行笔；单看形状时，变化比 γ、Ξ 小。Σ 是字母，∑ 是带上下限的求和符，在公式页第三行分别写出。

各字体的 57 个码位都测得非空墨迹。发行版有些字体、码位的两种模式完全同形。例如霞鹜文楷 36 px 的 Ε、Ζ、Ι、Κ、Μ、Ο、Ρ、Τ 两种模式下裁片逐像素相同。像素变化只记录输出差异，不能量化“像真人”的程度。[按字体的实际差异](stats.json)

[李国夫 22 px 全套](sizes/li22) · [青叶 22 px 全套](sizes/qing22) · [霞鹜文楷 36 px 全套](sizes/wen36)

## 真人对照

[18 条真人原迹与同一字母的两种产品笔形](human-symbols.png)。所用 MathWriting 摘录的独立单字部分有 12 类希腊字母、18 条相应记录；图中按字高等比缩放，用固定圆笔重绘 XY 轨迹。记录未指明执笔人身份，ζ 的三个写法和 ξ 的两个写法均来自不同来源记录。ν 的多个真人记录有 V 形、圆底和回弯，产品在这个种子下更固定。样本内的 θ 横笔伸到了圈外，产品 θ 的横笔较收。ψ、Ψ 的真人记录中，竖干、叉臂与上下收笔也各有区别。[原始 InkML](inks) · [每条记录的编号、源成员和 SHA-256](human-sources.json)

图中真人轨迹来自 Google LLC、MathWriting 作者与贡献者，使用 CC BY-NC-SA 4.0。含轨迹的示例图按相同许可分享。原数据对取自 Wikipedia 的公式标签另列 CC BY-SA 4.0。[项目数据说明](https://github.com/google-research/google-research/blob/master/mathwriting/archive_readme.md) · [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/)

## 同一符号五连写

[β、γ、θ、ξ、ρ、σ、Σ、ω 的同稿连写](repeated.png)。每个符号连续写入五次，再从这条原始行里截取整条，不重新拼字。保留同一行的大小、字距和相对高低。李国夫 46 px 和 22 px 两种字号，每种都包含 57 个码位 × 五次 × 两种笔形。以下各页均有工整与潦草两栏。

| 码位分组 | 46 px | 22 px |
| --- | --- | --- |
| α–θ | [查看五连写](repeats/li46/01.png) | [查看五连写](repeats/li22/01.png) |
| ι–π | [查看五连写](repeats/li46/02.png) | [查看五连写](repeats/li22/02.png) |
| ρ–ω | [查看五连写](repeats/li46/03.png) | [查看五连写](repeats/li22/03.png) |
| Α–Θ | [查看五连写](repeats/li46/04.png) | [查看五连写](repeats/li22/04.png) |
| Ι–Π | [查看五连写](repeats/li46/05.png) | [查看五连写](repeats/li22/05.png) |
| Ρ–Ω | [查看五连写](repeats/li46/06.png) | [查看五连写](repeats/li22/06.png) |
| ς、ϑ、ϕ、ϵ、ϱ、ϖ、ϰ、ϐ | [查看五连写](repeats/li46/07.png) | [查看五连写](repeats/li22/07.png) |
| ϴ | [查看五连写](repeats/li46/08.png) | [查看五连写](repeats/li22/08.png) |

## 公式与小字号

[易混组、两种 φ、求和上下限、极坐标、振动、正态密度、张量指标](in-formulas.png) · [相同字体相同倍率下的 46 / 22 px](small-size.png) · [22 px 逐式](sizes/li22/in-formulas.png)。这些是产品测试用式。46 px 能见 ξ 的折返、γ 的下行回环，22 px 的细圈与下标明显更难分开。拉丁 v、希腊 ν 或 ο、o 的区别仍需借助上下文。

## 复现

在带文本 worker 的产品源码目录执行。需要 Python MCP SDK 和 Pillow。若目录已含 18 份原始 InkML，最后一步无需重新获取公开数据。

```sh
python export-greek.py --repo <Panache源码> --binary <release-MCP> --out <输出目录>
python make-greek-plates.py --repo <Panache源码> --out <输出目录>
python human-greek.py --repo <Panache源码> --out <输出目录> --archive <mathwriting-2024-excerpt.tgz>
```
