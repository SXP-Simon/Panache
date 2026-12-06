# Panache 数学笔形评审图 · 058bcc9e

全部产品图来自 [058bcc9e](https://github.com/SXP-Simon/Panache/commit/058bcc9eb1d7a7fa3bcc34967244b7d27032deff) 的 release MCP。二进制 SHA-256 为 `066bf30d4139ed0230fc3b793e3a4a0d6845af140706b5c87b088a42a1805ca5`。每对图独立建稿，稿件输入、字体、字号、种子及纸张参数一致，切换 `math_writing_style` 后从 ZIP 导出取墨迹。

| 评审入口 | 对照 |
| --- | --- |
| 一页演算 | [样本均值、方差与标准误整页](complex/notebook.png) |
| 最初两题 | [46 px 两道原题与 Σ 扩展](original/46/contexts.png) · [22 px](original/22/contexts.png) |
| 同稿重复 | [∃、Σ、ξ、√ 五连写 46 px](original/46/five.png) · [22 px](original/22/five.png) · [两组整式五次连写](original/46/in-place.png) |
| 希腊字母 | [大小写、变体、拉丁相近字和逐页五连写](greek/README.md) |
| 运算符 | [六行量词、集合、箭头、比较、四则运算与求和](operators/operators.png) |
| 复杂公式 | [微积分、级数与根式](complex/analysis.png) · [矩阵、逻辑与概率](complex/structures.png) |
| 真人笔迹与第 24 轮局部偏好 | [三张用户根号参考和九份真人希腊字母记录](https://github.com/SXP-Simon/Panache/tree/e0f74851a62c0d7534bb0339fca188b916b66d35/docs/experiments/math-writing-style/junctions-058bcc9e) · [前版七份原题相关真人整式](https://github.com/SXP-Simon/Panache/tree/1ac74922581deb5bcf2dfc722a93a870a55f59db/docs/experiments/math-writing-style/final-gallery-4f7c0038/original) · [八份扩展真人整式](https://github.com/SXP-Simon/Panache/tree/1ac74922581deb5bcf2dfc722a93a870a55f59db/docs/experiments/math-writing-style/final-gallery-4f7c0038/human-field) |

原始输入和像素摘要可查 [整式与整页](complex/manifest.json)、[运算符](operators/manifest.json)、[希腊字母](greek/parameters.json)以及原题目录中的清单。整页复杂式和运算符保留各次 ZIP 导出的原图。希腊全表保留独立原页、裁框与参数。原题目录保留同一套原产物裁片。

复跑使用 [历史图集中的同一组脚本](https://github.com/SXP-Simon/Panache/tree/1ac74922581deb5bcf2dfc722a93a870a55f59db/docs/experiments/math-writing-style/final-gallery-4f7c0038/)，在带文本 worker 的源码目录下替换为当前 release MCP。原题既可用脚本默认值（李国夫 46 px、种子 23），也可指定青叶 22 px、种子 71。命令中的 `SRC` 是原图集目录，`OUT` 是输出目录。

```sh
python "$SRC/complex/make_complex.py" "$REPO" "$MCP" "$OUT/complex"
python "$SRC/operators/make-operators.py" "$REPO" "$MCP" "$OUT/operators"
python "$SRC/original/original_modes.py" "$REPO" "$MCP" "$REPO/app/web/prepare-text-worker.js" "$OUT/original/46"
python "$SRC/original/original_modes.py" "$REPO" "$MCP" "$REPO/app/web/prepare-text-worker.js" "$OUT/original/22" --font 青叶手写体.ttf --size 22 --seed 71
python "$SRC/greek/export-greek.py" --repo "$REPO" --binary "$MCP" --out "$OUT/greek"
python "$SRC/greek/make-greek-plates.py" --repo "$REPO" --out "$OUT/greek"
```
