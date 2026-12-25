# 从 Panache 到 WriterStudio，先离线看一页

先保存 WriterStudio 里正在编辑的文稿，保持机器断开。在「机器控制 → 参数 → 读取」里核对当前用的是上次参数。下载 [off.wsproj](../a5/off.wsproj)，用「文件 → 打开」载入，按 **Ctrl+G** 生成 G-code 预览。G-code 是机器移动笔尖、落笔和抬笔时使用的指令。

![从 Panache 保存 A5 试笔页，用 WriterStudio 打开并预览落笔和空程](results/handoff.png)

- **看方向和位置**　A5 竖放，宽 148 mm、高 210 mm。图文在上半页，左上角箭头朝上。灰色网格辅助对齐，表格的实线才会写到纸上。
- **看笔尖怎么走**　蓝线是落笔，红色虚线是抬笔移动。检查起点、轴向、抬笔高度和机器行程。工程不包含机器参数，原先留下的起点标记可能让整张稿偏移。
- **看粗细**　回到 Panache，放大表格里的 `6.09`。先看小数点与数字是否分开，再看 `6` 和 `0` 的字孔。如果确实要加深，先试轻补。实写前用同类废纸试一小段。

## 为什么在 WriterStudio 里显得更细

![上下两排分别是 Panache 的圆笔模拟、WriterStudio 的笔尖路径，三列依次关闭补偿、轻补和充分补偿](results/width.png)

Panache 按所选的 0.35 mm 笔宽模拟墨迹。WriterStudio 0.4.5 的[主画布](https://github.com/ZhengXieGang/WriterStudio/blob/ee21135c0331f4e16e9bae692ef7800e0b74e5f7/writerstudio/ui/items.py#L1301-L1337)和[指令预览](https://github.com/ZhengXieGang/WriterStudio/blob/ee21135c0331f4e16e9bae692ef7800e0b74e5f7/writerstudio/ui/gcode_preview.py#L243-L254)用屏幕细线画路径。在本次 Qt 绘制环境下，线宽分别约为 1.6 和 1.3 像素。

只在关闭补偿的工程副本中把笔宽标注 `metadata.panache.pen_mm` 从 0.35 改成 1.20，保留原来的路径。两次打开时统一缩放顺序，整页、画布局部和指令预览逐像素相同，指令逐行相同。**换笔时请在 Panache 填入新笔宽，重新生成工程。** 补偿会增加实际路径，纸上的粗细还受笔尖、纸张和洇墨影响。

两排都是实际窗口的原尺寸局部。画面中心对准同一格，距纸张左边 99.50 mm、上边 86.25 mm，每毫米约 31.77 像素。[Flutter 试笔原图](../inspect/README.md)来自写字机对话框测试，系统保存框由测试替代。这里的 WriterStudio 截图使用真实的 Qt 文件选择框打开相同工程。第一张步骤图为便于阅读缩放了截屏，保存按钮单独截取。

## 三份工程的结果

点击工程笔路数看载入后的完整窗口，点击离线落笔数看对应的指令预览。

| 混合笔路 · 0.35 mm | 工程笔路 | 其中补线 | 离线落笔 | 落笔长度 | 空程 | 画布放大 |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| [关闭](../a5/off.wsproj) | [317](results/off-window.png) | 0 | [216](results/off-gcode.png) | 1.30 m | 1.17 m | [小数点](results/off-detail.png) |
| [轻补](../a5/light.wsproj) | [532](results/light-window.png) | 215 | [310](results/light-gcode.png) | 2.20 m | 1.31 m | [小数点](results/light-detail.png) |
| [充分](../a5/full.wsproj) | [597](results/full-window.png) | 280 | [411](results/full-gcode.png) | 2.27 m | 1.45 m | [小数点](results/full-detail.png) |

三个文件各有一页、一个笔路对象，没有参考图。每份文件载入后的点坐标和闭合状态与各自输入逐一相符。每档都有 16 条原生笔路和 301 条中心线。WriterStudio 默认优化笔序、合并部分笔路，所以落笔次数可能少于工程笔路数。解析预览窗口里的指令，三档落笔次数都与窗口显示一致。

本次使用全新设置，没有手动起点。按半径 0.175 mm 的圆笔计算，回读路径离纸边最近 32.475 mm。这里验证的是离线指令和屏幕显示，未连接写字机。其他起点、参数或机器的结果可能不同。更多材料见[可编辑试笔页和 80 mm 量距方法](../a5/README.md)及[默认指令的圆笔模拟](../a5/comparison.png)。

## 复验

在 Linux 准备 Python 3.11 或更新版本、[WriterStudio 0.4.5 源码及运行依赖](https://github.com/ZhengXieGang/WriterStudio/tree/ee21135c0331f4e16e9bae692ef7800e0b74e5f7)、`libseccomp.so.2` 和 Noto Sans CJK SC。本次使用 PySide6 6.11.3，浅色主题，未加载 WriterStudio 可选的原生加速库。保留本目录与 `../a5`、`../inspect/after` 的相对位置，使用新的输出目录。

```sh
cd /path/to/pr-assets/writerstudio/qt-card
python3 -Bs verify.py /path/to/WriterStudio ../a5 "$(mktemp -d)/results"
```

[verify.py](verify.py) 先禁止网络套接字和串口操作，在临时主目录使用内存设置，关闭 AI 服务，再离屏启动 Qt 主窗口。脚本触发[打开工程](https://github.com/ZhengXieGang/WriterStudio/blob/ee21135c0331f4e16e9bae692ef7800e0b74e5f7/writerstudio/ui/main_window.py#L2883-L2896)和[生成预览](https://github.com/ZhengXieGang/WriterStudio/blob/ee21135c0331f4e16e9bae692ef7800e0b74e5f7/writerstudio/ui/main_window.py#L3896-L3921)的菜单操作，在 Qt 文件选择框中选择样本副本。不使用 MCP，不发送指令。长指令的行号在本环境首次显示时可能挡住行首，脚本在文本框按 Ctrl+End 再按 Ctrl+Home 刷新布局，并核对文本逐字未变。

[boards.py](boards.py) 使用三张现有 Flutter 截图和新捕获的 Qt 窗口制作上面两张图。工程和 Flutter 原图都按 SHA-256 校验。[result.json](results/result.json) 记录版本、尺寸、笔数、长度、留白和对照哈希。缩放历史不同会使整页视图的抗锯齿略有差异，复验时先恢复 100% 再适应页面。不同平台的字体和抗锯齿也可能改变截图像素，笔宽对照只比较同次运行中两个工程的对应画面。
