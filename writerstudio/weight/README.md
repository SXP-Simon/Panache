# 笔宽补偿

[导出实现](https://github.com/SXP-Simon/Panache/tree/fd08b1a699bfa3402401508f2b423f2f49f5b9b7/crates/handwriting-core/src/writerstudio) · [原稿、透明 PNG 和字体组合](../)

![按笔宽补偿前后](weight.png)

左列是原稿，右三列是 WriterStudio 0.4.5 的 generate_from_document 默认分组模式导出 G-code，再以 0.35 mm 圆头笔回放。同一份透明墨迹，比例 10 像素/毫米。a 为李国夫手写体和 Kalam，b 为云烟体和 Patrick Hand。文件名末尾 off、light、full 分别表示单线、轻补和充分补偿。工程只含静态路径，不附串口和设备指令。

## 调整过程

![三种阈值下的数字](iterations.png)

第一轮只过滤短于 1.4 倍笔宽的片段。第二轮提高到 3.5 倍，并收紧偏移条件。定稿在充分补偿下用 2.35 倍，给侧线做三点平滑，轻补单独采用 3.5 倍。每组固定了版式、字号、种子和回放笔宽。

metrics-4.json 列出工程路径数、优化后落笔段数、落笔和空程长度（mm）。score 依次为覆盖率、精确率、Dice 重叠系数，单位为百分比。把透明原图的 alpha 峰值归一化到 255，回放时以四倍分辨率画圆头线后缩回原尺寸，两张图都以 128 为阈值。覆盖率是交集占原稿面积的比例，精确率是交集占回放墨迹面积的比例。Dice 等于两倍交集面积除以两张图的墨迹面积之和。它只描述模拟像素的相似度，不反映真实书写质量。

## WriterStudio 打开后的画布

![WriterStudio 0.4.5 离屏 Qt 窗口实测](a-4-full.window.png)

Qt 离屏测试加载了 a 的充分补偿和 b 的轻补工程，执行 open_project、check_layout、render_preview 和 export_gcode。两份工程都核对过落笔段数。窗口显示的是软件自己的视图线宽。没有连接写字机。
