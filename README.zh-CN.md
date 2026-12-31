# Panache

[English](README.md) · [Türkçe](README.tr.md)
**把正文、公式、表格和电路图写成手写稿，写在内置纸样上，或写在你拍下的纸上。**

[▶ 观看展示视频（72 秒）](https://heliannuits.me/Panache/assets/panache-promo-6757a4fb253766.mp4) · [下载 Panache](https://github.com/SXP-Simon/Panache/releases/latest) · [写下第一页](https://heliannuits.me/Panache/guide/getting-started/) · [自行部署网页版](https://heliannuits.me/Panache/self-hosting/docker/) · [English](README.md)

<p>
  <a href="https://trendshift.io/repositories/374625?utm_source=trendshift-badge&amp;utm_medium=badge&amp;utm_campaign=badge-trendshift-374625" target="_blank" rel="noopener noreferrer">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://trendshift.io/api/badge/trendshift/repositories/374625/weekly?language=Dart&amp;theme=dark"/>
      <img src="https://trendshift.io/api/badge/trendshift/repositories/374625/weekly?language=Dart" alt="SXP-Simon/Panache | Trendshift" width="250" height="55"/>
    </picture>
  </a>
  <a href="https://trendshift.io/repositories/374625?utm_source=trendshift-badge&amp;utm_medium=badge&amp;utm_campaign=badge-trendshift-374625" target="_blank" rel="noopener noreferrer">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://trendshift.io/api/badge/trendshift/repositories/374625/daily?language=Dart&amp;theme=dark"/>
      <img src="https://trendshift.io/api/badge/trendshift/repositories/374625/daily?language=Dart" alt="SXP-Simon/Panache | Trendshift" width="250" height="55"/>
    </picture>
  </a>
</p>

| 浅色 | 深色 |
| --- | --- |
| [![浅色模式下的鸢尾、青瓷和珊瑚玫瑰工作台](docs/assets/images/panache-themes-light-5f537dba71a4.webp)](docs/assets/images/panache-themes-light-5f537dba71a4.webp) | [![深色模式下相同的三套主题和手稿](docs/assets/images/panache-themes-dark-ff76054b9ae5.webp)](docs/assets/images/panache-themes-dark-ff76054b9ae5.webp) |

新艺术运动风格的工作台，鸢尾、青瓷和珊瑚玫瑰三套配色，深浅色均可切换。桌面左侧可以直接切换字体、排版、纸张、笔迹等工具，右侧随时预览纸上效果。手机上点「参数」也能找到相同的分组。

## 下载与平台

| 平台 | 获取方式 |
| --- | --- |
| Windows x64、Apple 芯片 Mac、Linux x64 | [下载桌面版](https://github.com/SXP-Simon/Panache/releases/latest)，离线可用，随附本地 MCP |
| Arch Linux x86_64 | 通过 AUR 安装和更新社区维护的 [`panache-app`](https://aur.archlinux.org/packages/panache-app)。使用 yay 时运行 `yay -S panache-app`，再从应用菜单启动 Panache。 |
| Android（arm64-v8a、x86_64） | [下载 `.apk`](https://github.com/SXP-Simon/Panache/releases/latest)，离线可用。`.apk.gz` 仅供应用内更新使用 |
| iPhone 或 iPad（iOS / iPadOS 15 及以上） | [下载未签名的 IPA](https://github.com/SXP-Simon/Panache/releases/latest)，用自己的 Apple 账户签名后安装。查看[安装、续签与升级指南](docs/ios.zh-CN.md) |
| 网页版 | [用 Docker 自行部署](https://heliannuits.me/Panache/self-hosting/docker/) |

## 写在你拍的纸上

| 斜拍的无横线白纸 | 花影下的白纸 |
| --- | --- |
| [![木桌上的斜拍白纸，手写代码、基本块与流程图沿纸边排列](assets/examples/angled-sheet-5ad065421e7c.webp)](https://raw.githubusercontent.com/SXP-Simon/Panache/922b6c7303c6a1d86271e42929bb316eb9c953bb/screenshots/worksheet-lettering/round-7/worksheet.png) | [![花头遮住部分右侧纸边，手写作业与流程图避开花头](assets/examples/flower-shadow-a07835481c3a.webp)](https://raw.githubusercontent.com/SXP-Simon/Panache/1aea40070e551868368842392ca349a823d95de0/screenshots/worksheet-lettering/round-8/worksheet.png) |

同一道模拟理工科作业，由 AI 客户端调用 Panache 排在两张纸张照片上。字迹和流程图顺着倾斜的纸面落笔，并避开压在纸边的花头。点击成稿可查看原尺寸 PNG。底图摄影 · [Kaboompics](https://www.pexels.com/photo/empty-paper-sheet-on-wooden-table-4207708/) · [Andrzej Gdula](https://www.pexels.com/photo/white-printer-paper-on-brown-wooden-table-11485123/)

## 能做什么

- **写什么**：正文、诗词、公式、化学方程式、表格、流程图和电路图。表格、流程图和电路图由手写引擎直接画出，笔宽随正文字体，线条带轻微的手写起伏。
- **写在哪里**：内置纸样，或自己拍的练习纸、信纸。字迹按纸面方向和横线落笔；也可以只导出透明墨迹，叠进海报或其他图片。
- **内容从哪来**：直接粘贴，或导入 TXT、DOCX、PDF、RTF。PDF 可以提取文字重新分页，可以按原页排成手写，也可以在表单或扫描件上填字。
- **怎么调**：用实时笔迹样张比较字体。预览整篇后，圈选需要调整的字，可以移动、旋转、调整墨色，或让字迹贴合纸上的横线。
- **怎么交付**：单页存为 PNG，整篇导出为 PDF，或把各页图片打包为 ZIP。底纸照片的相机与曝光信息会写进导出文件，GPS 和拍摄时间不会带出。
- **[写字机](docs/writerstudio.md)（实验功能）** 支持预览笔路，把一页或整篇手稿保存为 WriterStudio 工程，或将当前页作为原尺寸单线 SVG 插入已有工程。
- **交给 AI**：Windows、macOS 和 Linux 桌面版随附本地 MCP 服务，AI 客户端可以建稿、看图复查、改稿并导出成品。

## 手写样张

| 进程状态转换图 | 银行家算法 |
| --- | --- |
| [![横线纸照片上的进程状态转换图和逐条说明，字迹逐行落在横线上](assets/examples/process-states-dcae4fb2a3de.webp)](assets/examples/process-states-dcae4fb2a3de.webp) | [![横线纸照片上的银行家算法资源分配表和安全序列推算，表格行与纸上横线对齐](assets/examples/bankers-algorithm-50dc74821414.webp)](assets/examples/bankers-algorithm-50dc74821414.webp) |

| 流程图近景 | 电路图近景 |
| --- | --- |
| [![流程图近景：节点、箭头和标签随纸面透视倾斜](assets/examples/process-states-detail-4d6d2092bf9d.webp)](assets/examples/process-states-detail-4d6d2092bf9d.webp) | [![电路图近景：开关、电阻、电容和电源落在点线之间](assets/examples/rc-circuit-detail-cac3dc4f1dee.webp)](assets/examples/rc-circuit-detail-cac3dc4f1dee.webp) |

这些样张都由 AI 客户端调用 Panache 写在手机拍的作业纸上：逐行贴着纸上横线起笔，随拍摄角度透视，照片远处的失焦也会落到字迹上。表格、流程图和电路图由引擎直接画出。字体为李国夫手写体，点击可看原尺寸。

## 公式与 TeX 扩展包

公式直接用 LaTeX 书写。十个内置扩展包默认启用，涵盖化学反应箭头、边框与堆叠、概率统计、线性代数、微积分与物理、离散数学与逻辑、工程单位、热化学与电化学、电路与信号处理，以及量子与张量记号。

在「扩展包库」开关、导入或导出扩展包。课程里的专用写法可以在「创建与编辑」用表单或 JSON 写成新扩展包，边写边看公式预览和校验结果。在「演练场」输入片段，即可并排对照公式预览和真实手写效果，确认后插入编辑器。

| 扩展包库 | 创建与编辑 | 演练场 |
| --- | --- | --- |
| [![扩展包库：十个内置扩展包全部启用，可开关、导入和导出](docs/assets/images/panache-tex-library-38e655cee64f.webp)](docs/assets/images/panache-tex-library-38e655cee64f.webp) | [![创建与编辑：用表单定义反应箭头命令，右侧实时显示公式预览和校验结果](docs/assets/images/panache-tex-editor-5526a6179c84.webp)](docs/assets/images/panache-tex-editor-5526a6179c84.webp) | [![演练场：左侧是公式预览，右侧是带条件的反应箭头的真实手写预览](docs/assets/images/panache-tex-playground-7b04fb9a7eb5.webp)](docs/assets/images/panache-tex-playground-7b04fb9a7eb5.webp) |

画交换图时，把完整的 `tikzcd` 环境粘到正文，点击「生成预览」。横竖箭头也能用 `CD` 或 `xymatrix`，斜向或弯曲箭头用 `tikzcd`。参见[示例和支持范围](docs/math-support.md#交换图)。

[扩展包指南](docs/tex-packages.md) · [公式支持范围](docs/math-support.md)

## 用 AI 客户端生成手写稿

在桌面版 **应用设置 → 连接 AI 客户端** 复制配置，再到支持本地 stdio 服务的 AI 客户端的 MCP 设置里添加 Panache。重新加载 MCP 配置后，对它说：「请调用 Panache 列出已安装的手写字体。」Panache 工具返回字体名，才说明连上了。

**设置里没有「连接 AI 客户端」？** 网页版和手机版没有这个入口。如果用的是支持的桌面版，请确认已完整安装或解压桌面包，而不是只复制了应用的可执行文件。各系统的注意事项见[桌面连接说明](crates/panache-mcp/README.md)。

连上后，可以对它说：

> 用这张斜拍的信纸排我的笔记，画出进程状态转换图。先给我看第一页，确认后把整份导出成 PDF。

请提供运行 Panache 的电脑能读取的照片路径。只有文字也可以开始：贴上正文，说清是要打印、填进练习纸，还是只取透明字迹贴进海报。

连上后，AI 客户端可以：

- **边看边改**：先看第一页，再说「字大一点」「就用这一版」。每次修改都生成新版本，导出时按指定版本出图。
- **写在照片上**：在照片上标出参考线或一行的起止点，字迹按透视排列。新落的墨迹可以随局部纸色和远近焦点变化，原照不变。
- **复查成品**：整页对照底纸、成品和参考线，放大选区比较两版。导出回执会核对成品像素是否与复查过的页面一致。
- **精确修改**：按编号移动或调整单个字，按组调整笔迹参数，或只替换一行正文。
- **积累作业经验**：交付后可把有效做法记为经验。经验要在其他稿件上通过一次正例和一次边界例验证才会生效，之后可以按题目原话检索。
- **多轮实验（试验功能）**：启动 MCP 前设置 `PANACHE_MCP_RSI=1`，可在一个任务里记录候选稿、预览证据和取舍，再在新稿件上验证改进后的策略。

能向模型传递图片的客户端可以直接检查成品、放大复盘选区。在纯文字客户端中，可让 AI 说明测量结果，再打开导出的本地 PDF 查看实际效果。[MCP 工具与配置说明](crates/panache-mcp/README.md)

## 参与贡献

遇到问题可以到 [GitHub Issues](https://github.com/SXP-Simon/Panache/issues) 反馈。本地开发、测试和提交 PR 的说明见[贡献指南](CONTRIBUTING.md#中文贡献指南)。

## 许可

[AGPL-3.0-only](LICENSE)

## 致谢

- 感谢 [14790897/handwriting-web](https://github.com/14790897/handwriting-web) 提供原版项目，为 Panache 带来灵感。
- 感谢 [AnxForever 的 StyleKit](https://github.com/AnxForever/stylekit)。工作台的花卉装饰和曲线设计参考了它的[新艺术运动风格指南](https://www.stylekit.top/zh/styles/art-nouveau)。
- 感谢 [HakimYu](https://github.com/HakimYu) 完成 Flutter 与 Rust 迁移，也感谢每一位[为 Panache 作出贡献的人](https://github.com/SXP-Simon/Panache/graphs/contributors)。

Friendship links: [LINUX DO](https://linux.do/)

## 支持作者

如果你喜欢 Panache，可以请 Simon 喝杯咖啡。打开微信，用「扫一扫」扫描下方赞赏码。

<img src="app/assets/support/wechat-tip.jpg" alt="Simon 的微信赞赏码" width="320">
