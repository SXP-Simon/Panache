# 用相同的排版重建试笔页

[返回试笔页](README.md)

这里的原稿只使用 Panache 随包字体。排版请求见 [sample.rs](sample.rs)，Flutter 的参数见 [preset.json](preset.json)。两边都选种子 0。只有在工作台逐字编辑和底图都关闭、字体为内置版本、纸张和文字不变时，才适合直接比较工程字节。本文命令在 Linux 执行。使用绝对路径和未使用的输出目录。

## Rust 排版到 WriterStudio 离线回放

[WriterStudio 0.4.5](https://github.com/ZhengXieGang/WriterStudio/tree/ee21135c0331f4e16e9bae692ef7800e0b74e5f7) 源码放在单独目录。准备 Python 3.11 或更新版本、Pillow、fontTools 和 Noto Sans CJK。两次运行分别让 WriterStudio 使用 Python 实现和可选的原生加速库。两次的工程、对照图和读数都一致。

```sh
export PYTHONPATH=/path/to/WriterStudio
export A5_SAMPLE=/path/to/pr-assets/writerstudio/guide/a5
cd /path/to/Panache
cargo build --locked -p handwriting-core
out="$(mktemp -d)/trial"
bash "$A5_SAMPLE/reproduce.sh" "$PWD" "$PWD/target/debug/libhandwriting_core.rlib" "$out"
for f in off.wsproj light.wsproj full.wsproj; do cmp "$A5_SAMPLE/$f" "$out/$f" || exit 1; done
```

[replay.py](replay.py) 用仓库的离线检查器打开、另存和重开工程，解析默认运动指令，核对格线、实心圆的圆心距离和四边留白。另以 40 像素/mm 在内存模拟圆头笔，检查字孔、标点和空心端子。图片只展示有墨迹的区域，工程保留整张纸。

## Flutter 重新导入参数和正文

按 Panache 的 [双引擎检查](https://github.com/SXP-Simon/Panache/blob/c6796720f207c9c301658ad8376fdda748852da7/docs/writerstudio.md#在-linux-上核对两个引擎) 准备 HTTP 服务和宿主机动态库。在 Panache 的 app 目录执行下列命令。执行前确认服务只监听本机，并使用未放置私人稿件的临时数据目录。

```sh
export A5_SAMPLE=/path/to/pr-assets/writerstudio/guide/a5
flutter test --no-pub --reporter expanded \
  --dart-define=LIVE_API_BASE=http://127.0.0.1:5006 \
  --dart-define=MOBILE_ENGINE_LIBRARY="$PWD/../target/debug/libhandwriting_bridge.so" \
  "$A5_SAMPLE/check_preset_test.dart"
```

[测试入口](check_preset_test.dart) 直接走应用的预设和文本导入，再请求三档补偿并逐个核对工程内容。它没有操纵系统文件选择器。FFI 测试指本机动态库接口，手机系统的保存权限和文件提供商需要用对应设备检查。
