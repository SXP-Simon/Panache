# 保存后，怎样把路径交给 WriterStudio

保存工程后，桌面上看得到「复制路径」时，点击可以把本次写入的文件位置复制到剪贴板。先保存 WriterStudio 里已有的工作，确认要使用的窗口，再选「文件 → 打开」粘贴该路径。在 GTK 打开窗口可以用 Ctrl+L，macOS 可以用 ⇧⌘G 显示输入位置的面板。

![保存成功](desktop-saved.png)
![确认复制](desktop-copied.png)

这是 Flutter 工作台底部的截取。载入 [两页实验记录](../roundtrip/sample.wsproj) 的真实工程字节，在组件测试里模拟系统返回值。复制失败只提示改用手动选择，仍保留已经写好的文件。程序不会自动把路径写入剪贴板，不会打开其他程序。

| 返回值 | 客户端行为 |
| --- | --- |
| Linux 或 Windows 的绝对路径 | 由用户点击复制原路径，中文和空格保留 |
| macOS 本地 file URL | 先解码为本地路径，再按需复制 |
| 只有文件名、文档提供商 URI、远程 URI | 保留保存提示，隐藏复制操作 |
| 手机 | 保存到所选位置，再把工程传到电脑 |
| Web | 提示去浏览器下载列表确认，见 [下载回执](../websave/) |

[英文桌面](english-saved.png) · [英文复制结果](english-copied.png) · [中文窄屏](mobile-saved.png) · [英文窄屏](mobile-english-saved.png)

从 Panache 的 `app/` 目录运行 `flutter test test/writerstudio_dialog_test.dart test/writerstudio_cancel_test.dart`。测试覆盖取消、重试、文件写入失败、复制前剪贴板保持、选择后只复制路径、剪贴板异常、中英文浏览器回执和不适用的路径格式。没有使用外部服务或实体写字机。

## 真实 Linux 桌面复查

[完整 GTK 复验与脚本](linux/) · [保存完成](linux/ready.png) · [点击复制后](linux/copied.png) · [运行记录与摘要](linux/verification.txt)

隔离的 X11 显示中使用完整原生客户端和 Rust 服务，取消后再次确认 GTK 文件选择器。独立 GTK 进程在取消时和保存后仍读到原剪贴板，点击「复制路径」后读到实际保存位置。两页文件 171,868 字节，与生成预览的工程逐字节相同。测试只共享是否匹配，不展示实际绝对路径。上方截取的组件图和此处的桌面实测使用两份不同样稿。
