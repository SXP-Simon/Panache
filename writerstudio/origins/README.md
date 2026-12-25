# 为什么给每笔标个来源

![同一页的原生线、中心线和补线](layers.png)

同一份两页实验记录。画面用 WriterStudio 实际读回的静态笔路按 0.35 mm 圆笔模拟，截取相同的纸面区域。全部笔路仍保留在同一页同一对象内。表格、电路和 Ω 有原始画线信息。表格里的中文、数字等由最终墨迹提取中心线，额外的笔路只在较粗的笔画旁出现。

| 工程和页 | 原生 N | 中心线 C | 补线 E | WriterStudio 默认优化后的笔数 |
| --- | ---: | ---: | ---: | ---: |
| [混合](multi.wsproj) 1 | 34 | 547 | 144 | 569 |
| 混合 2 | 13 | 209 | 81 | 248 |
| [中心线](multi-centerline.wsproj) 1 | 0 | 714 | 145 | 570 |
| 中心线 2 | 0 | 218 | 82 | 249 |

与 [未记录来源的同一份工程](../project) 对照，混合工程从 153,854 增至 154,918 字节。去掉每页的 `stroke_kinds` 后 JSON 完全相同。两种模式各两页，用 WriterStudio 0.4.5 的 `generate_from_document` 逐行比较也完全相同。另通过原版 Qt 打开、切页、检查布局并回读临时运动文件。

将 [WriterStudio 源码目录](https://github.com/ZhengXieGang/WriterStudio/tree/ee21135c0331f4e16e9bae692ef7800e0b74e5f7) 加入 `PYTHONPATH`，准备 Pillow、fontTools 和 Noto Sans CJK，在临时目录运行 `python /path/to/origins/check.py`，会生成 `recheck.png`。请保留相邻的 `project` 目录。没有笔压、纸张或机械误差的实测。
