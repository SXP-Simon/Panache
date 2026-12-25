# 同页有深色插图，淡字还在吗？

[原稿和工程](before/) · [更新后](after/) · [118 对数据](results.csv) · [原稿和回放](comparison.png)

![正文被插图盖过，局部淡字意外补粗](comparison.png)

上排是 Handlee、手绘格线、独立插图。笔色不透明度 22%，手写部分的最高 Alpha 为 56。插图约 254，原先整页门槛为 85。混合模式里有 9 条手绘格线不会经过识别，表格里的数字和上面一行文字都被漏掉。仅中心线时连格线也没留下。

| 模式 | 文字和格线 | 插图 | 默认回放落笔次数 | 默认回放落笔长度 |
| --- | --- | --- | ---: | ---: |
| 混合 | 9 条原生不变，0 → 85 条中心线 | 3 条不变 | 8 → 44 | 170.71 → 324.89 mm |
| 仅中心线 | 0 → 90 条中心线 | 3 条不变 | 3 → 43 | 35.61 → 324.18 mm |

下排同一页排了两个 B，关掉位置、转角和浓淡的随机变化。全局 40%，下方字再调到 30%。实测上方 Alpha 峰值 102、下方 31。宽度识别门槛为 51。旧逻辑为了能追踪淡字，允许把下方字的弱墨迹提到 85，高过了宽度门槛。现在恢复值最多 34。上方字的 5 条补线全部保留，下方字 44 条中心线仍在，5 条补线归零。充分补偿下，默认回放从 333.99 mm 降至 228.98 mm。目标是避免凭空加深一笔。固定笔尖本身不会变浅。

## 为什么不用整页一个更低的门槛

1. 直接把门槛降到正文峰值的三分之一会多收插图边缘。22% 的[试验版样本](global)中插图从 3 条变成 4 条。即使正文完全透明，插图坐标也会改变。
2. 最终保留整页的常规门槛，给可能漏写的弱墨块一个较低门槛。沿用八邻域识别，检查丢掉的面积和位置。全局调细的稿件沿用已有的细枝处理。调淡后的普通笔画与不随笔色变动的插图各用自己的不透明度。
3. 固定深色插图，改变笔的浓淡。将 [整页降低](limits/global.txt) 和 [按墨块处理](limits/component.txt) 逐行对照。20 档 × 两种模式，后者 40 份的插图都和 100% 的参考稿逐坐标一致。数字精度或字和图直接相接时仍可能影响识别，应放大检查。

## 怎样复验

固定 740 × 1050，整页纸宽 148 mm，实际回放由 [WriterStudio 0.4.5](https://github.com/ZhengXieGang/WriterStudio/tree/ee21135c0331f4e16e9bae692ef7800e0b74e5f7) 默认参数生成，再由它自己的解析器读回。没有连接设备。47 对透明 PNG 一致。23 份插图类原稿各检查两种模式，24 份局部调淡原稿各检查三档补偿，共 118 对工程，其中 79 对内容相同。上游纯 Python 和原生加速生成的 CSV 一致。

- `flat` 走墨迹图层，`fine` 开启逐字调整，`direct` 用非图层路径。名称含 `tint` 的对照用笔色 Alpha，`tinted` 让插图也跟随笔色。`H` 为混合，`C` 为仅中心线。
- `pair-40-255-30` 表示全局 40%，笔色 Alpha 255，下方字 30%。统计中 `main` 是正文或上方的 B，`detail` 是插图或下方的 B。`N` 为原生，`C` 为中心线，`E` 为补线。长度均为 mm。
- 只收录部分可直接查看的文件。完整数据可按下面的命令复建。用两个已执行 `cargo build --locked -p handwriting-core` 的源码目录。图需要 Python 3.11 或更新版本、Pillow 和 Noto Sans CJK。

```sh
export PYTHONPATH=/path/to/WriterStudio
old=/path/to/previous-checkout
new=/path/to/current-checkout
sh run.sh "$old" "$old/target/debug/libhandwriting_core.rlib" old-run
sh run.sh "$new" "$new/target/debug/libhandwriting_core.rlib" new-run
python3 -B report.py old-run new-run >measured.csv
cmp measured.csv results.csv
python3 -B gallery.py old-run new-run
sh limits/run.sh "$new" "$new/target/debug/libhandwriting_core.rlib" sweep
python3 -B limits/measure.py sweep >measured.txt
cmp measured.txt limits/component.txt
```

额外的 20 档对照只对一页保留上方 550 px，换算纸高为 110 mm。横纵毫米比例相同。`chart_same` 比较插图的全部笔画坐标，忽略整笔之间的排序。`limits/global.txt` 记录中间试验版，直接把按全局不透明度算出的峰值同时应用在整页。
