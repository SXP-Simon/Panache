# 在真人原式中看字母和结构

八份墨迹来自 MathWriting 的公开节选。每一行都从 InkML 读取 `normalizedLabel`，分别交给产品提交 [4f7c0038](https://github.com/SXP-Simon/Panache/commit/4f7c0038a7434161280dcfbfd6abd0d1c648079d) 的 release MCP 按工整和潦草建稿、排版与导出。每一行核对 `inkCreationMethod=human`。两种模式使用相同的纸张、46 px 李国夫手写体、种子 23 和默认粗细，每对成品以同一倍率展示。

[希腊字母在算式中重复出现](greek-in-use.png)展示下标 μ、分子里的 ν、偏导数中的 ϕ 和大写 Ψ。真人用一个紧随 A 的开放折返写下标 μ，三次落笔的连接和倾角有区别。两版产品的下标间距和尺寸比较齐。真人和工整的大写 Ψ 轮廓有明显的上叉与中竖，潦草大写 Ψ 的收笔更接近所用字体的小写 ψ。

[复杂算式的真人原式和两版产品](complex-in-use.png)用带点的 ζ、Ξ 与根内 π、ψ 的求和、两行列向量检查笔形和二维结构。比较整式时也能看到排版策略的差别，例如真人把求和上下限写在正上正下，产品这条行内公式把它们写在右边。原图、规范 LaTeX、裁边与哈希见[记录清单](records.json)。

含真人轨迹的派生图和[原始 InkML](inks)按 CC BY-NC-SA 4.0 分享，© Google LLC。真人栏整式等比缩放、统一圆笔重绘。记录含位置和时间，未提供笔压或可跨样本识别的作者 ID。Wikipedia 来源的 LaTeX 标签依上游说明按 CC BY-SA 4.0 分享。[原数据说明](https://github.com/google-research/google-research/blob/master/mathwriting/archive_readme.md) · [数据许可](https://creativecommons.org/licenses/by-nc-sa/4.0/) · [标签许可](https://creativecommons.org/licenses/by-sa/4.0/)

用 Python MCP SDK 和 Pillow 运行 `python render-records.py --repo <源码目录> --mcp <release可执行文件> --out <本目录>` 可从已附的八份轨迹重画图板并重新导出两种模式。可选 `--archive <MathWriting官方节选包>` 从上游档案读取同样的源记录。
