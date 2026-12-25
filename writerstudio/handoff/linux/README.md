# 保存工程，按需复制路径

| GTK 保存完成 | 用户点击「复制路径」后 |
| --- | --- |
| ![保存回执](ready.png) | ![复制回执](copied.png) |

这里用 Linux 原生客户端和真实 Rust 服务生成两页 A5 实验记录。第一次取消 GTK 保存窗口，第二次保留默认文件名并确认保存。随后点击 Panache 提供的「复制路径」，没有打开其他应用。

为了检查是否意外覆盖已有内容，测试先在专用 Xvfb 显示里写入一段固定文字。另一个进程通过 GTK 3 读取同一显示的剪贴板。取消时、保存成功后尚未点击时都应读到原文。点击后，独立 GTK 读取和 Flutter 的文本读取都应与保存位置逐字相同。测试还核对了工程字节、每页笔路和预览，服务退出后关闭专用显示。

[运行记录](verification.txt) · [主要源码摘要](SOURCE.sha256) · [测试入口](writerstudio_linux_test.dart) · [独立 GTK 核对](read-clipboard.py)

## 怎样复查

在 Linux x86-64 机器准备仓库规定的 Flutter、Rust、可运行的调试版 handwriting-server，以及完整的 Flutter 和 Cargo 依赖缓存。还需 GTK 3 开发包、Clang、CMake、Ninja、pkg-config、Python 3、Xvfb、xauth、xdotool、dbus-run-session、ImageMagick 的 import 和 Mesa 软件渲染支持。下面假定 Panache 源码与本目录同级，replay 是一个新目录。

```bash
sources="$PWD/SOURCE.sha256"
(cd ../Panache && sha256sum -c "$sources")
LC_ALL=C.UTF-8 LANGUAGE=C GDK_SCALE=1 CARGO_NET_OFFLINE=true \
  bash run-linux.sh ../Panache ../Panache/target/debug/handwriting-server replay
(cd replay && sha256sum -c SHA256SUMS)
```

运行器创建源码副本、临时用户目录、独立 Xvfb 显示和会话总线，按进程号检查每个目标窗口。脚本只截取受测 Panache 窗口，原生文件选择器和实际路径没有写进公开图。这里覆盖 Linux X11 环境的本地路径，未连接写字机，也未验证其他平台、文件提供商或远程 URI。
