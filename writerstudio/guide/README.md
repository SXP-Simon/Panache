# 把 Panache 的手稿交给 WriterStudio

[下载试笔包](Panache-WriterStudio.zip) · [先读我](先读我.txt) · [只打开一页 A5](a5/off.wsproj) · [打开两页实验记录](../roundtrip/sample.wsproj) · [整组说明](https://github.com/SXP-Simon/Panache/pull/275) · [完整代码](https://github.com/SXP-Simon/Panache/tree/037e42548abc951257bcb9363d182893363b0fc2)

**先从关闭补偿的一页开始。** 这组工程随时可以在 WriterStudio 中离线查看。要自己改字和导出，请用 [最后一份草稿的代码](https://github.com/SXP-Simon/Panache/pull/314)，从工作台打开「写字机」。系列从 [main 的 d2b6f9ae](https://github.com/SXP-Simon/Panache/commit/d2b6f9aed0b2a13fc9cc87a1f7b80df4c7a7fa49) 开始，按编号逐项叠加，#275 单独只有透明 PNG 的入口。

![在 Panache 看模拟、在 WriterStudio 看路径与离线指令](../qt-card/results/handoff.png)

## 拿到工程看什么

1. **看一页的位置。** 先保存 WriterStudio 正在编辑的工作，保持设备断开。在「机器控制 → 参数 → 读取」确认使用上次参数，点「文件 → 打开」选 [off.wsproj](a5/off.wsproj)。纸张应为 148 × 210 mm，箭头朝上，内容在上半页。灰色网格帮助对齐，未写入稿件。
2. **看一个字。** 在 Panache 放大到表格里的 6.09。看小数点是否和数字分开，再看 6 和 0 的孔是否留白。用同一支笔和纸先试关闭，再考虑轻补。换笔后量一条实际写出的线，把宽度填回 Panache 并更新预览。
3. **看一趟行程。** 在 WriterStudio 按 Ctrl+G。蓝线表示落笔，红色虚线表示抬笔移动。先核对起点、轴向、抬笔高度、各页行程和换纸方法。旧标记可能让整页平移，[两页错位例子](../setup/README.md)说明了原因。确认机型与设置后先用废纸试写。两个实心圆圆心的目标间距是 80 mm。
4. **要改字。** 在空白工作台导入 [排版预设](a5/preset.json) 与 [正文](a5/input.txt)，使用内置字体。先备份自己的工作。详见 [A5 步骤与复验](a5/README.md) 和 [功能说明](https://github.com/SXP-Simon/Panache/blob/037e42548abc951257bcb9363d182893363b0fc2/docs/writerstudio.md)。

## 为什么两个窗口里粗细不同

![同一处数字和小数点的三个版本](../qt-card/results/width.png)

Panache 用指定直径的圆笔模拟墨迹，WriterStudio 0.4.5 在窗口里用细线画出走法。只把一份工程的笔宽标注改成 1.20 mm，保留路径，两次上游画面和离线指令相同。改补偿则会在较宽处真实多走几笔。[完整 Qt 窗口与复验](../qt-card/README.md)

| A5，0.35 mm，混合 | 原生 | 中心线 | 补线 | 工程总笔数 | 默认优化后落笔 | 落笔长度 | 空程 |
|---|---:|---:|---:|---:|---:|---:|---:|
| [关闭](a5/off.wsproj) | 16 | 301 | 0 | 317 | 216 | 1.30 m | 1.17 m |
| [轻补](a5/light.wsproj) | 16 | 301 | 215 | 532 | 310 | 2.20 m | 1.31 m |
| [充分](a5/full.wsproj) | 16 | 301 | 280 | 597 | 411 | 2.27 m | 1.45 m |

WriterStudio 默认会把部分相邻路径合并。表中读数来自这页稿件，[原稿与模拟对照](a5/comparison.png)按实际工程离线回读。补线可能加深笔画，也可能填掉字孔。实物笔压、步距和洇墨仍要上纸看。

## 哪些东西带到了另一端

```mermaid
flowchart TD
 A["Flutter 工作台"] --> E["Panache 排版引擎<br/>字体、换行、手绘扰动、逐字调整"]
 B["MCP 指定稿件版本"] --> E
 E --> N["知道怎样画的线条<br/>保留原生运笔坐标"]
 E --> R["剩下的可见墨迹<br/>取中心线，按需补线"]
 N --> W["按整页换算毫米<br/>安排抬笔顺序"]
 R --> W
 W --> P["一个静态 .wsproj 工程"]
 P --> F["Flutter 预览并保存同一份字节"]
 P --> M["MCP 文件和附件"]
 F --> Q["WriterStudio 按页读取"]
 M --> Q
 Q --> T["检查笔路和设备参数<br/>在本机决定是否试写"]
```

- 字体已经参与排版。断行、图形位置、原稿留白跟着走，另一台电脑无需安装相同字体。工程里每页是一个静态笔画对象，无法直接改正文。普通字库只提供字形轮廓，中心线是根据墨迹推算的，无法还原作者的真实笔顺或笔压。
- 原生线条与待提取的墨迹分开收集，让表格、公式和导线保留原始形状，避免沿线描两遍。显示空程、分色和缩放只影响观察。完全透明的地方不会凭空补笔。
- 对照 [混合模式](../hybrid/README.md)、[实物笔宽](../weight/README.md)、[空程](../route/README.md) 与 [两页交接](../roundtrip/README.md)。若还在用旧引擎，看不到「写字机」时先确认客户端和引擎来自同一套支持该功能的版本。
- 工程不带串口、速度、抬笔高度或设备指令。WriterStudio 负责校准和控制。请保留导出原件，另存工程可能写入本机设置。

## 证据怎么对应

- 试笔包的 A5 工程由 `037e4254` 重新生成。Flutter 导入正文和预设，HTTP 与本机动态库的三档输出[逐字节一致](a5/flutter.txt)。两种 WriterStudio 后端[读数一致](a5/replay.txt)。
- 上面两张界面图固定使用 [#308 留下的原样本](../a5/README.md)。#312 只改变试笔卡两个圆形接点上部分坐标的末位，最大点位变化小于 0.00015 mm。三档补线数量、默认落笔数和对照 PNG 都相同。为了能重放，两批样本分开存放。
- [两页实验记录](../roundtrip/README.md) 由 Panache MCP 导出，再用 WriterStudio 的界面和 MCP 回读，核对 1,685 条路径、11,120 个坐标点与两张预览。最后一次重放工程、统计和两张图均与原记录逐字节一致。
- [离线检查清单](projects.txt) 包含 433 份不同的静态工程，共 450 页。按 SHA-256 去重，使用 [检查脚本](https://github.com/SXP-Simon/Panache/blob/037e42548abc951257bcb9363d182893363b0fc2/scripts/check-writerstudio.py)、[遍历脚本](../verify/corpus.py) 与 [WriterStudio 0.4.5](https://github.com/ZhengXieGang/WriterStudio/tree/ee21135c0331f4e16e9bae692ef7800e0b74e5f7) 的 Python、Rust 加速两条路径核对。已知失败的旧稿单独留作 [JSON 反例](../taps/README.md)。数据均来自软件测试，未接实体机器。
- [压缩包内容校验](SHA256SUMS.txt) 可在解压后用 `sha256sum -c SHA256SUMS.txt` 核对。包内只有工程、预设、正文、图片和说明。

## 按问题找改动

每份草稿只多一个实现提交，右侧可打开代码，中间是本项的图、样本或复验方法。#307 也影响新稿的普通渲染，建议单独看[调细英数的前后对照](../motion/README.md)和旧稿复验。

| 草稿 | 说明与证据 | 提交 |
|---|---|---|
| [#275](https://github.com/SXP-Simon/Panache/pull/275) | [透明整页换成毫米路径](../README.md) | [`86b1efb8`](https://github.com/SXP-Simon/Panache/commit/86b1efb871788eb074be7195e716b4190ea44617) |
| [#276](https://github.com/SXP-Simon/Panache/pull/276) | [MCP 导出指定版本单页](../README.md) | [`d387add6`](https://github.com/SXP-Simon/Panache/commit/d387add61a1da843c47c6376e49dc974437f7f6a) |
| [#277](https://github.com/SXP-Simon/Panache/pull/277) | [实测笔宽与三档补偿](../weight/README.md) | [`fd08b1a6`](https://github.com/SXP-Simon/Panache/commit/fd08b1a699bfa3402401508f2b423f2f49f5b9b7) |
| [#278](https://github.com/SXP-Simon/Panache/pull/278) | [缩短抬笔空程](../route/README.md) | [`cedfa0f9`](https://github.com/SXP-Simon/Panache/commit/cedfa0f9722fc7e6e88f4f322fbc86c07d6d0659) |
| [#279](https://github.com/SXP-Simon/Panache/pull/279) | [按页或整稿导出](../pages/README.md) | [`d08cb70b`](https://github.com/SXP-Simon/Panache/commit/d08cb70b980cacd03715b28c33f714d6ff79d001) |
| [#280](https://github.com/SXP-Simon/Panache/pull/280) | [原生笔路和中心线混合](../hybrid/README.md) | [`8f3edfd4`](https://github.com/SXP-Simon/Panache/commit/8f3edfd4d3cd2a43f281e98553ade79bfbefb073) |
| [#281](https://github.com/SXP-Simon/Panache/pull/281) | [HTTP 与本地库共用协议](../engines/README.md) | [`fc18d0d4`](https://github.com/SXP-Simon/Panache/commit/fc18d0d4e2000addb9740c16d961114e5cd16e05) |
| [#282](https://github.com/SXP-Simon/Panache/pull/282) | [工作区接收当前稿件的工程](../engines/README.md) | [`c14def78`](https://github.com/SXP-Simon/Panache/commit/c14def78f136c35a18c59079073e0296e1e2fc8b) |
| [#283](https://github.com/SXP-Simon/Panache/pull/283) | [区分页码、纸张和容量错误](../errors/README.md) | [`fb2079e9`](https://github.com/SXP-Simon/Panache/commit/fb2079e93ca98efc0dc2b958ede84cd2ba444201) |
| [#284](https://github.com/SXP-Simon/Panache/pull/284) | [透明图形不落笔](../visible/README.md) | [`8d6d8726`](https://github.com/SXP-Simon/Panache/commit/8d6d87268164f69837ade682fda29bb7d4ea848f) |
| [#285](https://github.com/SXP-Simon/Panache/pull/285) | [选页只收集目标页](../selected/README.md) | [`b7990938`](https://github.com/SXP-Simon/Panache/commit/b7990938a91979ff1e4b2581d0835dfbba15fe7f) |
| [#286](https://github.com/SXP-Simon/Panache/pull/286) | [预览真正要保存的工程](../project/README.md) | [`2fe89b6e`](https://github.com/SXP-Simon/Panache/commit/2fe89b6ea0d35679dfc994404d86fc903f38c4bf) |
| [#287](https://github.com/SXP-Simon/Panache/pull/287) | [桌面、手机和 Web 入口](../workbench/README.md) | [`3904c93d`](https://github.com/SXP-Simon/Panache/commit/3904c93de0d25873388e1b7037b4c4646f90602c) |
| [#288](https://github.com/SXP-Simon/Panache/pull/288) | [MCP 按整节、全稿或指定页导出](../sections/README.md) | [`cd5b6dba`](https://github.com/SXP-Simon/Panache/commit/cd5b6dbaa585b436153149770924c6fb581d3278) |
| [#289](https://github.com/SXP-Simon/Panache/pull/289) | [逐笔标出来源](../origins/README.md) | [`5bdb8b2c`](https://github.com/SXP-Simon/Panache/commit/5bdb8b2caa72a56935e95456b572fbc9836938da) |
| [#290](https://github.com/SXP-Simon/Panache/pull/290) | [实心电路接点](../junctions/README.md) | [`3b79d69b`](https://github.com/SXP-Simon/Panache/commit/3b79d69b8079bd22b5350b9b6c7a1f067877b006) |
| [#291](https://github.com/SXP-Simon/Panache/pull/291) | [分色与空程叠加](../colors/README.md) | [`fb2e1088`](https://github.com/SXP-Simon/Panache/commit/fb2e108851a94ecdb0148e49bb9f9be3bc1e5f40) |
| [#292](https://github.com/SXP-Simon/Panache/pull/292) | [宽窄窗口保留焦点](../resize/README.md) | [`f5009f06`](https://github.com/SXP-Simon/Panache/commit/f5009f0647b34d78bf36b9a6d0bab1d5573ea8f6) |
| [#293](https://github.com/SXP-Simon/Panache/pull/293) | [精简数学笔路的直线坐标](../mathpen/README.md) | [`9de1a32c`](https://github.com/SXP-Simon/Panache/commit/9de1a32cdf9706f71673485d2561bf85a2d32d7a) |
| [#294](https://github.com/SXP-Simon/Panache/pull/294) | [下载与本地保存的提示](../websave/README.md) | [`66da467e`](https://github.com/SXP-Simon/Panache/commit/66da467e9f42df755eaa760bd7974aec800a1ca3) |
| [#295](https://github.com/SXP-Simon/Panache/pull/295) | [取消和重试](../cancel/README.md) | [`bcfb28bc`](https://github.com/SXP-Simon/Panache/commit/bcfb28bc9f1ed289d3af07ddc45a478c5fbfaeec) |
| [#296](https://github.com/SXP-Simon/Panache/pull/296) | [读旧起点的风险](../setup/README.md) | [`b0efe9be`](https://github.com/SXP-Simon/Panache/commit/b0efe9bebcf27af92dec73653eeb4125fdebb02b) |
| [#297](https://github.com/SXP-Simon/Panache/pull/297) | [按页检查静态工程](../verify/README.md) | [`dce5233d`](https://github.com/SXP-Simon/Panache/commit/dce5233dcc6420eaed09d6f8a57aa8aa788fa9c3) |
| [#298](https://github.com/SXP-Simon/Panache/pull/298) | [两端 MCP 和 Qt 交接](../roundtrip/README.md) | [`733f2548`](https://github.com/SXP-Simon/Panache/commit/733f2548969d46d536d746f912c18ccf9365c312) |
| [#299](https://github.com/SXP-Simon/Panache/pull/299) | [按需复制保存路径](../handoff/README.md) | [`0d6bbfda`](https://github.com/SXP-Simon/Panache/commit/0d6bbfda572848636da7860af65a95da2488101b) |
| [#300](https://github.com/SXP-Simon/Panache/pull/300) | [相邻支路去重](../terminals/README.md) | [`4c661ba3`](https://github.com/SXP-Simon/Panache/commit/4c661ba3eb7db62a9d99dac173ba4c9ad883ab1d) |
| [#301](https://github.com/SXP-Simon/Panache/pull/301) | [调细后仍看得见字和格线](../thin/README.md) | [`4db41d8e`](https://github.com/SXP-Simon/Panache/commit/4db41d8e2226ec43dbe8b0b6e22803426dc90526) |
| [#302](https://github.com/SXP-Simon/Panache/pull/302) | [局部调淡与隐藏](../faint/README.md) | [`41627d9a`](https://github.com/SXP-Simon/Panache/commit/41627d9a5b20a620cba876323d8a0e48e57ee439) |
| [#303](https://github.com/SXP-Simon/Panache/pull/303) | [窄屏放大检查长纸](../zoom/README.md) | [`a8fff786`](https://github.com/SXP-Simon/Panache/commit/a8fff786c6c3971c311cba74b18bed21fa804079) |
| [#304](https://github.com/SXP-Simon/Panache/pull/304) | [空心端子接住引线](../ports/README.md) | [`65eec989`](https://github.com/SXP-Simon/Panache/commit/65eec9892b1b11f758c8fd1766f458a8f18009b9) |
| [#305](https://github.com/SXP-Simon/Panache/pull/305) | [密集稿分组绘制](../batch/README.md) | [`14c4bdae`](https://github.com/SXP-Simon/Panache/commit/14c4bdae22660b2e2e7fc242e0f078ec311a27f3) |
| [#306](https://github.com/SXP-Simon/Panache/pull/306) | [单独调细的英文和数字](../scripts/README.md) | [`5cefb21f`](https://github.com/SXP-Simon/Panache/commit/5cefb21f774786e2fd23b0728e3f53d117c3bb3f) |
| [#307](https://github.com/SXP-Simon/Panache/pull/307) | [调细后同一字的碎片一起扰动](../motion/README.md) | [`c6796720`](https://github.com/SXP-Simon/Panache/commit/c6796720f207c9c301658ad8376fdda748852da7) |
| [#308](https://github.com/SXP-Simon/Panache/pull/308) | [换笔宽或补偿仍看原位置](../inspect/README.md) | [`07de80c0`](https://github.com/SXP-Simon/Panache/commit/07de80c027a180ff4c109c6843705a782648be4f) |
| [#309](https://github.com/SXP-Simon/Panache/pull/309) | [插图旁的低透明度正文](../opacity/README.md) | [`b79b0626`](https://github.com/SXP-Simon/Panache/commit/b79b06261699bbe1909023ac4a1c9d70afcd5ac6) |
| [#310](https://github.com/SXP-Simon/Panache/pull/310) | [同帧两次布局保持焦点](../layout/README.md) | [`a3980be5`](https://github.com/SXP-Simon/Panache/commit/a3980be53fea20363372f389f5ed07ad7179bcf1) |
| [#311](https://github.com/SXP-Simon/Panache/pull/311) | [旋转接点的内部几何](../turned/README.md) | [`00afae2b`](https://github.com/SXP-Simon/Panache/commit/00afae2bc059c0abd25cb4fa0da54ef1bb8097d0) |
| [#312](https://github.com/SXP-Simon/Panache/pull/312) | [接点算完半径再舍入](../round/README.md) | [`a32fc473`](https://github.com/SXP-Simon/Panache/commit/a32fc473b9d0484c027c5ace4af65ec11f84c8b9) |
| [#313](https://github.com/SXP-Simon/Panache/pull/313) | [极短点画经得住两道舍入](../taps/README.md) | [`c0f5dedb`](https://github.com/SXP-Simon/Panache/commit/c0f5dedb8d3f7d16c61c5c03401321a8e3712c4a) |
| [#314](https://github.com/SXP-Simon/Panache/pull/314) | [原地落笔与单像素端子](../stationary/README.md) | [`037e4254`](https://github.com/SXP-Simon/Panache/commit/037e42548abc951257bcb9363d182893363b0fc2) |
