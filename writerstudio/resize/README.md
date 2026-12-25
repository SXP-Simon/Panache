# 窗口变窄之后，还在看同一张表吗？

在 [真实两页工程](../origins/multi.wsproj) 中，切到第 2 页，放大到 160%，拖动到表格，打开空程和区分笔路，再把窗口缩窄、放宽。以下画面来自 Flutter 的离屏组件测试。

| | 第 1 步，宽屏 | 第 2 步，窄屏 | 第 3 步，再次放宽 |
| --- | --- | --- | --- |
| 原先 | ![开始](original/desktop-01-wide.png) | ![重置到了第一页](original/desktop-02-narrow.png) | ![仍在错误页](original/desktop-03-wide.png) |
| 修正后 | ![开始](corrected/desktop-01-wide.png) | ![保留了第二页](corrected/desktop-02-narrow.png) | ![回到原视点](corrected/desktop-03-wide.png) |

只保留第几页还不够。屏幕变窄时，原来的像素距离在纸上会对应另一个位置。现在先记录纸面中心的毫米坐标，等新布局确定后重新换成像素偏移。到达边界时会限制平移，以免纸移出画布。

在应用目录运行 `flutter test --no-pub test/writerstudio_dialog_test.dart`。复核宽窄窗口和大字号转换时的页号、缩放、图例、空程及纸面中心位置，再重新生成，检查新工程会重置视图。上述修正后两张宽屏 PNG 逐字节一致。

另有 [真实 Linux 桌面集成](linux)，在独立 Xvfb 窗口中运行实际应用和受令牌保护的 Rust 本地服务，覆盖原生 GTK 文件选择器。该组使用单独录入的两页实验笔记，路径数与上面的组件测试样本不同。

将 Linux 应用经 GTK 实际保存的 [Panache.wsproj](linux/results/Panache.wsproj) 交给 WriterStudio 0.4.5，用真实 Qt 主窗口打开并逐页调用布局检查、渲染预览与临时运动文件回读。两页均无布局告警。[第 1 页](Panache.page-1.png) 为 892 条路径，优化后 682 笔。[第 2 页](Panache.page-2.png) 为 445 条路径，优化后 332 笔。固定种子并关闭随机涂改，便于复核分式、数字和表格的位置。
