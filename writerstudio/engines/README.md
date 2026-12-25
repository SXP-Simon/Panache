# 同一份稿件从两条路径导出，能得到相同的笔路吗？

本次实测可以。Flutter 分别调用本机 HTTP 服务和移动端使用的 Rust C ABI 动态库。整稿、单独第 2 页、精调后第 1 页这三组工程，两端返回的文件逐字节相同。

![原生分式和手绘表格，以及甲字精调前后的毫米坐标](comparison.png)

## 可直接核对的文件

| 实验 | HTTP 服务 | 移动引擎 | 结果 |
|---|---|---|---|
| 两页整稿 | [whole.wsproj](whole.wsproj) | [whole.wsproj](ffi/whole.wsproj) | 每份 29,175 字节 |
| 单独导出第 2 页 | [page-2.wsproj](page-2.wsproj) | [page-2.wsproj](ffi/page-2.wsproj) | 与整稿第 2 页的 171 条路径、1,252 个坐标全部一致 |
| 移动“甲”字后导出第 1 页 | [moved.wsproj](moved.wsproj) | [moved.wsproj](ffi/moved.wsproj) | 全部 126 个点一起向右 10 mm、向下 4 mm，坐标误差小于 0.001 mm |

这张纸宽 740 像素，导出纸宽为 148 mm，每 5 像素对应 1 mm。向右移 50 像素、向下移 20 像素后，工程里的 X 增加 10 mm，Y 减少 4 mm。Y 变小是因为 WriterStudio 从纸张左下角开始计量。

在本目录运行 `python3 verify.py`，即可用 Python 标准库检查两端文件、原稿页码、所有坐标及精调位移。各文件也可在 WriterStudio 中直接打开。本次还用 WriterStudio 逐页离线读取、保存后回读，并核对生成的路径。测试在同一台 Linux 主机上完成，没有连接手机或实体写字机。这里的坐标误差只衡量文件转换，不能代表电机或笔尖的精度。

## 从 Panache 源码复现

在包含写字机服务和 Flutter 测试的 Panache 分支中，使用仓库指定的 Rust 和 Flutter 工具链。以下命令使用 Linux 和 Cargo 默认输出目录。先在仓库根目录构建两个引擎并启动仅监听本机的测试服务。

```sh
cargo build --locked -p handwriting-server --bin handwriting-server
cargo rustc --locked -p handwriting-bridge --lib --crate-type cdylib
HANDWRITING_FONT_DIR=assets/font_assets HANDWRITING_DATA_DIR="$(mktemp -d)" \
  HANDWRITING_LISTEN_ADDR=127.0.0.1:5006 target/debug/handwriting-server
```

另开终端，在同一仓库根目录运行以下测试。结束后可在第一个终端按 Ctrl+C 停止测试服务。

```sh
cd app
flutter pub get
flutter test --no-pub \
  --dart-define=LIVE_API_BASE=http://127.0.0.1:5006 \
  --dart-define=MOBILE_ENGINE_LIBRARY="$PWD/../target/debug/libhandwriting_bridge.so" \
  test/writerstudio_live_test.dart
```

测试使用 740 × 1050 像素画布、霞鹜文楷、Kalam 英文和数字、手绘表格、固定随机种子 0。两端都按 148 × 210 mm 纸张、0.35 mm 笔宽、混合模式和轻补偿生成。它会核对普通预览是否保留、单页笔路是否与原稿一致、精调位移是否正确，以及两端的整稿文件是否完全相同。图中的局部视图直接按工程坐标绘制。
