# 缩到一个像素的端子，应该怎样落笔

![端子与旁边的原生导线](comparison.png)

## 先看右边的绿线

有一张电路图上，两个开路端子和一段独立的导线互不接触。为了重现边界，把端子间距拉到 500 个电路单位。原稿里的小圆环只剩单个像素，记录原生笔路时，一整圈采样点重合了。

- 旧版本会放弃整个图形的原生笔路，改从整块墨迹提取中心线。点还在，但那根好好的导线也被重新推算了一遍。
- 试过直接忽略这种重复点，结果端子丢了。最后让端子自己留下的墨迹参与中心线提取，导线仍按原来的笔路写。已经缩成一点的圆不能凭空恢复出空心，需要保留圆孔时请在原稿里放大图形。
- 图中按工程记录的实际坐标着色，蓝色表示中心线，绿色表示原生笔路。小圈只标记端子位置。没有连接设备。

## 放回五份稿件检查

画布为 2080 × 420 px，纸宽 208 mm，0.35 mm 笔，关闭补偿。下面左侧的两列分别是原生笔数和中心线笔数之和。WriterStudio 回读列给出关闭优化与默认优化的结果。普通文字可直接输入的电路见 [generate.rs](generate.rs)。

| 样本 | 旧工程 | 新工程 | 逐笔回读 | 默认回读 |
|---|---:|---:|---:|---:|
| [一对开路端子与独立横线](after/case0.wsproj) | 0 + 3 | 1 + 2 | 3 | 3 |
| [单独的空心节点](after/case1.wsproj) | 0 + 2 | 1 + 1 | 2 | 2 |
| [长线和两个端子](after/case2.wsproj) | 0 + 3 | 1 + 2 | 3 | 3 |
| [有引线的端子](after/case3.wsproj) | 3 + 0 | 3 + 0 | 3 | 2 |
| [普通尺寸的开路端子](after/case4.wsproj) | 3 + 0 | 3 + 0 | 3 | 3 |

[Python 回放](replay-py.txt)与[原生加速回放](replay-rust.txt)都逐页对照原图。五对透明 PNG 逐字节相同，最后两份对照工程也逐字节相同。检查时把透明度值至少为 60 的相邻墨迹归为一块，检查每块是否有工程采样点经过。这个阈值只用于这些独立端子的核对。

## 同一点也有不同画法

普通圆笔原地按一下会留墨，带提按的笔刷在这个分支会跳过没有移动的线段。已有横线经过这里时，不能再为一个本来没画的点添墨。遇到非有限值或不清楚笔刷怎么处理的退化段时，沿用原图回退。

四倍采样的笔刷另有一组内部构造测试。[16 个位置的原始像素](brush.txt) 依次记录落点坐标、图像左边和上边、图像宽高，再列出附近非空像素的横坐标、纵坐标和覆盖值。以 (−1.25, −1.25) 为例，浅色边缘只有 46，绘图实际保留的中心为 160。落点在 (0.5, 0.5) 时，补点会越过底边，图内仍有覆盖值为 86 的采样。测试逐一核对保留下来的墨迹，原稿不变。

```sh
cargo test --locked -p handwriting-core --lib stationary
cargo test --locked -p handwriting-core --test writerstudio_hybrid isolated_open_ports
```

## 重放工程

准备 Pillow、fontTools、Noto Sans CJK 和 WriterStudio 0.4.5 源码与依赖。在本目录执行最后两条命令即可复核附件。若从源码生成，分别在两份 Panache 工作区运行 `cargo build --locked -p handwriting-core`，把本目录的脚本与 `generate.rs` 复制到空目录后执行以下命令。使用不同上游环境即可分别验证有无原生加速的行为。

```sh
sh run.sh /path/to/old /path/to/old/target/debug/libhandwriting_core.rlib before
sh run.sh /path/to/new /path/to/new/target/debug/libhandwriting_core.rlib after
PYTHONPATH=/path/to/WriterStudio python3 -B check.py before after
python3 -B report.py
```
