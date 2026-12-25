# 在同一个小数点上比较笔宽

这两组截图来自 Flutter 的写字机对话框。控件、工程解析、缩放、平移、刷新和保存状态都用应用代码。测试驱动替代了工作台外壳和系统文件选择器，按操作返回 Panache 导出的真实文件。图上显示工程里的笔路，WriterStudio 之后还可以改笔序、合笔。

## A5，同一张表里的 6.09

用 [可编辑试笔页](../a5) 的三档工程。先放大五次，拖动到小数点。保持纸宽、笔路模式和选页不变，只调整粗细补偿。横坐标从纸面左边起，纵坐标从纸面上边起，单位 mm。

| 手机 | 关闭 | 轻补 | 充分 |
| --- | --- | --- | --- |
| 原先 | ![原先关闭](previous/mobile-sample-off.png) | ![原先轻补](previous/mobile-sample-light.png) | ![原先充分](previous/mobile-sample-full.png) |
| 更新后 | ![保持位置关闭](after/mobile-sample-off.png) | ![保持位置轻补](after/mobile-sample-light.png) | ![保持位置充分](after/mobile-sample-full.png) |

原先调到轻补时回到整页，中心是 (74, 105) mm。现在三次均为 (99.50, 86.25) mm，缩放 10.4858 倍。可以直接比较 6 的小圈、0 的内孔和小数点。[桌面关闭](after/desktop-sample-off.png) · [桌面轻补](after/desktop-sample-light.png) · [桌面充分](after/desktop-sample-full.png) · [WriterStudio 的优化后回放](../a5/comparison.png)

## 两页工程，换笔路模式

打开[混合模式](../origins/multi.wsproj)的第二页，放大两次，开启空程和分色，切换到[仅中心线](../origins/multi-centerline.wsproj)。图中的线条颜色会跟随新工程更新。

| 混合，第二页 | 原先切换到仅中心线 | 现在切换到仅中心线 |
| --- | --- | --- |
| ![混合笔路](after/desktop-book-hybrid.png) | ![退回第一页](previous/desktop-book-centerline.png) | ![仍在第二页](after/desktop-book-centerline.png) |
| [手机混合](after/mobile-book-hybrid.png) | [手机原先](previous/mobile-book-centerline.png) | [手机现在](after/mobile-book-centerline.png) |

桌面与手机都停在第 2 页，缩放 256%，视图中心为 (75, 75) mm。保留空程和分色开关。仅有一类笔路时会按原规则隐藏图例。改稿、换纸宽、改页码或切换单页和整稿，回到适合新内容的整页视图。刷新期间不显示旧工程。保存时核对最后一份返回的字节。

[原先的坐标](previous/view.txt) · [更新后的坐标](after/view.txt) · [三档实际输入和两种引擎对照](../a5/REPRODUCE.md)

## 复验

先在原版与更新版的 `app` 目录按项目说明准备 Flutter 依赖和本地化文件。把 `inspect`、`a5` 和 `origins` 放在同一目录下。在本目录运行下列命令，输出到新目录。

```sh
python3 -B gallery.py /path/to/previous-checkout run-before
python3 -B gallery.py /path/to/current-checkout run-after
diff -u run-before/view.txt run-after/view.txt
```

[gallery.py](gallery.py) 复用 `app/test/writerstudio_dialog_test.dart` 里的测试驱动，在临时目录运行 [gallery.dart](gallery.dart)，不改应用源码。全程使用已有工程，在手机尺寸和桌面尺寸各检查一次两类切换。四对操作前截图的 PNG 逐字节一致。
