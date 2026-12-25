# 调细后，怎样保住一个字的形状

在 [#306 的识别样本](../scripts) 里，调细 2 px 的 Handlee 反而比调细 1 px 连贯。看左边透明原稿，字母已经碎了。一个字里的各块各自平移和旋转，会把原来很浅的连接扯开。写字机按原稿走，也跟着多次抬笔。把同一字符的位移、转角和旋转中心统一后，仍允许不同字有不同倾斜，每一笔也保留自己的浓淡。

![透明原稿、透明度切片和默认指令回放](motion.png)

这组三行采用 640 × 540 原稿，148 mm 宽。第二列固定门槛只用于看清原稿变动。第三列由 [WriterStudio 0.4.5](https://github.com/ZhengXieGang/WriterStudio/tree/ee21135c0331f4e16e9bae692ef7800e0b74e5f7) 直接读取工程，用默认参数生成运动指令后重新解析。对照用的原稿和工程在 [原先的目录](../scripts/after)，更新的文件在 [motion-page](motion-page)。没有接入设备。

## 五款字体，两种微调状态

固定文本为数字、英文和中文三行。数字、英文使用相同的内置英文字体，主字体用神韵英子楷书。画布 840 × 460，纸宽 148 mm，笔宽 0.35 mm。使用混合模式并关闭补偿。每个粗细值的 60 份稿件包括 5 款字体 × 3 个字号 × 2 个种子 × 微调开关。下面的笔数只算前两行，按回放中的落笔段计。墨块数指透明度大于零、横竖或斜向连通的区域数。

| 单独调细 | 墨块总数 | 回放落笔段 | 落笔长度合计 | 落笔段减少 / 相同 / 增加 |
| --- | ---: | ---: | ---: | ---: |
| 0 px | 773 → 773 | 1909 → 1909 | 10.73 → 10.73 m | 0 / 60 / 0 |
| 1 px | 1080 → 782 | 3549 → 1849 | 10.19 → 10.72 m | 52 / 7 / 1 |
| 2 px | 918 → 868 | 2274 → 1865 | 10.83 → 10.79 m | 27 / 31 / 2 |

未调细的 60 对 PNG 和工程内容都一致。全部 180 对中文行的透明度逐像素相同。连笔和粘连都能减少笔数，不以笔数单独判断好坏。第五组保留了反例，30 px 的 Shadows Into Light 在种子 912、关闭微调时从 38 笔增加到 40 笔。小字号、紧字距的字孔和相邻数字仍需放大看。

![未调细、原先的碎片扰动、新的共同旋转中心](fonts.png)

[逐项数据](results.csv) · [统计](stats.txt) · [图中原工程和原稿](original) · [图中更新的工程和原稿](pivot)

## 旧稿是否还能重开

在原版本取得微调标识后，给第一个字加上位移、108% 缩放、13° 旋转和 75% 不透明度，隐藏第二个字。把同一条记录交给两个版本。九个样本含独立粗细、英文连写、中文、公式和表格。[字框和基线、PNG、混合笔路、纯中心线共 36 对文件](compat.tsv) 逐字节一致。比较 [原版记录](old-edits.txt) 和 [新版记录](new-edits.txt) 时，`local` 代表新建微调，`replay` 代表重用原版记录。未调细、加粗、没有对应字符的对照样本沿用原标识。

## 复验

在两个源码目录分别运行 `cargo build --locked -p handwriting-core`。准备 Python 3.11 或更高版本、Pillow、fontTools 和 Noto Sans CJK。按实际路径设置变量，保留本目录与相邻 `scripts` 目录。图中只存放选出的样稿。下面的命令会在新目录生成全部对照材料。

```sh
export PYTHONPATH=/path/to/WriterStudio
old=/path/to/previous-checkout
new=/path/to/current-checkout
left=$old/target/debug/libhandwriting_core.rlib
right=$new/target/debug/libhandwriting_core.rlib
sh run.sh "$old" "$left" old-matrix
sh run.sh "$new" "$right" new-matrix
python3 -B measure.py old-matrix new-matrix >measured.csv
python3 -B analyze.py measured.csv
cmp measured.csv results.csv
sh compat.sh "$old" "$left" old-edits
sh compat.sh "$new" "$right" new-edits ../old-edits
for f in new-edits/*-replay*; do cmp "$f" "old-edits/$(basename "$f")" || exit 1; done
python3 -B gallery.py ../scripts/after motion-page
python3 -B gallery-extra.py
```

第一张图的样稿也可用 `sh ../scripts/run.sh "$new" "$right" new-page` 重建，随后用 `python3 -B gallery.py ../scripts/after new-page` 绘图。上游可选原生库开启和关闭时，本次 `measure.py` 产生的 CSV 一致。
