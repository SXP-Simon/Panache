# 工整根式的顶线与上升臂

对照使用旧提交 [b24bb8b](https://github.com/SXP-Simon/Panache/commit/b24bb8b4c4e61bb7fdccdf17c8a2f4e9429468d5) 和修正提交 [bbab50b](https://github.com/SXP-Simon/Panache/commit/bbab50b20b1bbe7a0dcd900a38975dc9f7671309)。每组按相同字体、字号和种子通过真实 MCP 建稿与导出 ZIP。页面保留产品默认笔迹扰动。[原题前后对照](original-fraction.png) · [短根与长根](neat-roots-liguofu46.png) · [青叶 22 px](neat-roots-qingye22.png)

## 墨宽如何计算

在透明 PNG 里取斜臂的中段，按行累加覆盖度，在根顶中段按列累加覆盖度。依据采样点拟合笔画斜率，将结果换算成垂直于笔画方向的等效黑墨宽度。报告各采样位置的中位数，单位为原尺寸像素。固定 16/255 的透明度门槛用于分隔墨迹。引线标出的上一条是分数线，下一条才是根号封顶。[李国夫采样位置](sampling-liguofu46.png) · [青叶采样位置](sampling-qingye22.png) · [测量坐标与数值](line-measurements.json)

| 李国夫 46 px | 修改前，臂 / 顶（px） | 修改后，臂 / 顶（px） |
| --- | --- | --- |
| 原题的根式分母 | 0.533 / 2.179 | 0.522 / 0.545 |
| √x | 0.685 / 2.833 | 0.690 / 0.701 |
| √(x²+y²) | 0.722 / 2.846 | 0.718 / 0.721 |

青叶没有原生 √，根钩与顶线本来就使用同一支模拟笔。22 px 三个公式新旧 PNG 的 SHA-256 各自相同。前后参数、程序与图片摘要分别见 [old/renders.json](old/renders.json) 和 [new/renders.json](new/renders.json)。

## 复现

安装 Pillow 和 Python MCP SDK，依项目说明构建文本 worker 和新旧两个发布版 MCP，然后运行以下命令。

```sh
python compare-neat-roots.py --repo <Panache源码目录> --old <旧MCP> --new <新MCP> --out <输出目录>
```

[原题与真人笔迹](original-versus-human.png)、[连续书写](repeated-vs-human.png)和[完整分式五连写](in-place.png)已用新提交重导。两张含真人笔迹的图使用此前同一组 MathWriting 记录，原始轨迹 © Google LLC，改编图依 [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/) 分享。来源、轨迹索引与整图复现脚本见[原题资料说明](../rolle-ink-review/SOURCES.md)。