# 单独调细的数字和英文是否写得全

![按 WriterStudio 默认回放绘制的局部对照](comparison.png)

三列分别是未单独调细、原实现调细后、修复后沿用同一稿件和设置。每列都是实际工程的 WriterStudio 默认回放。色彩用来区分组别，笔迹按直径 0.35 mm 的圆笔模拟。没有打开串口或执行运动指令。

- 首组使用神韵英子楷书，英文字体选 Handlee，数字跟随英文。正文从上到下依次为 `0123456789`、`ABCDEF`、`端点中文测量`。第二组另将全局笔画调细 2 px，墨迹浓度降到 45%。最下面的表格包含 `10`、`AB`、`88` 和 `xy`，同时测试格线和单元格文字。
- 纸张为 640 × 540 像素，宽 148 mm。每组使用同一个随机种子 23，字号 46 px，关闭实体笔宽补偿。三列使用相同的放大比例，省去外侧留白。
- 数值是上游默认生成后再解析所得的 XY 平面落笔长度。画布中某行原稿确实可见时，骤减到几毫米可以提示漏笔。长度接近并不能证明字形相同，需同时查看预览。用尺测量的实际墨迹会受笔尖、抬落笔和纸面影响。

## 用同一套稿件交叉检查

[未调细的对照稿](before/split-true-off.H.wsproj) · [漏写的同稿](before/split-true-both.H.wsproj) · [修复后同稿](after/split-true-both.H.wsproj) · [默认回放原始读数](results.txt)

| 默认回放的落笔距离 | 未调细 | 调细 2 px，修改前 | 调细 2 px，修改后 |
| --- | ---: | ---: | ---: |
| 数字 | 154.49 mm | 1.50 mm | 153.16 mm |
| 英文 | 122.03 mm | 3.24 mm | 121.66 mm |
| 中文对照行 | 194.11 mm | 194.11 mm | 194.11 mm |
| 含表格和中文的整页 | 538.56 mm | 387.92 mm | 537.89 mm |

51 组原稿的透明 PNG 逐字节不变。修改前后、两种模式合计 204 份工程。比较了 84 对中文行、24 对未调细的另一行，排序以外的坐标和笔画重复次数相同。36 对未启用或已全透明的工程文件逐字节相同。上游纯 Python 和原生加速各复跑一次，报告一致。

试验时，如果把较低门槛用于整页，其他行的抗锯齿轮廓也会被拾起。在形成最终墨迹前直接加深，则会把原本取整到 0 的字写出来。最终只在用到独立调细的页面，对相连的弱墨迹局部恢复。调细 1 px 的旧原稿有些笔画在扰动时已经分开，原图里没有墨迹的位置不会凭空接通。

## 复验

`before` 和 `after` 包含相同材料的两次导出。每个文件名下都有透明 PNG、混合工程 `.H.wsproj` 和纯中心线工程 `.C.wsproj`。用 `generate.rs` 生成的材料只包含本仓库的内置字体、固定文本和静态笔画。

- `split` 让英文字母和数字都用独立的 Handlee，`main` 全部使用主字体，`latin` 仅让字母使用 Patrick Hand。中间的 `true` / `false` 表示开启或关闭逐字微调。最后一个字段区分默认、仅数字、仅英文、数字和英文同时调细、叠加整体调细与半透明及其对照组。
- `table`、`flow` 与 `hidden` 核对表格、书写节奏以及极低透明度。`fade` 将全局浓度设为 40%，对第一行施加 0%、1% 或 2% 的逐字透明度。前两档的原始像素都为零，后一档仍有数字。
- `results.txt` 依次列出样本、模式、修复前后总长以及三个固定高度区间的落笔长度，单位为毫米。三个区间按每笔起点的画布纵坐标分组，边界为 145、224 像素，专为三行正文设计。表格只看总长度及预览。

准备 Rust 1.94.1 和 Python 3.10 以上。安装 Pillow、fontTools、Noto Sans CJK 字体。指定 WriterStudio 0.4.5 源码目录（含 `writerstudio/`）。可只运行最后一条命令并对照 `results.txt`。需要重新生成时，在两份 Panache 版本中分别运行 `cargo build --locked -p handwriting-core`。在新空目录放入 `run.sh`、`report.py` 和 `generate.rs`，按本机路径替换参数。

```sh
sh run.sh /path/to/before /path/to/before/target/debug/libhandwriting_core.rlib before
sh run.sh /path/to/after /path/to/after/target/debug/libhandwriting_core.rlib after
PYTHONPATH=/path/to/WriterStudio python3 -B report.py
```
