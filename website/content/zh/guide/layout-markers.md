# 分页、落款、公式与图表

在文字区单独输入一行 `---`，下一段会从新页开始。用 `>>>` 开始一行，可将日期、署名或诗的落款靠右排。

```text
第一首诗的末行
>>> 十一月记
---
第二首诗的首行
```

## 公式

分数、根式和矩阵可以直接用 LaTeX 排版。作业笔记预设会给条目续行留出缩进，长公式优先在关系符处分行。化学式、单位、概率统计等记号由内置扩展包提供，也可以自己写扩展包，见[公式与 TeX 扩展包](site:guide/tex-packages)。完整语法见[数学排版说明](https://github.com/SXP-Simon/Panache/blob/main/docs/math-support.md)。

## 表格

粘贴 Markdown 表格后，在「编辑工具」中「整理文本」，表格会转换为 LaTeX 方格表，再生成预览。手写表格带完整外框和行列格线，格线粗细一致，单元格内容居中。

## 电路图与流程图

把完整的 `circuitikz` 环境粘贴到正文，点「生成预览」，引擎会用当前字体的笔宽画出元件、连线和标注：

```tex
\begin{circuitikz}[american]
\draw (0,0) to[V,l=$U_s$] (0,3)
  to[R,l=$R$] (3,3) to[L,l=$L$] (6,3)
  to[C,l=$C$] (6,0) -- (0,0);
\end{circuitikz}
```

常见电阻、电容、电感、电源、二极管、开关和接地都能画。流程图的框和箭头也在同一环境里写，例如 `\draw[->] (0,0) -| (3,-1);`。线条中段带轻微手写起伏，关闭位置和旋转扰动可画成直线。引擎不认识的结构会整段保留源码，不会少画一个元件。

| 流程图 | 电路图 |
| --- | --- |
| [![流程图近景：节点、箭头和标签随纸面透视倾斜](asset:examples/process-states-detail-4d6d2092bf9d.webp)](asset:examples/process-states-detail-4d6d2092bf9d.webp) | [![电路图近景：开关、电阻、电容和电源落在点线之间](asset:examples/rc-circuit-detail-cac3dc4f1dee.webp)](asset:examples/rc-circuit-detail-cac3dc4f1dee.webp) |

## 交换图

横线和箭杆重叠时，可在「纸张」里选「空白」，再生成预览。

把完整的 `tikzcd` 环境粘贴到正文，点「生成预览」。斜向、跨格和弯曲箭头、长标签、虚线与双线都会用当前字体的笔宽写出：

```tex
\[
\begin{tikzcd}
A \arrow[r, "f"] \arrow[dr, "g\circ f"'] & B \arrow[d, "g"] \\
& C
\end{tikzcd}
\]
```

需要自己指定位置时，用 `tikzpicture` 的 `\node (A) at (0,0) {$A$};` 放置对象，再用 `\draw[->] (A) -- node[above] {$f$} (B);` 连线。引擎不认识的写法会整张保留源码。支持范围见[数学排版说明](https://github.com/SXP-Simon/Panache/blob/main/docs/math-support.md#交换图)。