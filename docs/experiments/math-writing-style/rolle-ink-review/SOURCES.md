# 原题与真人笔迹的对照

## 如何读图

[原题整行](original-versus-human.png)的中栏和右栏分别以工整和潦草模式重排。第一题取截图可辨的罗尔定理片段，在第二、三行的导数处收住。第二题照录中央的完整分式。大写 Σ 在原图中没有出现，第三行将同一个根内式记成 Σ(x)。左栏是不同记录中与这些写法相近的真人算式。

[连续落笔](repeated-vs-human.png)中，每行左侧的 2 至 4 个符号都来自一次完整的真人书写。按原顺序取出对应轨迹，仅重排水平方向的间隔，保留同一组内的相对大小和高低。两个产品栏各导出同一行的五次落笔。[连续写五组 ∃ξ 和五个原题长分式](in-place.png)可看前后符号怎样相接。[修正前](before-human-repeat.png)使用产品提交 `f7cfe63c` 和同一组参照。

[四条完整真人原式](human-same-equations.png)和[三个与题图相近的例子](near-original.png)中，三栏使用相同数学内容。每个整式等比显示，各行独立缩放。真人段保存的是位置和时间，展示统一用圆笔重绘。可比较笔路和相对位置，原笔压无法还原。

## 记录与许可

数字笔迹来自 Google LLC 的 MathWriting 数据集及其贡献者。七条原始 InkML 与含其轨迹的对照图以 [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/) 在此 PR 资料分支分享。来自 Wikipedia 的 LaTeX 标签依原数据说明适用 [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/)。原始标签、数据集成员路径、源地址和 SHA-256 见 [provenance.json](provenance.json)。原始文件中的 `inkCreationMethod` 均为 `human`。资料未提供作者 ID，同一条记录内的重复字可以比较，不同记录无法确定执笔人是否相同。[数据说明与许可](https://github.com/google-research/google-research/blob/master/mathwriting/archive_readme.md)

| 笔迹 | 记录 | 连写图中使用的轨迹索引（从 0 开始） |
| --- | --- | --- |
| ∃ 两次 | [train/38a8c19769531c0b](inks/38a8c19769531c0b.inkml) | 0+1，10+11 |
| Σ 四次 | [train/e9c7fbe441eaeea4](inks/e9c7fbe441eaeea4.inkml) | 0，4，8，12 |
| ξ 三次 | [valid/01058e873802b3d2](inks/01058e873802b3d2.inkml) | 0，8，15 |
| 根号两次 | [valid/017c4e5970880570](inks/017c4e5970880570.inkml) | 2，6 |
| 集合中的 ∃c | [train/35717b5b3fa2011e](inks/35717b5b3fa2011e.inkml) | 整式 |
| 含 sin² 的分母根式 | [train/1e5e33fe83cccf09](inks/1e5e33fe83cccf09.inkml) | 整式 |
| x² + y² 上方的根号 | [train/75921ec2dc24dea1](inks/75921ec2dc24dea1.inkml) | 整式 |

## 复现

产品提交为 [b24bb8b](https://github.com/SXP-Simon/Panache/commit/b24bb8b4c4e61bb7fdccdf17c8a2f4e9429468d5)。在产品源码 checkout 内构建 `panache-mcp`、文本 worker，准备 Python MCP SDK 与 Pillow。将本目录复制到可写的目录 `$plates`，将 `$repo`、`$mcp`、`$worker` 设为源码、可执行文件与 `app/web/prepare-text-worker.js` 的绝对路径。以下为 PowerShell 命令。

```powershell
python "$plates/original_modes.py" $repo $mcp $worker "$plates/46"
python "$plates/original_modes.py" $repo $mcp $worker "$plates/22" --font 青叶手写体.ttf --size 22 --seed 71
python "$plates/compare-human.py" $repo $mcp $worker $plates cases
python "$plates/compare-human.py" $repo $mcp $worker $plates near-original
python "$plates/in-context.py" $repo $plates "$plates/46" "$plates/original-versus-human.png"
python "$plates/repeat-with-human.py" $repo "$plates/inks" "$plates/46" "$plates/repeated-vs-human.png"
```

生成端只设置字体、字号、种子、纸张和模式，保留产品默认笔迹扰动。每一列都经过建稿、排版和导出 ZIP。参数、原始输入、裁边与裁后 PNG 的 SHA-256 见 [46 px 记录](parameters-46.json)和[22 px 记录](parameters-22.json)。
