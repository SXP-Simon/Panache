# 图形与表格的手绘线条

画实验图时，人会先找准数据点，再从一点连到下一点。笔在两点之间可以略微偏转，到了下一点就得收回来。新增图形时先列出必须画准的位置，再决定哪些地方允许手腕移动。

## 哪些位置必须固定

| 对象 | 必须画准 | 可以变化 |
| --- | --- | --- |
| 实验折线 | 用户给出的每个坐标、线段中途接入的支线 | 逐段起笔和收笔，段内轻微偏转 |
| 函数图、圆 | 坐标系、定义域、曲线走势和闭合处 | 沿弧长连续变化，避免每个采样点都出现一次拐弯 |
| 导线与几何图形 | 端子、接点、拐角、闭合边 | 在两个相邻接点之间轻微起伏，短边减弱 |
| 交换图 | 箭头尖端、首尾切线、标签留白和双线间距 | 直、弯箭杆中部可有缓慢偏移 |
| 表格 | 行列交点、外框边界、单元格文字与整表排版尺寸 | 实线可弯曲和提按，虚线可改变落笔时长和间隔 |

这里的坐标都指图形内部坐标。整张图随页面笔迹旋转时，数据和辅助线应一起转动。判断交点有没有偏离，要在相同坐标系里比较。

## 怎样让笔迹自然

1. **先算几何。** 先完成测量、路径规划和接点分段。区分用户明确给出的顶点与为了描出曲线生成的采样点。前者要逐个经过，后者不需要反复落笔。
2. **让变化有连续性。** 沿一段线的弧长缓慢改变法向偏移，靠近两端逐渐收回到零。幅度同时受字号、可用段长和像素上限约束。箭头两端留出与箭头大小相关的直顺区间。很短的线可以保持原样。逐像素独立加噪会让线条发毛。
3. **把同一笔的部件放在一起处理。** 双箭杆先生成一条中心线，再沿法向分开，最后处理虚线与标签留白。表格外框向内弯，每两个交点之间单独安排完整的虚线段，首尾保留墨迹。检查笔尖的圆头有没有填平空隙。
4. **让随机变化可回放。** 使用文稿种子、图形位置和笔画序号取样。相邻平行线可以有差异。同一份输入、字体、参数和种子在同一引擎里重复预览或导出应一致。不要引入系统时间或依赖绘制顺序的全局随机数。
5. **保留旧稿。** 改变历史画法时检查精调版本选择、旧布局键回放和缓存。切换只影响墨迹的设置时保留精调位置。新稿的测量折线、交换图和虚线表格从 `Fine31` 使用新路径，旧版精调键仍使用原路径。

## 控制与实现入口

- 坐标图与交换图沿用现有位移和旋转扰动。三项 `perturb_x_sigma`、`perturb_y_sigma`、`perturb_theta_sigma` 全为零时，关闭这些图形的额外摆动。
- 表格单独由「手绘格线」控制，默认关闭。MCP 在建稿时传 `style.hand_drawn_tables=true`，或用 `tune_handwriting` 设置 `changes={"hand_drawn_tables":true}`。矩阵不受此开关影响。
- 查看 [坐标图与电路](../crates/handwriting-core/src/render/glyph/circuit.rs)、[交换图](../crates/handwriting-core/src/render/glyph/diagram.rs)、[表格](../crates/handwriting-core/src/render/glyph/table.rs)、[运笔取样](../crates/handwriting-core/src/render/glyph/gesture.rs) 和 [精调版本](../crates/handwriting-core/src/fine_edit.rs)。

## 如何验收

在仓库根目录使用内置字体生成样张。示例使用两个同为偶数的种子 42、84，可查出只靠奇偶翻转弯向的问题。另有一组 620 像素宽的小字号样张，检查虚线间隙和标签。

```sh
cargo run --locked -p handwriting-core --example pen_lines_gallery -- target/pen-a
cargo run --locked -p handwriting-core --example pen_lines_gallery -- target/pen-b
diff -qr target/pen-a target/pen-b
cargo test --locked -p handwriting-core --lib freehand_grid
cargo test --locked -p handwriting-core --lib coordinates
cargo test --locked -p handwriting-core --lib glyph::diagram
cargo test --locked -p handwriting-core --test circuit_render --test commutative_diagrams --test diagram_variation
```

先在正常阅读大小检查字和线的轻重，确认辅助线穿过数据点、支线没有断开、虚线仍能辨认。再放大看交点、箭头和留白。换种子时还会改变整图的角度，单靠两张图不相同无法证明线条本身有变化。几何测试要在变换前对比中心线，像素测试要检查交点墨量、单元格内文字和外框尺寸。提交效果图时保持前后样张的输入、种子与缩放比例一致。

### 在写字机上保留电路交点的含义

屏幕上画实心接点可以用很多条水平线填满一个圆。写字机若照着每一行扫，会反复浸墨。把这个圆压成一条中心线又可能恰好藏进横向导线里。混合导出记录圆心和两个边缘点，与导线使用同一次缩放、旋转和逐字移动。到纸面毫米坐标后，按笔宽生成从圆心向外相连的同心圈，作为一笔原生路径。文字补偿开关不参与这个决定。

- 扰动可以改变导线中段的走势。接点、线端、空心端口的缺口要保持相对位置。遇到圆面被空心端口切掉一部分，继续使用裁切后的像素，不能补回整个圆。
- 用普通交叉、`node[circ]`、`node[ocirc]` 和 `to[short,*-o]` 做成对对照。分别检查常规渲染和微调，换笔宽后还要在目标软件的默认优化路径上回读。两种交叉在纸面是否仍能认出，比路径条数更有解释力。
- 屏幕原图必须保持不变。相关测试在 `render::glyph::native::tests` 和 `writerstudio_hybrid`。接口与纸面限制见[写字机导出](writerstudio.md)。
