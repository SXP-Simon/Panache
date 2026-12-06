# ξ、ζ、ν 的裸字、分母与下标

对照 PR [上一版 058bcc9e](https://github.com/SXP-Simon/Panache/commit/058bcc9eb1d7a7fa3bcc34967244b7d27032deff) 和 [本版 4d7a0691](https://github.com/SXP-Simon/Panache/commit/4d7a06913daa2ed49482eb43e7277a2659cc9cfd)。每个字在一页里分别以裸字、`1/字母` 的分母和 `x` 的下标写五次。每行保留同一稿的字距与相对笔迹。两版沿用相同输入、字号、种子和常规扰动参数。

| 看什么 | 图 |
| --- | --- |
| 小字号裸字为何调整 | [青叶 22 px 裸字修前／修后](after/before-after-qing22.png) · [李国夫 22 px](after/before-after-li22.png) |
| 本版三种位置的两种笔形 | [李国夫 38 px 原寸](after/li38.png) · [李国夫 22 px 原寸](after/li22.png) · [青叶 22 px 原寸](after/qing22.png) |
| 小字号局部辨识 | [李国夫 22 px 放大](after/li22-2x.png) · [青叶 22 px 放大](after/qing22-2x.png) |
| 放回整份题目 | [两道完整的统计题](after/questions/full-questions.png) |

青叶 22 px 下，修正前裸字出现墨点散开的情况，修正后 ξ 的折返、ζ 的下弧和 ν 的回挑连得起来。ζ 仍可近似手写 s，ν 在下标中与拉丁 v 相近。对照图显示的是和正文相容的手写笔路，以及在三种位置上的可读性。

前后版共 36 张透明 PNG，独立通过 stdio 建稿后由 ZIP 导出。九对工整 PNG 逐字节一致。从旧版复制一次真正调整过字位的稿件 SQLite，重启新版并导出该修订，整页 RGBA 一致。[旧稿清单](before/manifest.json) · [新稿清单](after/manifest.json) · [旧版原页](before/original-pages.zip) · [新版原页](after/original-pages.zip)

复跑用两版 release MCP、当前源码、已构建的文本 worker、Python MCP SDK 与 Pillow。先设置 `PANACHE_FONT_DIR` 和 `PANACHE_MARKDOWN_WORKER` 指向仓库字体与文本 worker。用 `--commit` 标明各自的源码提交。

```sh
python greek-across-contexts.py --repo "$REPO" --binary "$OLD" --out before --commit 058bcc9eb1d7a7fa3bcc34967244b7d27032deff
python greek-across-contexts.py --repo "$REPO" --binary "$NEW" --out after --commit 4d7a06913daa2ed49482eb43e7277a2659cc9cfd
python greek-context-report.py before after "$REPO"
PYTHONPATH="$REPO/crates/panache-mcp/tests" python greek-context-replay.py "$OLD" "$NEW"
```
