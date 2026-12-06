# 潦草数学直笔的首尾对照

用 [bbab50b](https://github.com/SXP-Simon/Panache/commit/bbab50b20b1bbe7a0dcd900a38975dc9f7671309) 和 [cddd874](https://github.com/SXP-Simon/Panache/commit/cddd8740717a461d7d9ce1c4e0a7c2af52bdbda2) 的 release MCP 分别建稿并导出透明 PNG。两列都是潦草模式，使用李国夫手写体、种子 23 和默认笔迹扰动。46 px 展示原尺寸，72 px 另以相同倍率放大两列端点。[五个 ∃、五个 √x 与原题](loose-five-and-fraction.png) · [端点放大](loose-endpoints-72.png)

每列将一笔的透明度累加为等效墨宽，校正倾斜后与该笔中段的中位数比较。由笔尖向内，第一次达到中段墨宽 70% 时的距离用来描述细尾的长度。圆头的最后几个边缘像素也会落在这个范围，形状请看同尺度局部。此指标用于比较两次导出。[逐列测量与位置](measurements.json) · [旧版输入、裁边和摘要](old/manifest.json) · [新版输入、裁边和摘要](new/manifest.json)

李国夫 46 px 的五个 ∃，下横左端的细尾从 7–8 px 变为 1 px。五条 √x 顶线右端从 7–9 px 变为 1–2 px。72 px 原题的分数线和根顶原先分别有 14 和 13 px 的渐细段，现在分别为 2 和 1 px。第一个 ∃ 的上、中、下横在新版 46 px 图中分别为 2.06、2.07、2.06 px。

安装 Python MCP SDK 和 Pillow，在 Panache checkout 构建文本 worker，执行

```sh
python inspect-loose-tips.py --repo <源码目录> --old <旧MCP> --new <新MCP> --out <输出目录>
```

[原题整行](original-versus-human.png)、[真人与两种模式的连续书写](repeated-vs-human.png)、[同一真人算式的三列对照](human-same-equations.png)、[相关真人算式](near-original.png)保留先前的 MathWriting 参照，新版产品列以本提交重新导出。真人轨迹 © Google LLC，含其轨迹的对照图按 [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/) 分享。出处、原始记录与编排方法见[原题资料说明](../rolle-ink-review/SOURCES.md)。另附完整分母在 [46 px](in-place.png) 与 [22 px](in-place-22.png) 下的五连写。