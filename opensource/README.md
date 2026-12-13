# 整页对照 · Pen study

- morning 由 [清松手写体](https://github.com/jasonhandwriting/JasonHandwriting/tree/e488583c07077850aa4a2a6280baa20374cccde2) 的 JasonHandwriting1.ttf 与 JasonHandwriting2.ttf 提取。原作者 Jason (Yu Ching Sung)。
- evening 由 [辰宇落雁体](https://github.com/Chenyu-otf/chenyuluoyan_thin/tree/6e36815b0bec9f4f948298698d00b27a5f0b65c1) 的 ChenYuluoyan-2.0-Thin.ttf 与 ChenYuluoyan-Thin-Monospaced.ttf 提取。原作者 Wang, Li-Yu 和 Liu, Wei-Chen。

两组字形衍生样本遵循 [SIL OFL 1.1](OFL.txt)，重新命名为 Pen study morning / evening。仅用于本次评测。保留原作者署名及许可证。没有随应用打包字体或笔迹。字形中心线由连通图近似，同一作者的两个版本可能复用了字形。每组取 25 个常用字，不能推断原作者的书写次序、速度、压力，不能代替多位真人实测。

在安装 fonttools、Pillow、numpy、scikit-image 的离线环境中，将这四个原始字体放在同一目录。运行 `python trace.py FONT_DIR .` 可重新提取两份 .panache-hand.json。位图栅格化版本可能影响结果。使用已安装 MCP Python SDK 的环境，将 Panache 仓库内 crates/panache-mcp/tests 加入 PYTHONPATH，PANACHE_FONT_DIR 设为上述目录，PANACHE_MARKDOWN_WORKER 指向构建好的 app/web/prepare-text-worker.js，然后执行 `python run.py PATH_TO_PANACHE_MCP morning evening base flow daily strong`。PNG 直接取自导出 ZIP，参数、页数、字节和 SHA-256 见同名清单。生成材料需要 Python，使用 Panache 不需要。

同一组固定正文、纸张、种子 71 和基础扰动。base 关闭四项，flow 为节奏 54、光学字距 48、数学笔压开，daily 在 flow 上增加同源笔迹包，strong 将前两项调至 100。数学笔压仅调节公式，汉字由字体或样本笔路决定。