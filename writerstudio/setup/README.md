# 打开工程后，落笔位置还会变吗？

![两页旧起点对照](marker.png)

同一纸面首点在两页都是 (10, 190) mm。纸高为 210 mm，默认把纵坐标从纸张左下换到左上，两页都从 20 mm 起写。在 WriterStudio 0.4.5 中，沿用旧参数也会沿用旧的写字起点。普通画布标记把**有内容区域的左下角**对到指定位置。这里两页分别高 30 和 80 mm，都对到 Y = 5 mm 后，首点就成了 5 − 30 和 5 − 80。两页在版面检查中仍然正常。

图中只比较这一个标记和默认方向。登记过物理位置的标记另有坐标换算，不能套用这个差值。请保留原始设置并在断开机器时先逐页复核。确认现有手动标记已失效，才用「移除手动标记点」并重新标定。还要检查纸张、方向、原点、抬笔和可达行程。

| 读取方式 | 速度示例 | X 反向 | 原手动标记 |
| --- | ---: | --- | --- |
| 使用上次使用的参数 | 1234 | 是 | 保留 |
| 从文件读取无机器配置的工程 | 4400 | 否 | 清空 |

这些数字只用来分辨读取方式。请勿把示例值当成机型建议。另存时上游窗口会写入本机参数、字体路径，且可能丢弃 Panache 提供的来源信息。分享前检查副本。

## 复核方法

- [WriterStudio 0.4.5 原始代码](https://github.com/ZhengXieGang/WriterStudio/blob/ee21135c0331f4e16e9bae692ef7800e0b74e5f7/writerstudio/ui/main_window.py#L2772) · [起点换算](https://github.com/ZhengXieGang/WriterStudio/blob/ee21135c0331f4e16e9bae692ef7800e0b74e5f7/writerstudio/ui/main_window.py#L3827) · [完整读数](results.txt)
- 在包含上游依赖的环境中，从本目录运行 `PYTHONPATH=/path/to/WriterStudio python3 -sB probe.py`。保留相邻的 [两页样本](../hybrid/both.wsproj)。使用上游的工程、窗口方法和指令生成器，面板和设置放在内存中。禁用串口、套接字和文件写入。此处用上游 Python 实现，未启用可选原生加速。
- `draw.py` 用 Pillow 和 Noto Sans CJK 从读数画出上图。日志也列出尺寸边界、轴向、短笔合并和小环抽稀的独立例子。抽稀半径过大可能把小环压缩成一个点，建议从 0 开始。
- [桌面提示](desktop.png) · [中文窄屏](mobile.png) · [英文窄屏](mobile-english.png)。Flutter 测试渲染，使用真实工程。没有连接硬件。
