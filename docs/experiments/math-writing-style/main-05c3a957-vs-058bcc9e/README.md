# 两道原题和一页完整笔记的三栏对照

左栏由 PR 的 `main` 基线 [05c3a957](https://github.com/SXP-Simon/Panache/commit/05c3a957e93864c72fe1674b468b1f3508c1622e) 独立构建的 release MCP 导出。右两栏来自本 PR [058bcc9e](https://github.com/SXP-Simon/Panache/commit/058bcc9eb1d7a7fa3bcc34967244b7d27032deff)，分别显式指定工整、潦草。各栏使用相同的 Markdown、文本 worker、李国夫手写体、种子 23 和页面参数。

- [最初两道题](original-main-neat-loose.png)使用 46 px。第一题照录截图可辨的区间和导数，末尾按截图截断。第二题取截图中央完整分式。每行三栏都用相同的裁框，保留墨迹原像素。
- [六行课堂演算](notebook-main-neat-loose.png)使用 36 px。三栏分别整页排版导出。图中保留整页位置与留白，并以相同倍率缩放。
- [九份原始 PNG](pages)由各自 MCP 的 ZIP 导出取得。[清单](manifest.json)包含各栏转写、纸张、裁框、字体和二进制哈希。三种输出的转写和画布尺寸按题一致。第一题的 main 与工整逐像素一致，分式和整页有差异。

复跑使用对应提交各自的 release MCP。源码目录需有文本 worker，Python 需安装 MCP SDK 和 Pillow。

```sh
python compare.py --repo "$REPO" --main "$MAIN_MCP" --head "$PR_MCP" --out "$OUT"
```
