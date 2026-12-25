# 只调低一条导线的不透明度

![在深色字母旁逐级调淡导线](comparison.png)

用 Panache 的逐字微调只改变一条水平导线，其他文字和图形保持不变。透明图上 35% 的导线清楚可见，同页字母却把转换门槛抬高，旧工程里这条线和完全隐藏时一样都消失了。

修复后，能够直接保留的原生笔路先核对调整后的可见性。对需要提取中心线的局部墨迹，只在写字机转换阶段按实际减淡比例帮助识别，最多提高至识别门槛。完全透明、整数舍入后为零的部分仍然留白。单色定宽笔无法在纸上重现屏幕灰度。

| 选中导线的不透明度 | 混合模式工程落笔长度 | WriterStudio 默认回放落笔长度 |
| --- | --- | --- |
| 0% | 130.284 → 130.284 mm | 130.377 → 130.377 mm |
| 20% | 130.284 → 178.706 mm | 130.377 → 178.799 mm |
| 35% | 130.284 → 178.706 mm | 130.377 → 178.799 mm |
| 55% | 179.021 → 178.706 mm | 179.114 → 178.799 mm |
| 100% | 178.706 → 178.706 mm | 178.799 → 178.799 mm |

表内均为整页数据。0% 和 100% 的两种工程在修复前后逐字节一致，五张透明原稿也分别完全一致。图片裁取字母和水平导线区域。35% 与 100% 恢复到同一条原生路径。WriterStudio 可能连接近邻端点，默认回放长度和工程统计可能有差异。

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
