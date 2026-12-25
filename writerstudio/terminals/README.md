# 同一个接点写几遍

![按笔路分解的端子](comparison.png)

接在一起的两条支路可以各自给端点加标记。屏幕上只看见一个圆，导出的混合笔路却会画两个。用相同的笔先后沿一条线走两遍，可能洇墨或磨破纸面。

- 实心接点最小样本为 `\draw (0,0) to[short,*-*] (2,0) to[short,*-*] (4,0);`。中间接点在两个分支都标了星号。
- 空心端子把两处 `*-*` 改为 `o-o`。两圈的手绘扰动有细微差别，逐点比较无法识别它们代表同一端子。
- 两级 RC 电路取自仓库 `crates/handwriting-core/tests/fixtures/realistic-circuits.json` 的 `loaded-rc-ladder`。第二级电容和通向输出的短线共同标了一个点。旧工程第 50、51 笔的 37 个点完全一致。
- 另测在星号后显式补写 `node[circ]{}` 的情况。三组只标一次的对照样本，在透明原稿、中心线和混合三种输出中均逐字节不变。

修复限定在同一张电路图、相同标记类型和相同栅格中心。实心点还要半径一致。每个端子保留首次记录，普通引线、补线、裁切过的实心区域仍按原规则处理。两次原始绘图仍然执行，保持图片和随机数顺序不变。

[原工程](before) · [修复后工程](after) · [逐项读数](results.txt)。图中绿色和红色用于区分笔次，指令回放在内存里完成。中间三列把笔路放大到同一框内，实际墨迹宽度取决于实体笔尖。

## 离线复验

在修复前和修复后的 Panache 代码中分别运行 `cargo build --locked -p handwriting-core`，用各自生成的库执行下方命令。使用 Bash，Rust 1.94.1，Python 3.10 以上及 WriterStudio 0.4.5 的 Python 源码、fontTools、Pillow 和 Noto Sans CJK。复算附带数据只需最后一条命令。

```sh
sh run.sh /path/to/old /path/to/old/target/debug/libhandwriting_core.rlib old-copy
sh run.sh /path/to/new /path/to/new/target/debug/libhandwriting_core.rlib new-copy
diff -qr old-copy before
diff -qr new-copy after
PYTHONPATH=/path/to/WriterStudio python3 -B report.py
```

文件名中 `.H.wsproj` 表示混合模式，`.C.wsproj` 表示纯中心线。模拟笔宽 0.35 mm，补偿关闭。报告通过 WriterStudio 默认文档流程生成并重新解析，未连接设备。只将本地重新生成的文件交给上游，勿替换成外部未知工程。
