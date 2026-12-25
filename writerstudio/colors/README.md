# 直接在 Flutter 看每一笔的来源

用 [混合工程](../origins/multi.wsproj) 和 [仅中心线工程](../origins/multi-centerline.wsproj) 在 Flutter 组件测试中读取实际坐标。两页样本的笔宽都是 0.35 mm，轻补。保存时使用原工程字节。

| 放大到 256%，同一处表格和电路 | |
| --- | --- |
| ![混合](desktop-kinds-zoom.png) | ![仅中心线](centerline.png) |
| 混合。绿色的格线和电路继续使用原生笔路。 | 仅中心线。格线和电路也由墨迹提取。 |

[默认笔色](desktop.png) · [全页分色](desktop-kinds.png) · [手机首版](first-mobile.png) · [手机调整后](mobile-kinds.png) · [空程叠加](mobile-kinds-travel.png) · [英文深色手机](mobile-english-kinds.png)

绿色表示原生走线，蓝色为中心线，粉色为粗笔画的补线。橙色指抬笔后的移动。图例附各类笔数。关闭区分后回到单一墨色。仅含一种笔路或没有记录来源的旧页不会出现开关。

在 `app` 目录按 [工作台画廊](../workbench) 的步骤操作。把 `PANACHE_WRITERSTUDIO_PROJECT` 分别设为本说明开头两份文件的绝对路径，更换不同输出目录，源文件仍用 [multi.txt](../project/multi.txt)。测试命令如下。

```bash
flutter test --no-pub test/writerstudio_dialog_test.dart test/writerstudio_preview_test.dart test/writerstudio_project_test.dart
```

混合样本共 36 项通过，含 4 组可选截图。颜色来自 Flutter 预览。实际纸面受实物笔宽和 WriterStudio 后续优化影响。
