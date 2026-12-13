# 个人档案往返

测试数据仅使用 [开源字体衍生笔路](../opensource/README.md) 和 [引导画板模拟手势](../guided/README.md)。dashboard.png 和 profile.png 由 Flutter 组件在测试字体列表中展示 guided 档案，改名为「山河手记」。导出的模拟档案可用内置的霞鹜文楷试写。原始用户照片、压力和时序不进入交换文件。

## 复现

请在素材分支的独立副本中执行。应用与测试脚本使用 feat/handwriting-preview。配置 MCP Python SDK、PYTHONPATH、PANACHE_MARKDOWN_WORKER 的方法见开源字体实验。先把 exchange 下六份生成的 .panache-profile.json 移至备份目录或从干净的空输出目录开始，保留其它脚本及平级素材。MCP 不覆盖已有文件。

1. 把 PANACHE_FONT_DIR 指向四份开源字体的目录，运行 `python roundtrip.py PATH_TO_MCP export morning evening`。将字体目录切换为应用 assets/font_assets，运行 `python roundtrip.py PATH_TO_MCP export guided`。
2. 将 profile_exchange_test.dart 复制到应用 app/test 里，PANACHE_EXCHANGE 指向素材 exchange 目录的绝对路径。从 app 运行 `flutter test test/profile_exchange_test.dart`。测试用应用的档案接口和内存存储适配器保存，重建 Workspace 并恢复档案。检查参数与字形数，随后通过交换格式重新序列化。
3. 换回各自的字体目录，将第一步两条命令中的 export 换成 import 分别运行。使用新的独立 MCP 存储，导入 Flutter 文件并按档案编号和版本应用。脚本比较 JSON 内容、同种子导出 PNG 及两份开源整页样张。

## 核对

见 [SHA-256](sha256.txt)。三组在相同的 Windows 引擎、字体和排版参数下分别逐字节一致。这验证的是通过 Flutter 存储、编辑接口和 MCP 交换的稳定性。各平台字体栅格化、不同的纸张、缺失的字体和更换种子都可能改变结果。
