# 同一张实验记录表，三种页码

[整稿第 3 页](book.page-3.png)、[第二节第 2 页](chapter.page-2.png)、[只导出一页](second.page-1.png) 均为 WriterStudio 0.4.5 在 1480 像素纸宽下返回的原始 PNG。三者逐字节一致。以下是实际 Qt 主窗口，网格是应用的辅助线，工程里没有底纸。

![第二节的第 1 页](book.window-2.png)
![第二节的第 2 页](book.window-3.png)

## 工程和回执

`*.wsproj` 来自 Panache MCP stdio 实际导出。随附同名 JSON 回执仅删去本地绝对路径、稿件 ID 和导出 ID。采用 148 × 210 mm 纸，表中的路径数均在 WriterStudio 二次优化前读取。

| 范围 | 纸上笔宽 mm | 工程页数 | 笔路 | 原生 | 补线 |
| --- | ---: | ---: | ---: | ---: | ---: |
| [两节整稿](book.wsproj) | 0.35 | 3 | 398 | 9 | 0 |
| [只取第二节](chapter.wsproj) | 0.35 | 2 | 394 | 9 | 0 |
| [第二节第 2 页](second.wsproj) | 0.35 | 1 | 30 | 9 | 0 |
| [同页只取中心线](center.wsproj) | 0.35 | 1 | 26 | 0 | 0 |
| [同页轻补](light.wsproj) | 0.27 | 1 | 76 | 9 | 46 |
| [同页充分补偿](full.wsproj) | 0.27 | 1 | 76 | 9 | 46 |
| [整稿充分补偿](full-draft.wsproj) | 0.27 | 3 | 1163 | 9 | 765 |

轻补和充分补偿的笔路条数可以相同，笔路位置与长度仍有差别。实际效果要看用笔。WriterStudio 的预览有自己的线宽设定。

## 单机复验

- 使用这组 PR 的 Panache 代码、已准备的字体、Markdown worker 和 MCP Python 测试环境，在仓库根目录把 `PYTHONPATH` 设为 `$PWD/crates/panache-mcp/tests`。分别以编译好的 panache-mcp 绝对路径作为唯一参数运行 `probe.py`、`race.py`、`storage.py`。第一个脚本把工程写到新建的临时目录，其余测试在各自的临时目录工作。正式回归在 `crates/panache-mcp/tests/writerstudio_export.py`。
- 另用 [WriterStudio 原版源码](https://github.com/ZhengXieGang/WriterStudio/tree/ee21135c0331f4e16e9bae692ef7800e0b74e5f7) 和它的 Python、PySide6 依赖，把它的根目录加入 `PYTHONPATH`。把上表的七份工程复制到新的空目录，再运行 `HOME="$(mktemp -d)" python allqt.py <空目录的路径>/*.wsproj`。该脚本在工程旁生成 PNG，会覆盖同名图，请用副本。依次打开工程、切页、查布局、生成预览、用临时文件核对 G-code 回读，未连接设备。Qt 设置保存在内存，AI 服务关闭。
- 使用 `cmp book.page-3.png chapter.page-2.png` 和 `cmp book.page-3.png second.page-1.png` 比较同次运行的三张图。实测 7 份工程 12 页无布局告警，每页的运动文件均可重新解析。路径优化会合并相邻笔画，如整稿第 3 页由 30 笔变为 26 笔。

## 边界条件

1. 导出第 3 版 51 页期间，在收到第 32 页的进度后写入第 4 版。结果与事后指定第 3 版的回放逐字节相同，新第二节内容则不同。并发时具体页码随机器速度变化。
2. 两节各 100 页时，各自有 42,224、42,223 条路径。分别能保存，合并超过 60,000 条，全稿失败且未产生第三份文件。
3. 预留写盘预算小于成品，触发 `storage_failed`，检查数据库和目录都没有半成品。改选第 4 页后重试成功。
