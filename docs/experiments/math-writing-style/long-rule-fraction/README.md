# 潦草分式的长横

对照产品提交 [515e0fdb](https://github.com/SXP-Simon/Panache/commit/515e0fdb0cb3231e74aa1c457e4f524cb571a918) 和其父提交。两版 release MCP 在同一页连续写五个原题分式。以普通透明 PNG 的墨迹为准，含 22、46 和 72 px，以及李国夫和青叶两种字体。[同题连写](original-five.png) · [外分数线的路径](centerlines.png)

中心线按列从透明度重心取得，避开圆头、根钩和其他字的墨迹连入的列。每笔扣除采样段首尾连线，消除整式倾斜。纵向放大仅用于看缓弧，数值单位是原图像素。原始导出与中心线采样一同保留。[逐列读数](centerlines.json) · [上版](before) · [本版](after)

真人例来自 MathWriting 记录 `1e5e33fe83cccf09`。轨迹 5 是独立的外分数线，轨迹 7 从根钩连至根顶。以固定圆笔等比重绘轨迹，衍生图按 CC BY-NC-SA 4.0 分享，© Google LLC。[真人笔路](human-long-lines.png) · [记录、出处与许可](../rolle-ink-review/SOURCES.md)

在带有文本 worker 的 Panache 源码目录下，用 Pillow 和 Python MCP SDK 执行：

```sh
python review-long-rules.py --repo . --binary <父提交MCP> --out before
python review-long-rules.py --repo . --binary <本提交MCP> --out after
python review-long-rules.py --repo . --old before --new after --out plots --feature bar --inkml ../rolle-ink-review/inks/1e5e33fe83cccf09.inkml
```
