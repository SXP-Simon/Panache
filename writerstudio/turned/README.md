# 旋转时，圆心和半径也要跟着动

![两种角度的局部坐标对照](comparison.png)

这是针对内部几何函数的构造测试。当前交换图的斜标签只解析行内公式。通过常规文字输入，尚不能把一个完整电路作为这种标签来绘制。这个例子没有给交换图添加新语法，也没有将合成案例当成用户工程或实机效果。

## 如何读图

先把真实电路 `\begin{circuitikz}\draw (0,0) to[short,*-*] (1,0);\end{circuitikz}` 解析为电路节点，直接交给 `math_sequence_at`，再调用旋转函数 `turned`。它与斜标签使用相同的三倍采样。两个方向分别旋转约 −33° 和 +41°。

- 灰色来自实际位图。蓝色是绘制同一段线的笔路。每个接点用一个圆心和两条半径表示，经过缩放和旋转后仍可以确定接点的位置、大小和方向。
- 修复前，右端圆心仍在横坐标 165 px，超出图框。图中用箭头标明其方向。这里测量的是旋转函数输出的局部坐标，后续页面检查还可能改用中心线。
- 修复后，四个圆心都回到相应的引线端点，原有位图和导线逐项一致。[两次测量](results.txt) 使用旋转后图像的像素单位。圆弧按测试取到的圆心与两个边缘点绘制。

## 复验

`before.jsonl` 和 `after.jsonl` 各有两项，保留位图、导线和接点三点组。安装 Pillow 和 Noto Sans CJK 后，在本目录用 `python3 -B report.py` 即可核对原始数据并重画。仅阅读附件无需构建 Panache。

如需从源码取得两份记录，分别准备修复前、后两个干净的临时副本。下面的命令会把探针附加到**临时副本**的测试模块。先将 `folder` 改成此目录的绝对路径，在各自的 Panache 根目录运行一次，第二次将 `before` 改为 `after`。

```sh
folder=/path/to/evidence
stage=before
cat "$folder/inspect.rs" >> crates/handwriting-core/src/render/glyph/diagram/tests.rs
cargo test --locked -p handwriting-core --lib inspect_turned_junctions_for_review -- --nocapture --test-threads=1 \
  | grep -o 'TURN_SAMPLE .*' | sed 's/^TURN_SAMPLE //' > "$stage.jsonl"
diff -u "$folder/$stage.jsonl" "$stage.jsonl"
```

`parser.rs` 另行核对普通输入能否产生该节点。[结果](parser.txt) 包含顶层电路、两种 JSON 转义方式和普通积分标签。只有第一种直接得到电路节点。若要复跑，先运行 `cargo build --locked -p handwriting-core`。下例使用默认构建目录。

```sh
rustc --edition=2024 -L dependency=target/debug/deps \
  --extern handwriting_core=target/debug/libhandwriting_core.rlib "$folder/parser.rs" -o parser
./parser
```
