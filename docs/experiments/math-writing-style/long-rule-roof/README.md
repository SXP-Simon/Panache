# 根钩连入顶线的长横

[本轮产品提交](https://github.com/SXP-Simon/Panache/commit/4f7c0038a7434161280dcfbfd6abd0d1c648079d) 的父提交已经改了分数线。本轮比较保留那条横笔，单看根顶；另附从两轮之前到本版的整式对照。图片都来自 release MCP 的透明 PNG 导出。[根顶前后五次连写](original-five.png) · [根顶逐笔对照](centerlines.png) · [两轮前后同式与放大](both-lines.png)

在相同字体、字号和种子下，每次渲染同一行的五个真实分式。保持整稿默认笔宽和扰动。对照包含李国夫手写体 46 px（种子 23、7）、青叶 22 px（71）与李国夫 72 px（29）。工整模式的四张整行掩模逐像素复核。根顶测量取每列的墨迹重心，剔除和根内符号抗锯齿边缘混在一起的列，相对所测段首尾的连线计算偏离。在 22 px 的小分母中只展示导出；46、72 px 提供逐列坐标。[本版原图与参数](after) · [父提交原图与参数](../long-rule-fraction/after) · [测量及每笔的有效列](centerlines.json)

[匿名图](read-unlabelled.png)的 A、D 是本版，B、C 是两轮之前。只见该图的 agent 在两行都辨出了本版外分数线的缓弯。第一行 A 的根顶尾段轻抬，第二行 C 的旧根顶在左半更显弯，D 的根顶更轻。旧根顶本就有部分笔势带弧。

真人同式类比与许可见[上轮的真人轨迹图](../long-rule-fraction/human-long-lines.png)和[原始记录与许可](../rolle-ink-review/SOURCES.md)。含真人轨迹的图 © Google LLC，按 [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/) 分享。

使用 Pillow、Python MCP SDK 和已构建的文本 worker，在上轮复现命令中将两份二进制换成本轮父提交和本提交，比较命令选择 `--feature roof`，运行本目录的 `review-long-rules.py`。用 `python two-rules.py <源码目录> <两轮之前的导出目录> <本版导出目录> <输出目录>` 可重建综合图和匿名图。
