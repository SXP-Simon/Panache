# 整体调细后还有多少字迹？

![同页透明原稿、旧输出与两种修复后回放](comparison.png)

同时放入手写字母、表格、导线、实心接点和删除线。页面为 740 × 1050 像素，对应整张 148 × 210 mm 纸。笔宽 0.35 mm，关闭补偿。表格和字母变细以后，实心点仍然很深。用最深颜色的三分之一作全页门槛，原稿上明明可见的细线也会被滤掉。

原来的减细滤镜会给细线保留约 30% 的墨量。旧方法在这张图上要求像素的 Alpha 至少达到 85，而上方导线最深处的 Alpha 只有 65。修复时按滤镜实际保留量给门槛设上限。混合模式还能直接使用原始曲线和接点，局部变形、裁切或可能被擦掉的区域仍需从可见墨迹提取中心线。独立透明 PNG 转换器没有原始编排参数，仍按原规则转换。

| 整体笔画粗细 | 混合模式工程落笔长度 | WriterStudio 默认回放落笔长度 |
| --- | --- | --- |
| 1.0 px | 495.016 → 495.016 mm | 495.238 → 495.238 mm |
| 0.0 px | 502.543 → 502.543 mm | 503.129 → 503.129 mm |
| -0.5 px | 492.210 → 502.543 mm | 492.546 → 503.129 mm |
| -1.0 px | 448.152 → 502.465 mm | 448.516 → 502.944 mm |
| -2.0 px | 13.657 → 502.337 mm | 13.657 → 502.816 mm |

表内均为整页数据。0 和 +1 px 的两种工程在修复前后逐字节一致，五张透明原稿也分别完全一致。WriterStudio 可能连接近邻端点，默认回放长度和工程统计可能有差异。

[修复前](before) · [修复后](after) · [各组混合与中心线读数](results.txt)

## 离线复核

在修复前、后的两份 Panache 源码各执行一次 `cargo build --locked -p handwriting-core`。使用 Rust 1.94.1、Python 3.10 及以上、WriterStudio 0.4.5 的 Python 源码、fontTools、Pillow 和 Noto Sans CJK。最后一条命令单独用来核对附带数据。

```sh
sh run.sh /path/to/old /path/to/old/target/debug/libhandwriting_core.rlib old-copy
sh run.sh /path/to/new /path/to/new/target/debug/libhandwriting_core.rlib new-copy
diff -qr old-copy before
diff -qr new-copy after
PYTHONPATH=/path/to/WriterStudio python3 -B report.py
```

`.H.wsproj` 是混合模式，`.C.wsproj` 为仅中心线。图中笔路由 WriterStudio 默认文档流程在内存中生成和回读，按 0.35 mm 圆头笔模拟。未连接设备。请勿用来源不明的外部工程替换本地样张。
