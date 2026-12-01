# PR #88 性能与草稿往返复测

产品改动见 [PR #88](https://github.com/SXP-Simon/Panache/pull/88)。抗锯齿版基线为 `d5dd155`，本轮渲染、草稿和拖动修复均包含在 `940868e`。测量使用 Windows x64、Flutter 3.47.5 和 Rust 1.94.1。

## 精调拖动

同一台机器上的 Chrome 158 使用 AMD Radeon 610M 经 ANGLE D3D11 加速的 CanvasKit。每个构建运行同一份 `FinePreviewPainter`，纸页 1654 × 2339、750 个字块，预热 20 帧，随后连续采样 90 帧。选区分别为相邻双字、左上与右下的双字、连续 512 个字。测试按帧传入相同的位移与选区，覆盖实际画笔和 Flutter 帧调度；手势识别由 PR 的 widget 测试另验。

帧间隔来自 Flutter 的调度时钟。每个场景在同一 Chrome 进程中做四轮交替，汇总各版本的 360 个帧间隔计算中位数与 P95。GPU 查询单独运行。对各活动 WebGL2 上下文使用 `EXT_disjoint_timer_query_webgl2`，剔除 disjoint 和不完整样本，取同帧最长上下文的 elapsed 时间。它包括命令流上的等待，与屏幕呈现时间、GPU 利用率属于不同指标。

[浏览器原始采样](browser/results-browser.json) · [汇总](browser/browser-summary.json) · [图表](browser/browser-frame-times.png) · [Windows 原生 profile](browser/results-windows.json)

在新目录中检出 Panache，并安装 Flutter、Python 的 `websocket-client` 和 `matplotlib`。以下命令在此目录的 `browser` 子目录执行，`SOURCE` 为已有 Panache Git 检出。脚本从指定 revision 取源文件并使用锁定的 Dart 依赖。先生成两份临时 Flutter 工程。

```sh
python prepare_probe.py SOURCE d5dd155 before-src
python prepare_probe.py SOURCE 940868e after-src
```

分别在两份工程执行 `flutter build web --release --no-pub --no-wasm-dry-run -t lib/drag_bench.dart`。回到 `browser` 目录运行以下命令，Chrome 在其他位置时可传入 `--chrome`。

```sh
python browser_probe.py before-src/build/web paired.json near far dense --pair after-src/build/web --rounds 4
python browser_probe.py before-src/build/web baseline-gpu.json near far dense --timer
python browser_probe.py after-src/build/web final-gpu.json near far dense --timer
python plot_browser.py
```

Windows 原生样本在 profile 模式下采集 Flutter 帧间隔、build 和 raster 线程耗时。原生入口也支持连接的 Android 或 iOS 设备。用 `python prepare_probe.py SOURCE 940868e native-src --native` 生成工程，在该工程执行 `flutter run --profile -d DEVICE -t lib/drag_bench.dart --dart-define=BENCH_MODE=far`。可替换为 `near`、`dense`；日志的 `PANACHE_DRAG` 行包含样本。本轮没有连接手机真机。

## Rust 渲染

[三版热耗时与进程峰值](rust/measure.json)使用同一份[探针](../reproduce/probe.rs)与字体。分别在 `56239e8`、`d5dd155`、`a340944` 构建 release 可执行文件。可在独立检出的 `crates/handwriting-core/examples` 中复制探针为 `pr88.rs`，运行 `cargo build --release --locked -p handwriting-core --example pr88`。从仓库根运行该程序，第一参数指定输出目录，第二参数指定 `page` 或 `fine-page`。Windows 使用 [perf_measure.py](rust/perf_measure.py) 和 Python 的 `psutil`；三个程序分别放在该脚本旁并命名为 `old-release.exe`、`prof-before-release.exe`、`perf-final-release.exe`。每版每模式开四个进程交替测量，排除首次渲染和编码时间；内存指标取整个进程的峰值工作集。

[9 字体几何和像素探针](rust/perf_geometry.rs)与[六类稿件探针](rust/perf-cases.rs)可按同样方式编为 example，输出为逐页摘要。`rust` 目录中的 before/after 文本可直接比对。稀疏标签缓冲的[分配记录](rust/perf-owner-bytes.txt)以字节计，与整进程工作集分别统计。

## 旧客户端草稿

旧客户端为 `56239e8`，新客户端包含 `955ac38`。两端分别通过[真实生成入口](draft/probe.rs)得到 fine 图页。探针接收输出目录和 `old` / `new` 参数；六个页面包已随附。各端测试使用自身的 Workspace 和 SharedPreferences 适配器，偏好内存后端在每轮进程之间序列化到文件。平台写失败、缓存先于落盘更新的路径另由 PR 的单元测试覆盖。

将 `draft/old_client_test.dart`、`draft/new_client_test.dart` 分别复制到对应检出的 `app/test/interop_evidence_test.dart`。设置 `DRAFT_FIXTURE_DIR` 为包含六个页面包的空白测试目录，按表中顺序设置 `STAGE` 并在各自的 `app` 中执行 `flutter test test/interop_evidence_test.dart`。

| 进程 | STAGE |
|---|---|
| 旧 | `old2r.seed.2,old3r.seed.3` |
| 新 | `old2r.edit.2,old3r.edit.3,newidlr.seed.0,newedr.seed.0,newclr.seed.0` |
| 旧 | `old2r.changed.2,old3r.changed.3,newidlr.idle.0,newedr.edit.0,newclr.clear.0` |
| 新 | `newidlr.read.0,newedr.changed.3,newclr.cleared.0` |

[实际往返日志](draft/results.txt)覆盖重存、修改、删除和清空。跨版往返的保证以保存成功为前提。若在主稿已写、恢复数据尚未写完时强制结束，再直接用旧版重存，最后一次只改渐变的调整可能丢失。
