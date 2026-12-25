# 空心端子的线头要停在哪里

![同一引线与空心圆的默认回放](comparison.png)

在这张图里，旧版的红点伸入了圆内 0.200 mm。把圆改用取整前的小数坐标，线头依然偏了 0.186 mm。最终版从导线真正被圆切断的位置出发，保留圆周上的连接点，只平滑它们之间的手绘弧线。上图把线头画成红点方便定位。下图将同一份回放按 0.35 mm 圆笔模拟。原稿是 `\draw (0,0) -- (1,0) node[ocirc]{};`。未连接设备。

## 工程和默认指令分别量一遍

[原版](before) · [未采用的小数试验](raw) · [最终版](after) · [逐项读数](results.txt) · [最终示例工程](after/origin-46-23.H.wsproj)

6 组画法各试 4 次。按同一套字号与种子渲染水平、垂直、斜向、独立空心端子，以及实心和混合对照。透明原稿、纯中心线文件和全实心工程均逐字节相同，混合模式下引线的所有采样点也相同。`.H` 表示混合模式，`.C` 表示纯中心线。

只统计前四组的 16 张图，避免把实心接点也算作圆圈。工程里有 40 个圈，52 个应落在圆周的线头。偏差是线头到圆周线段的最短距离，包括伸得太长和没够到的两种情况。相距不超过 0.0001 mm 记为对齐。用 WriterStudio 0.4.5 打开每份工程，生成默认指令再独立解析，以下为这一步的读数。

| 默认回放 | 端点对齐 | 最大偏差 | 圆周转向超过 80° | 指令数 | 落笔次数 | 落笔总长 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 原版 | 45 / 52 | 0.2001 mm | 313 | 2,033 | 68 | 1,023.071 mm |
| 保留小数 | 0 / 52 | 0.1856 mm | 0 | 2,516 | 68 | 996.611 mm |
| 固定交点 | 52 / 52 | 0 mm | 0 | 1,723 | 68 | 984.785 mm |

平滑会略微缩小小圆，转向角也不能直接换算成执行时间。真实效果还受笔尖、纸张和机器控制器影响。圆内的留白小于笔宽时，请放大图或换细笔。

## 窄角和小字号

[压力读数](stress.txt)单独检查工程层。再生成 200 份稿件，含 9 至 76 的字号、六个方向和三条引线挤到同一个端子的情况。原版与最终版均无整图回退，720 个线头中的偏移数量从 80 降到 0。转向超过 45° 的次数从 6,079 降到 31，最终最大转向 69.5°。保留少量局部变化，让手绘圆仍带有原稿的起伏。

## 复验

使用 Python 3.10 以上、Pillow、fontTools、Noto Sans CJK 和 [WriterStudio 0.4.5 源码](https://github.com/ZhengXieGang/WriterStudio/tree/ee21135c0331f4e16e9bae692ef7800e0b74e5f7)。只用可信的本地样本。目录中的 raw 是未合入的算法试验快照。检查默认指令的过程在内存中完成。

```sh
export PYTHONPATH=/path/to/WriterStudio
python3 -B check.py before raw after
python3 -B replay.py before raw after
python3 -B draw.py
```

若要从头生成，用 Rust 1.94.1 在前后两个版本中分别运行 `cargo build --locked -p handwriting-core`，再从此目录执行以下命令。将 old 和 new 换成本地仓库路径。

```sh
for v in old new; do
  repo="/path/to/$v"
  lib="$repo/target/debug/libhandwriting_core.rlib"
  sh run.sh "$repo" "$lib" "$v"
  sh run.sh "$repo" "$lib" "extra-$v" stress
done
diff -qr old before
diff -qr new after
python3 -B scores.py old new
```
