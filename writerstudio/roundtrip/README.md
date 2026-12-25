# 从一份实验记录到两页 WriterStudio 回图

[打开可试用的工程](sample.wsproj) · [核对结果](result.json) · [WriterStudio 0.4.5](https://github.com/ZhengXieGang/WriterStudio/tree/ee21135c0331f4e16e9bae692ef7800e0b74e5f7)

| 第 1 页　实验数据 | 第 2 页　坐标图与电阻计算 |
| --- | --- |
| ![第一节表格](page-1.png) | ![第二节坐标图和分式](page-2.png) |

两张 PNG 由 WriterStudio 官方 MCP 的 `render_preview` 返回。两页各有一个静态对象，未带字体、机器设置和外部图片。纸张为 148 × 210 mm，按 0.35 mm 圆笔预览。下载工程时请保留 `.wsproj` 扩展名。先断开机器，保存 WriterStudio 中的原工作，检查「机器控制 → 参数 → 读取」和旧起点，在「文件 → 打开」选择工程。

## 前两次回图暴露了什么

| 第一次 | 第二次 | 第三次 |
| --- | --- | --- |
| ![表格第一版](first/page-1.png) | ![表格第二版](second/page-1.png) | ![表格第三版](page-1.png) |
| ![图第一版](first/page-2.png) | ![图第二版](second/page-2.png) | ![图第三版](page-2.png) |

1. 表格贴着上下文。坐标轴的 U/V、I/A 经过公式排版变成很小的分数。在上游看是一个大对象，版面检查不能据此判断内部留白。
2. 调整字号和行距，单位改成 U (V)、I (A)，在计算式里保留单位。表格上下仍有点挤。
3. 从 Panache 的版面预览找出两个大块，表格缩到 90%，坐标图缩到 94%。保留第一版的五组数据和标线。以上是同一份示例的排版取舍，没有强制修改其他用户的表格比例。

## 工程里究竟有多少线

| 页 | 笔路 | 原生 | 中心线 | 补线 | 坐标点 | 优化前落笔长度 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 957 | 12 | 480 | 465 | 6,586 | 3,611.28 mm |
| 2 | 728 | 29 | 363 | 336 | 4,534 | 2,261.77 mm |

Panache 的 stdio MCP 保存两节内容，按当前版本查找表格和坐标图，每次微调后重新读取版面，在稿件版本 5 调用 `export_writerstudio`。生成时采用混合路径、轻补及固定种子 23。脚本确认内嵌附件与导出文件逐字节一致，再按上游窗口读回的 1,685 条路径核对 11,120 个坐标点、两页纸张、首笔落点和引用。两页均无版面检查告警，原文件未变。

## 如何复验

在包含这项测试的 Panache 分支根目录，按照 `crates/panache-mcp/README.md` 构建转换器和可执行文件。Linux 使用独立的 Python 3.12 环境、WriterStudio 的 `requirements.txt` 依赖及 `mcp==1.30.0`。这组图片使用 Qt 6.11.3，调试构建。最后一个参数使用尚未创建的路径。

```sh
python3 -sB scripts/tests/verify-writerstudio-mcp.py . /path/to/WriterStudio \
    target/debug/panache-mcp my-run
```

复验使用真实的 Panache MCP、上游 `writerstudio.ai.bridge`、离屏 Qt 窗口和内存设置。上游服务只在独立的本机回环端口接受本次样稿的 8 次固定调用。打开工程、列页后，每页切页、版面检查、取回 PNG。临时进程与用户配置隔开，串口禁用。复验结束后关闭监听。不要求与用户现有实例交互。没有验证物理标定、行程或试写结果。
