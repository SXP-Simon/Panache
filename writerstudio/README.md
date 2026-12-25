# 从 Panache 到写字机

[下载试笔包](guide/Panache-WriterStudio.zip) · [三档 A5 样本与全部草稿索引](guide/README.md) · [Flutter 与 WriterStudio 的实际窗口对照](qt-card/README.md) · [两页 MCP 样本](roundtrip/README.md)

首次使用请先保持写字机断开，按[试笔步骤](guide/先读我.txt)核对方向和起点。下方保留最早的单页透明 PNG 实验，整组代码和使用方法见 [#275](https://github.com/SXP-Simon/Panache/pull/275)。

## 首批单页实验

打开 liguofu.wsproj 或 yunyan.wsproj 查看单页静态笔路。两份工程都来自 [同一份实验记录](source.md)，纸张为 148 × 210 毫米。工程仅含笔路及纸张信息。上机前需在 WriterStudio 核对纸张原点、设备行程、笔尖宽度和抬落笔，先走空程。

左图是 Panache 原稿，右图是从 WriterStudio 0.4.5 生成的 G-code 解析出的路径，按 0.35 毫米圆头笔模拟。对照图只截取内容区。文件名以 -ink 和 -replay 结尾的 PNG 保留完整页面。未连接实机。

## 李国夫手写体与 Kalam

![两种输出的字形和版面](liguofu.png)

## 云烟体与 Patrick Hand

![两种输出的字形和版面](yunyan.png)

| 字体组合 | 工程路径 | 优化后落笔段 | 落笔长度 | 空程长度 |
| --- | ---: | ---: | ---: | ---: |
| 李国夫手写体与 Kalam | 552 | 468 | 2081.1 mm | 1169.7 mm |
| 云烟体与 Patrick Hand | 545 | 476 | 1904.7 mm | 1264.1 mm |

[Panache 导出实现](https://github.com/SXP-Simon/Panache/blob/d387add61a1da843c47c6376e49dc974437f7f6a/docs/writerstudio.md) 从排版后的透明墨迹提取中心线。两组的 CLI 和 MCP 工程逐字节一致。可在安装了 [WriterStudio](https://github.com/ZhengXieGang/WriterStudio/tree/ee21135c0331f4e16e9bae692ef7800e0b74e5f7) 及依赖的环境中运行 python check.py 复查工程读写与路径长度。脚本不连接串口。
