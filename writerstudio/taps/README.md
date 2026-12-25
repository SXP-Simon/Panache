# 为什么能保存工程，除号却少了点

![透明原稿与 WriterStudio 三位小数逐笔回放](comparison.png)

图里的上排除号各少了一点。工程里那两笔都有起点和终点。WriterStudio 默认把运动坐标写到小数点后 3 位，两个位置恰好变成了同一点。比如第一个点在翻转 Y 轴后从 (2.3401, 3.1247) 走到 (2.3402, 3.1253) mm。两端均会写为 (2.340, 3.125) mm。

为了把这个现象放大，特意在 10 mm 的方纸上写 1 px 的除号。**这是数字精度的边界实验，不建议在机器上按此尺寸书写。** 图中把轨迹的端点画大，方便读数。真实的 0.35 mm 笔尖会盖住很多细节。

## 跨过两道舍入关

1. Panache 工程用 4 位毫米小数。极短笔画可能先在这里缩成一个点，旧版会让整页失败。
2. 通过上一关后，默认运动坐标还会再舍入一次。对原稿确认有墨的点画，只有整笔在其中一道关卡缩成一点时，才在原像素内部给它两个相邻的整微米坐标。若微调、柔化或重新采样使落点的可见性不确定，就从这一字形的最终墨迹提取中心线。
3. WriterStudio 的笔序优化还会把相邻笔画接起来。为区分两个因素，同时记录关闭优化的逐笔结果和默认优化的结果。以下均由 WriterStudio 0.4.5 生成后在内存中回读，未调用设备。

| 画布和条件 | 原先逐笔回读 | 现在逐笔回读 | 现在默认优化 |
|---|---:|---:|---:|
| 344 px，10 mm，1 px 字号 | 16 / 18 | 18 / 18 | 4 |
| 2000 px，10 mm，1 px 字号 | 整页失败 | 18 / 18 | 1 |
| 1256 px，10 mm，再缩小至 50% | 整页失败 | 6 / 6 | 1 |
| 640 px，148 mm，24 px 字号 | 18 / 18 | 18 / 18 | 15 |

第三行中最终位图原本只留下两个孤立的点，另外四笔来自连通线条。最后一行的工程前后逐字节一致。十份稿件各自的透明 PNG 前后也逐字节相同。工程数字里包含正常笔路和点画。

## 复验方法

- [原样输出记录](before/log) 与 [修复后记录](after/log) 标出哪些整页失败、哪些改从位图取线。文件名依次记录边长、是否开启微调、缩放百分数、不透明度百分数、字号与纸宽。旧工程保留原始字节，附加 `.json` 后缀以和可试用的工程分开。
- [Python 回读](replay-py.txt) 和 [Rust 加速回读](replay-rust.txt) 核对实有墨迹。两路十组检查相符。另附[逐笔边界](decimals-py.txt)与[加速版本](decimals-rust.txt)。[边界采样](corners.txt) 检查 77,640 个位置，包括纸张四角、极端宽高比与内部位置，未发现越格。
- 两边至少 10 mm（高度按四位小数舍入），面积至多 2000 万像素。因此每像素至少约 2.236 微米。像素中心向任一侧都有超过 1.11 微米的余量，容得下 1 微米的补写与工程舍入误差。这里的 1 微米只描述坐标精度。

仅复核附件时，在本目录执行下面的 Python 命令。需要 Pillow、fontTools、Noto Sans CJK 和 WriterStudio 0.4.5 源码与依赖。切换上游有无原生扩展的环境即可比较两种后端。

```sh
export PYTHONPATH=/path/to/WriterStudio
python3 -B check.py before after
python3 -B report.py
python3 -B gcode.py
python3 -B bounds.py
```

如需从头生成，分别在修复前后工作区运行 `cargo build --locked -p handwriting-core`。将本目录的脚本和 `export.rs` 复制到空目录，先执行下列命令，再运行上面的核对步骤。

```sh
sh run.sh /path/to/old /path/to/old/target/debug/libhandwriting_core.rlib before
sh run.sh /path/to/new /path/to/new/target/debug/libhandwriting_core.rlib after
```
