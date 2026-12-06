# 根号转折、长横、积分与希腊字母的原稿对照

[先按原字号盲看](blind.png)。每一行单独调换了两版潦草的左右位置，可先在短等式、原题分母、三条独立分数线、傅里叶积分、ξ 与 ζ 上判断哪一个写法更像自己读过的笔记，再核对[各行本版的位置](blind-key.json)。可以先自行比较，再读[两名模型的独立阅图记录](blind-review.md)。

| 图 | 内容 |
| --- | --- |
| [三张参考局部与本版短等式](reference.png) | 图一保留左右两个根号。按先前整页统计笔记的同一行，将图一释读为 s/√4 = √(2/3)。第二张是短脚接近直立的上杆，第三张是短脚接斜杆。这三份图来自本轮用户反馈。 |
| [44 px 上版与本版潦草](loose-li44.png) · [22 px](loose-qing22.png) | 短等式、√x 五次、原分式、嵌套三次根、傅里叶积分、三次长分数线和积分五连写。每组重复来自一次完整建稿。 |
| [44 px 本版工整与潦草](modes-li44.png) · [22 px](modes-qing22.png) | 与上行相同的七组输入，便于比较模式差异。 |
| [44 px 上版与本版工整](neat-li44.png) · [22 px](neat-qing22.png) | 同一字体字号，在两版的工整模式中核对根号短脚、上杆、封顶和嵌套关系。 |
| [短等式、分母长根与嵌套根，原始像素放大 2×](junction-detail.png) | 逐行使用前后两张导出的共同裁框，保留笔画在全式中的尺度和方位。 |
| [ξ、ζ、ν、σ 的真人单字与产品五连写](greek-human.png) | 左侧共九份独立的 MathWriting 单字采笔记录，包括两个 ξ、三个 ζ、三个 ν、一个 σ。右侧分别为两版产品的工整与潦草，同一行中的五个字按原字距和高度保留。 |

44 px 的短等式中，本版潦草的上杆更近直立，短脚往左留了一个可见的小弯，两个不同高度的根号都能和分子、分母分开。ξ 保留两层折返，ζ 的折返减少，开头出现短回笔。对照真人的三个 ζ，本版五次的字高和尾部走向仍更一致。ν 和 σ 是相邻字形的对照，两版这两行的原稿逐像素相同。

连续写五次只指每条产品稿。MathWriting 独立单字没有跨记录执笔人标识，图中保留每个字的原始 XY 笔路，按统一字高以圆笔重绘。含这些轨迹的图按 CC BY-NC-SA 4.0 分享，© Google LLC 与 MathWriting 贡献者。[记录与原始轨迹](references/mathwriting.json) · [MathWriting 说明](https://github.com/google-research/google-research/blob/master/mathwriting/archive_readme.md) · [数据许可](https://creativecommons.org/licenses/by-nc-sa/4.0/)

## 原稿与复跑

李国夫手写体使用 44 px、种子 23，青叶手写体使用 22 px、种子 71。同一行的产品导出共用输入、纸张、整稿粗细和种子。每版 44 张透明 PNG 压为一个 ZIP，内含两种字体字号、11 组表达式各自的工整与潦草单页。清单保存源 Markdown、排版后文本、纸张参数、字体、MCP 二进制指纹和每页 SHA-256。

- 上版 [1b4a37af](https://github.com/SXP-Simon/Panache/commit/1b4a37af) 的[输入与参数](before-manifest.json)和[44 张原稿](before-pages.zip)。
- 本版 MCP SHA-256 为 `2f384a2e6222db35fa7ecfc6b3f48fbd95cf8dcab5ddc78f037c6a0e0c185908`。[输入与参数](after-manifest.json)和[44 张原稿](after-pages.zip)。
- [两版各稿像素差异](changed-pixels.json)。数值只表明两次导出的变动范围。
- [三张反馈图的原始尺寸、裁边与哈希](references/reference-sources.json)。图板重绘时使用目录中保留的裁片。

需要带文本 worker 的 Panache 源码、对应两个版本的 MCP、Pillow 及 Python MCP SDK。`HELPER` 为[最初微积分图集的 make_complex.py](https://github.com/SXP-Simon/Panache/blob/c445a5510dbec465507b26d9e4b6f21b93cbb7c7/docs/experiments/math-writing-style/final-gallery-4f7c0038/complex/make_complex.py)。

```sh
python make_junction.py before --repo "$REPO" --helper "$HELPER" --binary "$BEFORE"
python make_junction.py after --repo "$REPO" --helper "$HELPER" --binary "$AFTER"
python make_junction.py plates --repo "$REPO"
```

[72 px 多重积分之间的净距](multi-integrals/integrals.png)附有志莽行书和霞鹜文楷的两张额外单页。使用相同的源码、帮助脚本与本版 MCP，可运行 `python multi-integrals.py --repo "$REPO" --helper "$HELPER" --binary "$AFTER"` 复现。
