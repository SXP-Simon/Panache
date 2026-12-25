# 为什么两个等大的接点会多绕或少绕一圈

![原始工程笔路和修复后笔路](comparison.png)

同一条导线的两端各有一个实心接点。画在纸页上的接点先经过旋转，用一个圆心和两条半径表示。半径由两个边缘点分别减去圆心得到。如果先对这三个点取整，再相减，误差会叠加。

单看坐标，误差远小于笔尖宽度。但算法需要决定写一圈、两圈还是三圈，圈数只能是整数。两端半径接近分界时，细微差别可以让其中一端多绕或少绕一圈。将舍入推迟到笔尖轨迹确定后，两个端子恢复相同的圈数。工程仍保留四位毫米小数。

## 怎样比较

所有稿件使用 `\begin{circuitikz}\draw (0,0) to[short,*-*] (2,0);\end{circuitikz}`，开启逐字微调，随机种子 23，纸面笔宽 0.35 mm，粗细补偿关闭。选取接近换圈门槛的纸宽、画布和旋转角度，再加上远离分界的两组对照。这里的 A4、A5 均按纸宽换算，高度跟随原画布比例。

| 样本 | 画布 px | 纸宽 mm | 字号 px | 旋转 | 缩放 |
| --- | --- | --- | --- | --- | --- |
| a5 | 1464 × 2077 | 148 | 46 | 30° | 100% |
| a4 | 1541 × 2179 | 210 | 46 | 17° | 121% |
| small | 984 × 1396 | 148 | 22 | 17° | 121% |
| control | 740 × 1050 | 148 | 46 | 0° | 100% |
| off-boundary | 740 × 1050 | 148 | 46 | 17° | 121% |

用 0.35 mm 笔时，前两处分界是 0.455 mm 和 0.742 mm。它们分别来自 `(0.48 + 0.82 × 圈数) × 笔宽`。查看[逐端半径](radii.txt)和[离线回放](results.txt)。

- `a5` 的右端原来写两圈，修复后写一圈。WriterStudio 默认回放全页落笔长度从 21.339 mm 减到 20.443 mm。
- `a4` 的右端原来写两圈，修复后写三圈。默认回放全页落笔长度从 40.265 mm 增至 42.058 mm。
- 五份稿件的透明 PNG、纯中心线工程均逐字节相同，混合工程里的导线坐标和接点中心也保持一致。普通对照的圈数不变，单个环上的点可能有末位小数差异。

这些数值说明笔尖走线如何变化。实物洇墨、笔压和设备精度还需要上纸确认。测试中没有连接串口。

## 复验

在两个版本的 Panache 中分别执行 `cargo build --locked -p handwriting-core`。使用 Rust 1.94.1、Python 3.10 以上、Pillow、fontTools、Noto Sans CJK 和 WriterStudio 0.4.5 的 Python 源码。仅复核附件时，在本目录执行最后两条命令。重新生成时，先复制本目录的脚本和 `basis.jsonl` 至新的空目录，以避免覆盖已有工程。

```sh
sh run.sh /path/to/old /path/to/old/target/debug/libhandwriting_core.rlib before
sh run.sh /path/to/new /path/to/new/target/debug/libhandwriting_core.rlib after
PYTHONPATH=/path/to/WriterStudio python3 -B report.py
python3 -B basis.py
```

每组 `.H.wsproj` 为混合模式，`.C.wsproj` 为纯中心线。同名 `.png` 是透明原稿。图中两端的轨迹从工程读取，右上角的长度来自 WriterStudio 默认生成后在内存中重新解析的轨迹。只把可信的本地样本交给上游。

`basis.jsonl` 保存每个端子的原始采样。依次是样本名、端序号、画布宽高、毫米纸宽、圆心及两个边缘点的画布坐标。`basis.py` 用两种舍入顺序分别计算笔路，逐点与附带工程比对。若要从源码重新采样，在 Panache 的**临时副本**根目录执行以下命令，先把 `folder` 换成此目录的绝对路径。

```sh
folder=/path/to/evidence
cat "$folder/inspect.rs" >> crates/handwriting-core/src/writerstudio.rs
cargo test --locked -p handwriting-core --lib inspect_prequantization_bases -- --nocapture --test-threads=1 \
  | grep -o 'RADIUS_SAMPLE .*' | sed 's/^RADIUS_SAMPLE //' > basis.jsonl
diff -u "$folder/basis.jsonl" basis.jsonl
```
