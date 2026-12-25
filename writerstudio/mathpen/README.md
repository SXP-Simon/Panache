# 保留转折和交点，少走重复的坐标

![同一支笔经过的坐标和上游回读](math-points.png)

绿色表示格线，粉色点是导出工程中的坐标。箭头的横线原来连续取了 72 个点，实际只需要起点与终点。弧线、格线、原始控制点和共享交点仍需保留。最右列是 WriterStudio 0.4.5 默认优化后的坐标按 0.35 mm 圆笔模拟。

| 内容 | 几何坐标数量 | 默认 G-code 文本大小 | 缩减 |
| --- | ---: | ---: | ---: |
| ⇒ | [1,018](before/arrow.wsproj) → [406](after/arrow.wsproj) | 29,192 → 12,060 字节 | 58.7% |
| Ω | [1,158](before/omega.wsproj) → [854](after/omega.wsproj) | 30,385 → 22,231 字节 | 26.8% |

两个样本各 6 条格线、198 个格线坐标和 9 个共享位置均保留。比较用了有方向的线段，反转箭头、丢掉端点或接点都会失败。对实际回放，逐段双向取每个顶点到对方折线的最短距离，最大约 0.00141421 mm。上游输出会四舍五入到千分之一毫米，允许 0.0015 mm。未实测电机速度，缩减比例仅指指令文件字节数。

将 [WriterStudio 源码根目录](https://github.com/ZhengXieGang/WriterStudio/tree/ee21135c0331f4e16e9bae692ef7800e0b74e5f7) 加入 `PYTHONPATH`，准备 fontTools、Pillow 和 Noto Sans CJK。在此目录副本运行以下两行即可用已有工程重新检查。也可在 Panache 根目录将前后两个服务程序的绝对路径作为参数运行 `verify_writerstudio_math.py`，脚本会启动临时本机服务并导出相同的两套样本。

```bash
python verify_writerstudio_math.py before after
python points.py
```
