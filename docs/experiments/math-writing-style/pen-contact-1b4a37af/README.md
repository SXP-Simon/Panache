# 潦草数学笔触的两版原稿

本版产品提交为 [1b4a37af](https://github.com/SXP-Simon/Panache/commit/1b4a37af1f3457ae19fdcb817ec8ed7c4f2991da)，基线为 [4f7c0038](https://github.com/SXP-Simon/Panache/commit/4f7c0038a7434161280dcfbfd6abd0d1c648079d)。先看 [44 px 的六道微积分原题](analysis.png)。两栏都是潦草模式，分别由上版和本版的 release MCP 独立建稿、排版和导出。[同样六行的本版工整／潦草](analysis-modes.png)可以查看笔形选择。左栏的六张原始 PNG 已逐一比对，文件哈希与[上次微积分图集的原稿清单](https://github.com/SXP-Simon/Panache/blob/c445a5510dbec465507b26d9e4b6f21b93cbb7c7/docs/experiments/math-writing-style/final-gallery-4f7c0038/complex/manifest.json)相同。

| 想看哪一笔 | 对照图 |
| --- | --- |
| 外分数线与根顶怎样从起笔过渡到收笔 | [原分式与两条横线的覆盖量曲线](rule-profiles.png) |
| 原题分式、定积分、ξ／σ／γ／θ／ω 在公式中写出来的效果 | [李国夫 44 px 原尺寸与 2×](detail-li44.png) · [青叶 22 px 原尺寸与 2×](detail-qing22.png) |
| 根号、分式、∫、ξ、Σ、ω 写五次是否重复 | [李国夫 44 px，同稿五连写](five-li44.png) · [青叶 22 px，同稿五连写](five-qing22.png) |
| 同一行第 1 和第 3 个积分号或希腊字母，具体哪里加墨或减墨 | [3× 局部与着色差值](contact-detail.png) |

在 44 px、种子 23 的原分式上，外分数线的纵向墨迹覆盖量从约 1.98 px 变为 1.87–2.18 px。根顶这次的墨量接近均匀，只有 1.97–2.04 px 的变化。曲线按原 PNG 每列像素的不透明度求和，再取相邻五列均值，跳过圆帽、根钩转角和根内笔迹靠近横线的区域。这个量可以定位成品上可见的轻重。单张图没有执笔人的真实笔压。[取样明细](rule-profiles.json)

同稿第一个 ∫ 在上钩附近多了一点墨，第三个 ∫ 的主干墨量稍减。ξ 的折返轮廓仍很接近上版，两种变化都较轻。3× 图保留真实像素，最右一栏将正负差值放大四倍后着色。回到 22 px 的青叶定积分，整页导出只有 4 个像素的透明度不同，实际阅读时很难区分。[差值示意的取样](contact-detail.json) · [逐题前后核对](comparison.json)

## 导出条件与复跑

李国夫 44 px 使用种子 23，青叶 22 px 使用种子 71。每一组内的输入、字体、字号、种子、整稿粗细、纸张与倍率均相同。无色背景 ZIP 的首张单页构成每个原稿，图板用同一裁框截取前后两次导出。清单保留输入 Markdown、排版后的文本、控制参数、裁边和 SHA-256。

- [上版清单与 48 张原图](before/manifest.json)，MCP SHA-256 `cccc22b31ae0516f38cc20352d22f80f29c0d41fcc15d6618c3beb66337d61bf`。
- [本版清单与 48 张原图](after/manifest.json)，MCP SHA-256 `e8056fafd7fc1322497cce2f480228467bd2f5fecd82032a383280c9de7d5c29`。
- 上述每一版各有 24 份潦草稿和 24 份工整对照。24 组工整单页逐一核对，前后文件哈希相同。

复跑需要对应版本的 MCP 可执行文件、已构建文本 worker 的 Panache 源码、Python MCP SDK 及 Pillow。`SOURCE` 指[之前图集的 make_complex.py](https://github.com/SXP-Simon/Panache/blob/c445a5510dbec465507b26d9e4b6f21b93cbb7c7/docs/experiments/math-writing-style/final-gallery-4f7c0038/complex/make_complex.py)，本轮直接复用它的六道题、版面参数和 ZIP 导出流程。

```sh
python make_touch.py before --repo "$REPO" --source "$SOURCE" --binary "$BEFORE"
python make_touch.py after --repo "$REPO" --source "$SOURCE" --binary "$AFTER"
python make_touch.py plates --repo "$REPO" --source "$SOURCE"
python measure_rules.py --repo "$REPO"
python contact_detail.py --repo "$REPO"
```
