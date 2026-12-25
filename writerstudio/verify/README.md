# 在 WriterStudio 里重放同一份笔路

用 WriterStudio 0.4.5（[ee21135](https://github.com/ZhengXieGang/WriterStudio/tree/ee21135c0331f4e16e9bae692ef7800e0b74e5f7) 的 Python 实现）。这些工程来自 Panache，手绘表格、公式、字母和数字由相同种子排版。

## 先看单页和整稿

| 整稿第 2 页 | 单独导出的第 2 页 |
| --- | --- |
| ![整稿第二页](whole.page-2.png) | ![单页](page-2.page-1.png) |
| [whole.wsproj](whole.wsproj) | [page-2.wsproj](page-2.wsproj) |

通过 Flutter 的 `writerstudio_live_test.dart` 从 HTTP 和宿主机 FFI 分别申请，三个场景的两端工程逐字节相同。两张图由上游 Qt 窗口的预览工具返回，PNG 字节也相同。成品第二页有 170 条路径，默认优化后成为 121 次落笔。整稿与单独选页的坐标和默认指令逐行一致。另用 [跨节样稿](../sections/) 比较第 2 节第 2 页与整稿第 3 页。

| 第一页原位置 | 右移 50 px、下移 20 px |
| --- | --- |
| ![微调前](whole.page-1.png) | ![微调后](moved.page-1.png) |
| [整稿](whole.wsproj) | [微调单页](moved.wsproj) |

一页 740 像素对应 148 mm。126 个点在文件中右移约 10 mm、Y 减少 4 mm，最大舍入差 0.0001 mm。左下角为工程原点。详见 [回放摘要](replay.txt)。

## 短笔会不会被优化掉？

对 [补线](../hybrid/)、[来源标记](../origins/)、[顺序](../route/) 和上述整稿共 8 份工程、14 页、8,263 条路径做了额外比较。将不超过 0.2 mm 的 722 条短笔按不超过 0.025 mm 的间隔采样，再量每个点到上游指令回放后最近线段的距离。

| WriterStudio 设置 | 至少一点离开原线 0.002 mm 以上 | 超过 0.05 mm | 超过 0.175 mm |
| --- | ---: | ---: | ---: |
| 关闭优化，抽稀 0 | 0 | 0 | 0 |
| 默认优化，抽稀 0 | 233 | 41 | 0 |
| 默认优化，抽稀 0.25 mm | 236 | 56 | 0 |

0.175 mm 是 0.35 mm 圆笔的半径。这批样稿中所有短笔的采样点仍落在模拟墨迹内。笔画可能被相邻路径覆盖，不能推断每个短笔都独立落笔、没有新增连线、闭环一定完好或更细的笔也一样。表格只分析短笔，抽稀过大会破坏小闭环的例子见 [起点及抽稀试验](../setup/results.txt)。

## 如何复查

在此目录设置 `PYTHONPATH` 指向上游源码，安装 `fontTools>=4.40`。用带有离线检查器的 Panache 代码，以下命令只检查本地文件，不会连接设备。按当前证据提交检出整个 `writerstudio/` 目录，避免后续增加样稿导致数量不同。

```sh
CHECK=/path/to/Panache/scripts/check-writerstudio.py
export PYTHONPATH=/path/to/WriterStudio
python3 -B "$CHECK" whole.wsproj --selected page-2.wsproj
python3 -B "$CHECK" moved.wsproj
python3 -B "$CHECK" ../sections/book.wsproj --selected ../sections/second.wsproj --book-page 3
python3 -B coverage.py "$CHECK"
python3 -B corpus.py "$CHECK"
```

[短笔逐页结果](short.txt) 中斜杠前表示至少一点不在笔迹内的短笔数，斜杠后表示全部点都不在笔迹内的短笔数。[工程清单](corpus.txt) 按内容去重，每行按页数、SHA-256、相对路径排列。此快照 67 份工程共 83 页，包含早期无来源标记的工程。指令只在内存中生成，没有连机试写。
