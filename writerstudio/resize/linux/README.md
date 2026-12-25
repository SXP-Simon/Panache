# Panache 写字机导出 · Linux 桌面复验

[工作台](results/workbench.png) · [写字机预览](results/plot-single.png) · [笔路分色](results/plot-kinds.png) · [空程与缩放](results/plot-travel.png) · [两页工程](results/Panache.wsproj)

用两页伏安法实验记录检查从编辑到落盘的完整流程。测试启动 Panache 的 Linux 程序和真实 Rust 服务，使用独立 Xvfb 显示器及临时应用配置。它只在本机保存文件，不连接写字机或发送运动命令。

## 本次结果

[Linux 桌面集成测试通过](verification.txt)。应用使用 `fb2e1088` 的分色功能和窗口尺寸切换修复，预览组件的 SHA-256 以 `15529d64` 开头。服务端采用包含电路接点修复的 `3b79d69b`，主要文件的完整摘要见 [源码清单](SOURCE.sha256)。

在第 2 页放大至 160% 并拖动后，缩小窗口、进入窄屏设置、返回预览并恢复窗口，页码、缩放比例、笔路分色与空程均保持不变。GTK 保存窗口取消后可重试。保存的两页工程共 171,868 字节，与生成预览的工程逐字节一致。共检查 1,337 笔、8,270 个坐标点，全部位于纸面范围内。

| 页码 | 原生 | 中心线 | 补线 | 合计 | 坐标点 | 落笔长度 (mm) | 空程长度 (mm) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 1 | 353 | 538 | 892 | 5,121 | 2,903.68 | 2,928.62 |
| 2 | 9 | 153 | 283 | 445 | 3,149 | 2,074.16 | 1,921.19 |

空程按同一页内相邻笔路的终点与起点间直线距离计算。WriterStudio 优化顺序后，空程可能变化。

## 如何复跑

准备与这份测试匹配的 Panache 源码，在 Linux x86-64 终端按仓库说明启用 Flutter 和 Rust。桌面编译需要 Clang、CMake、Ninja、pkg-config 和 GTK 3 开发文件。CargoKit 调用 Rust stable 工具链。虚拟显示和原生文件对话框测试还需要 Xvfb、xauth、dbus-run-session、xdotool、ImageMagick 的 import 命令和 Mesa 软件渲染支持。首次运行可能需要下载依赖。

假定本目录与源码目录 `Panache` 同级。从本目录执行以下命令，目标目录 `replay` 应尚不存在。

```bash
(cd ../Panache && cargo build --locked --target-dir target -p handwriting-server)
LC_ALL=C.UTF-8 LANGUAGE=C GDK_SCALE=1 bash run-linux.sh ../Panache ../Panache/target/debug/handwriting-server replay
(cd replay && sha256sum -c SHA256SUMS)
```

三个参数依次指定源码根目录、同一版本的 Linux 服务端程序和新建的结果目录。临时目录需要允许执行程序。建议选择不含中文或空格的临时目录，便于原生文件名输入。命令为测试进程指定单倍显示比例和英文 GTK 对话框标题，供脚本定位保存窗口。

脚本复制应用与插件源码，复用仓库字体和 SDK 缓存。Flutter 会在临时副本里执行 `flutter test --no-pub -d linux`。运行结果只包含 Panache 窗口截图、两页工程和文件校验清单。原生 GTK 保存对话框参与测试，不进入截图。

## 人工核对

1. 在[工作台](results/workbench.png)确认两页普通预览已生成，右下角同时可用「导出 PDF」「导出图片 ZIP」「写字机」。
2. 打开[写字机预览](results/plot-single.png)，检查单页、纸宽 210 mm、笔宽 0.35 mm。选择 A5、全部、混合与轻补，更新后[翻到第 2 页](results/plot-multi.png)。纸张应为 148 × 210 mm。
3. 打开[区分笔路](results/plot-kinds.png)。绿色是原生格线，蓝色是中心线，粉色是补线。再打开[显示空程](results/plot-travel.png)，橙线表示两笔之间的移动。
4. 放大到 160% 并拖动画面，依次切换到 [1280 × 720](results/plot-standard.png)、[760 × 900](results/plot-compact.png) 并恢复大窗口。确认仍位于第 2 页，分色与空程保持开启。测试会比较画面中心对应的纸面位置，偏差应小于 0.01 mm。这个阈值用于检查软件视图，不表示设备精度。
5. 在 GTK 中取消保存，再次保存时原样接受文件名 `Panache.wsproj`。检查落盘字节与生成预览的服务端工程一致，并重新解析、逐条核对两页笔路和来源。切页、缩放、调整窗口与取消保存都不应触发重新生成。

## 核对随附文件

只核对样例时，运行前两条命令即可。第二条命令需要 Python 3.8 或更高版本。它会检查两页纸张尺寸、坐标范围、静态笔路和来源数量，并按工程中点的顺序分别计算落笔与空程长度。最后两条命令用于比对本地源码。

```bash
(cd results && sha256sum -c SHA256SUMS)
python3 inspect_project.py results/Panache.wsproj
sources="$PWD/SOURCE.sha256"
(cd ../Panache && sha256sum -c "$sources")
```

`SOURCE.sha256` 记录本次验证涉及的主要界面、渲染源码和锁文件。渲染器和字体版本会影响截图，以单次运行内的断言及文件核对为准。

工程可在 WriterStudio 中打开检查。实际使用前应按设备逐页核对纸张、原点、行程和用笔条件。本测试不覆盖机械运动和纸上效果。
