# 原题与真人笔迹

产品栏取自 [Panache 4f7c0038](https://github.com/SXP-Simon/Panache/commit/4f7c0038a7434161280dcfbfd6abd0d1c648079d) 的 release MCP，通过建稿、排版、ZIP 导出获得。46 px 采用李国夫手写体、种子 23；22 px 采用青叶手写体、种子 71。同一行两种模式使用相同的纸张、字体、字号、种子与默认笔迹扰动。

## 对照图

| 内容 | 怎么看 |
| --- | --- |
| [最早两题与真人相近算式](original-versus-human.png) | 第一题依截图可辨部分重排，补全可见区间的右端，导数行在截断位置收住；第二题取中央分式。另把根内表达式记为 Σ(x)，用来观察大写西格玛。左栏来自含相近符号、分母结构的真人记录。 |
| [同式逐行对照](human-same-equations.png) | 四条独立真人记录分别有两个 ∃、四个 Σ、三个 ξ 和两个根号。中、右两栏均照录该记录的规范 LaTeX。上下角标、根号内外关系完整重排。 |
| [另外三条真人原式](near-original.png) | 包括集合里的 ∃c、含 sin² 项的分母根式以及 r=√(x²+y²)。每一行三栏都使用该真人样本的算式。 |
| [四个符号的连续落笔](repeated-vs-human.png) | 真人栏在同一次书写中取出同类笔迹，保留原序、相对大小与高低，调整水平间隔；工整与潦草各在同一行写五次。 |
| [区间公式、Σ 分母、原题分式各连写五次](in-equations-46.png) | 每行是真正独立渲染的五次，不用一个字或一份分式复制拼接。另有[22 px 同页](in-equations-22.png)。 |
| [46 px 原题双栏](46/contexts.png) · [22 px 原题双栏](22/contexts.png) | 查看小字号下的区间端点、上下标、Σ 与根号的短脚。|
| [46 px 单符号五次](46/five.png) · [22 px 单符号五次](22/five.png) | 同一版式下单独辨认 ∃、Σ、ξ、√x。 |

在 46 px 的重复笔迹图中，真人四个 Σ 的折返和底横有明显的收放，三个 ξ 的高度尤其不同。潦草 ξ 保留了两层折返和尾钩，五次连写时大小仍比这份真人样本齐。青叶 22 px 下的 ∃ξ 相邻笔画呈浅淡的间断状，完整区间行比 46 px 更难扫读。

## 真人记录与许可

七份 [InkML](inks) 均有 `inkCreationMethod=human`。原始标签、记录 ID、数据集成员路径和已核对的 SHA-256 见 [provenance.json](provenance.json)。记录未给出可跨题配对的执笔人 ID。含真人轨迹的图片保留原始 x、y 位置并按固定圆笔重绘；原数据没有笔压通道。各图按所示排版对整式等比缩放，不能由图中的墨色反推真人用力。

| 记录（原始轨迹从 0 编号） | 所用部分 |
| --- | --- |
| [train/38a8c19769531c0b](inks/38a8c19769531c0b.inkml) | ∃ 两次，轨迹 0+1、10+11 |
| [train/e9c7fbe441eaeea4](inks/e9c7fbe441eaeea4.inkml) | Σ 四次，轨迹 0、4、8、12 |
| [valid/01058e873802b3d2](inks/01058e873802b3d2.inkml) | ξ 三次，轨迹 0、8、15 |
| [valid/017c4e5970880570](inks/017c4e5970880570.inkml) | 根号两次，轨迹 2、6 |
| [train/35717b5b3fa2011e](inks/35717b5b3fa2011e.inkml) | ∃c 所在的集合关系式 |
| [train/1e5e33fe83cccf09](inks/1e5e33fe83cccf09.inkml) | sin² 项与根号所在的分式 |
| [train/75921ec2dc24dea1](inks/75921ec2dc24dea1.inkml) | 含平方和的根式 |

轨迹来自 Google LLC 的 MathWriting 数据集及贡献者。原始轨迹及含其轨迹的衍生图按 [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/) 分享。上游说明归于 Wikipedia 的 LaTeX 标签按 [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/) 分享。[数据说明与许可](https://github.com/google-research/google-research/blob/master/mathwriting/archive_readme.md)

## 复现

准备 Python MCP SDK、Pillow、Panache 源码、对应版本的 release MCP 与文本 worker。在本目录打开 PowerShell，给下列变量传绝对路径。草稿分别保持工整与潦草，原始字体、字号、种子、公式输入和裁边可在 [46 px 清单](46/original-modes.json)、[22 px 清单](22/original-modes.json)及[五遍同式清单](in-equations.json)核对。

```powershell
python original_modes.py $repo $mcp $worker 46
python original_modes.py $repo $mcp $worker 22 --font 青叶手写体.ttf --size 22 --seed 71
python compare-human.py $repo $mcp $worker . cases
python compare-human.py $repo $mcp $worker . near-original
python in-context.py $repo . 46 original-versus-human.png
python repeat-with-human.py $repo inks 46 repeated-vs-human.png
python in-equations.py $repo $mcp $worker .
```
