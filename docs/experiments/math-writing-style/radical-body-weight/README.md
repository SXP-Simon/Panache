# 根号怎样与同一行文字用同一支笔

在 [上一版](https://github.com/SXP-Simon/Panache/commit/cddd8740717a461d7d9ce1c4e0a7c2af52bdbda2) 和[本次提交](https://github.com/SXP-Simon/Panache/commit/a7519a2d0d34357aa2cb7ae1ab14f6a90ded86d4) 中用 release MCP 建稿、调整参数并导出透明 PNG。纸张、字体、字号、种子与扰动设置在各列相同。三列依次是旧工整、新工整、新潦草。[李国夫 46 px](root-and-letters-li46.png) · [青叶 22 px](root-and-letters-qing22.png)

46 px 原题取分母里的根号，同时取最后一个 x 的右上笔，以及 sin 中 i 的笔杆。沿透明 PNG 中的单笔切片累加透明度，再按该笔在采样段的方向换算等效墨宽。避开端点、交叉和 i 的点。旧工整根臂、顶线约 0.54、0.55 px，邻字两笔约 1.92、1.93 px。新工整约 2.06、2.06 px，邻字约 1.91、1.93 px。新潦草约 2.05、2.06 px，邻字约 1.91、1.95 px。青叶 22 px 的分母太小，只报告根臂与顶线。[取样位置](sampling-46.png) · [逐行透明度、采样框和笔画角度](measurements.json)

同一字号下分别把整稿粗细设到 −0.5、0、+0.5 px，正文 x 和根号同步变化。默认值使用字体标定的墨宽。加粗后的根臂约比顶线宽 8%，全稿墨迹滤镜在不同方向的笔画上有不同的像素覆盖效果。[三档设置](pressure-sweep.png)

[匿名读图](blind-read.png)以 A、B、C 排列新潦草、旧工整、新工整。左侧为完整原题，右侧为同一稿中的五个短根式。读图 agent 只见这张图，辨出 B 的顶线发灰，A 左端近似顿点，C 有明显下行和尖谷。它也指出五次连写时斜臂转顶的位置较齐。[五遍完整分式](in-place.png) · [原题与真人相近算式](original-versus-human.png) · [真人记录中的重复书写](repeated-vs-human.png) · [真人算式与产品同式重排](human-same-equations.png)

真人轨迹来自 Google MathWriting，由同一条记录中剪出或按整式等比缩放。记录提供平面轨迹，展示时统一了笔宽，可用于对照笔路。含真人轨迹的图按 [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/) 分享，© Google LLC。[记录编号、原始数据、选例与复现方法](../rolle-ink-review/SOURCES.md)

## 复现

安装 Pillow 与 Python MCP SDK，在两份源码分别构建 release 版 MCP，并在当前源码构建文本 worker。以下脚本导出两个版本的裁边图，保存原题与裁边坐标，重新生成上述笔宽对照。

```sh
python check-root-text.py --repo <Panache源码目录> --old <旧版MCP> --new <新版MCP> --out <输出目录>
```

[旧版二进制及样本摘要](old/manifest.json) · [本版二进制及样本摘要](new/manifest.json) · [原题与五次连写的输入及样本摘要](original-modes.json)
