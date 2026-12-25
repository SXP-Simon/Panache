# 把 Panache 手写页交给 WriterStudio

实验功能。适合已经在 Panache 调好字体、行距和页边距，希望用实体笔写在纸上的稿件。导出的 `.wsproj` 可以在 [WriterStudio](https://github.com/ZhengXieGang/WriterStudio) 打开。WriterStudio 负责笔路检查、设备标定和 G-code 生成。Panache 不连接串口，也不会下发运动指令。

## 从透明 PNG 导出

在 Panache 导出透明背景的 PNG。保留整页画布，解压 ZIP 后选择需要的那一页。在仓库根目录运行下面的命令，输出文件名需尚未使用。

```sh
cargo run --locked -p handwriting-core --example writerstudio -- 0.png 148 page.wsproj
```

中间的 148 是**整页纸宽**，单位为毫米。1480 × 2100 像素的稿件对应 148 × 210 毫米的 A5 纸。高度按画布比例计算，四周的留白也按相同比例保留。输入前裁边会改变版面。纸张两个方向各支持 10–1000 毫米。

1. 在 WriterStudio 打开工程，核对页面宽高、朝向和四边留白。检查细小的标点、字母内孔、分数线和交叉处。整页是一个静态笔画对象，可以编辑笔画。需要改字、换字体时回到 Panache 修改并重新导出。
2. 先看原始路径。已有的字形变化和徒手格线都在墨迹里，再加一次抖动可能使交点偏移。检查自动优化笔序后相邻笔画是否被连接。
3. 在 WriterStudio 中按自己的设备核对纸张原点、可达范围、笔宽和抬落笔行程。首次使用先走空程，再在废纸上试写小样。文稿中不含机器参数和标定信息。

## 多页工程和单独选页

生成整稿时，Panache 按原稿顺序逐页排版。每页单独换算毫米，保留整张纸和原有边距。单独选第 2 页，仍会先排前 1 页，以重现换行、种子和微调，完成所选页后停止。只有被选中的页会提取笔路。原稿和底纸都不会随工程发送。

在仓库根目录执行 `cargo run --locked -p handwriting-core --example writerstudio_book -- target/plotter-demo`。输出目录需尚未使用。用 WriterStudio 分别打开 `both.wsproj` 和 `second.wsproj`，对照第 2 页与同目录的透明原稿。请逐页检查行程并按机型换纸。多页工程本身不会控制自动进纸。

单页文件保存 `doc.page` 和 `doc.objects`，多页文件保存 `doc.pages`。每个对象都使用绝对毫米坐标和单位变换。顶层 `metadata.panache` 记录选择的笔宽、补偿方式、源页码、每页路径数与落笔距离，供客户端查看。外部编辑器调整笔路后这些统计可能失效。

文档生成接口使用 `writerstudio` JSON 选项。纸宽必填，页码从 1 开始，省略页码表示整稿。每页最多 25,000 条笔路、500,000 个点。整稿最多 200 页、60,000 条笔路、800,000 个点和 24 MiB，也受当前平台限制。指定空白页、超出范围或取消操作时不交付残缺工程。大稿可只选一页，或关闭补偿后重试。

### 桌面、Web 和移动端怎样申请工程

桌面与 Web 通过 HTTP 读取 `/api/version`，移动端通过 C ABI 的 `version` 操作读取同一份能力声明。只有 `capabilities.writerstudio` 为 `true` 时才启用导出。旧服务可能忽略未知字段，不能靠版本号或文件扩展名推断支持。

1. 按普通整稿导出准备正文、字体、排版、底图、随机种子和逐字调整。设置 `preview=false`、`pdf_save=false`，去掉 `preview_page` 和图片柔化。底图可以决定纸张大小，底图像素不变成笔路。
2. 在生成请求的 `writerstudio` 字段中放入一段不超过 1024 字节的 JSON 字符串。下面的例子选中原稿第 2 页。删除 `page` 就会生成整稿。
3. 通过现有任务接口等待完成，取消与错误沿用普通导出流程。HTTP 结果为 `application/octet-stream` 附件 `panache.wsproj`，本地库返回同名文件。预览和保存都使用这份工程。

```json
{"width_mm":148,"pen_mm":0.35,"compensation":"light","mode":"hybrid","page":2}
```

`width_mm` 必填，`pen_mm` 默认 0.35，支持 0.1–2 mm。`compensation` 可用 `off`（默认）、`light` 或 `full`。配置中不能附带串口或设备参数。

生成任务失败时先读取错误码，再显示具体消息。客户端无需匹配某种语言的错误文案。

| 错误码 | 可以怎样处理 |
| --- | --- |
| `writerstudio_page` | 核对原稿页码。单选页从 1 开始。 |
| `writerstudio_blank` | 确认该页有可见笔迹。整稿中如有空页，可以单独导出有内容的页。 |
| `writerstudio_size` | 按整页宽高比换算后，纸宽、纸高都需在 10–1000 mm 内。 |
| `writerstudio_limit` | 先尝试单页、关闭补偿，或降低原稿分辨率。 |

取消和存储错误仍使用已有的 `cancelled`、`storage_failed`。轮询时需等 `cancelling` 变为终态后再检查结果清理。

### 在 Linux 上核对两个引擎

在仓库根目录构建测试动态库，在一个终端启动仅监听本机的服务。以下示例使用默认的 Cargo 输出目录。运行前请先按[开发环境说明](../.agents/README.md)准备工具和依赖。

```sh
cargo rustc --locked -p handwriting-bridge --lib --crate-type cdylib
HANDWRITING_LISTEN_ADDR=127.0.0.1:5006 HANDWRITING_FONT_DIR=assets/font_assets \
  HANDWRITING_DATA_DIR="$(mktemp -d)" cargo run --locked -p handwriting-server
```

在另一个终端从仓库根目录进入应用。也可只指定其中一个引擎。测试核对整稿、选中的第二页、逐字微调后的第一页，并检查原预览仍可使用。动态库测试运行于宿主机，手机上的文件保存还需在目标设备验证。

```sh
cd app
flutter test --dart-define=LIVE_API_BASE=http://127.0.0.1:5006 \
  --dart-define=MOBILE_ENGINE_LIBRARY="$PWD/../target/debug/libhandwriting_bridge.so" \
  test/writerstudio_live_test.dart
```

## 怎样保留手绘线条

直接导出文档时，默认使用混合模式 `hybrid`。一张实验记录里，格线本来就是 Panache 一点点画出来的，可以把经过的点直接交给写字机。格子里的数字通常只有字体的外轮廓，需要从最终墨迹估算一条走在中间的线。这样可以避免写字机沿字的两侧描出空心轮廓。

```mermaid
flowchart LR
    A[排版和手绘字形] --> B[完整墨迹决定占位与避让]
    B --> C[已有笔路的格线、导线等]
    B --> D[普通字体和实心墨点]
    C --> E[沿用原采样点]
    D --> F[提取中心线和可选补线]
    E --> G[统一到纸面毫米坐标]
    F --> G
    G --> H[安排笔序并写入工程]
```

- 两层使用同一次排版。原生笔路跟随缩放、旋转和移字，不再栅格化描一遍，也不额外补粗。填实的墨点和文字即使压在图线上，也能单独保留。
- 遇到局部扭曲、擦除、裁切或不支持的旧版布局，受影响的字形用完整墨迹提取中心线。隐藏的内容不会凭空重现。选择 `centerline` 可让整页都走这条路径。透明 PNG 只剩像素，也只能用中心线。
- 画布上的空心端子或字母内孔比实物笔尖还小时，纸上可能糊成实心。可以换细笔、放大字或关闭补偿。原生笔路能保留弯曲和交点，普通定宽笔不能还原沿途的提按。

用 `cargo run --locked -p handwriting-core --example writerstudio_book -- target/mixed hybrid light 23` 生成轻补样稿。把目录换成 `target/traced`，模式改成 `centerline`，其余参数不动即可对照两种走线。最后一项是控制笔迹变化的随机种子。

## 为什么工程里的笔画会重新排序

抬起笔移动到下一笔的距离叫作**空程**。WriterStudio 0.4.5 按文档导出时默认在同一对象内保留顺序，还会合并距离在 0.2 毫米以内的端点。如果照像素扫描的顺序写，笔尖可能需要多次往返一行。Panache 先把端点相近的笔画归在一起，保留组内顺序，再按大致行高和笔尖距离安排相邻组。只在原始空程估计值下降时采用新顺序。整个过程不增加连接线，也不反转单条笔画。

WriterStudio 仍会依据自己的设置再处理路径。切换到最短空程模式、改变笔画合并规则或添加扰动都会影响最终轨迹。核对时用该软件的文档导出入口 `generate_from_document`，它会传递对象分组。直接调用 `generate_gcode` 并省略分组可能得到不同的顺序。

## 实物笔的粗细补偿

在废纸上画一条线，量实际留下的墨线宽度。笔芯标注的直径和落纸宽度可能不同。命令最后可以加上笔宽（0.1–2 毫米）和补偿档位，例如用 0.35 毫米的笔补写较宽的笔画。

```sh
cargo run --locked -p handwriting-core --example writerstudio -- 0.png 148 bold.wsproj 0.35 full
```

| 档位 | 适合的情况 | 机器怎么走 |
| --- | --- | --- |
| `off`（默认） | 先试写、较粗的笔、容易洇墨的纸 | 只走原来的线 |
| `light` | 长竖画和字母主干显得偏细 | 只在持续较长的宽笔画旁少量补写 |
| `full` | 中英文、数字的粗细差别较明显 | 在原墨迹容得下的地方加宽，最多向两边各补一条线 |

沿每条线向左右探测墨迹边界，侧向量出的宽度扣除半个笔尖后才有补写空间。补线与原线部分重叠，偏移最多为笔宽的 72%。轻补和充分补偿分别跳过短于 3.5 和 2.35 倍笔宽的零碎片段。窄线、孤立标点可能完全没有补笔。中英文和数字沿用 Panache 的字迹设置，补偿依据最终的局部宽度。

这会增加落笔长度和抬笔次数，不能让实物笔写出比自身更细的线。小字挤成一团时，先用细笔、增大字号或关闭补偿。WriterStudio 还可能把相近的端点连接起来，试写前请查看优化后的路径。

## 从 MCP 稿件直接导出

先用 `preview_handwriting` 选好稿件版本，再调用 `export_writerstudio`。以下示例把第 2 版第 1 节的第 1 页放到 148 毫米宽的纸上。将 `draft_id` 替换成实际稿件编号。

```json
{"draft_id":"your-draft-id","revision":2,"section":1,"page":1,"width_mm":148,"include_file":true}
```

工具只在本次渲染时隐藏底纸，沿用原稿分页和已保存的逐字调整。省略版本时读取最新版，省略节和页时各取 1。一次导出一页。透视照片没有准确的纸张尺寸映射，需先使用平面稿。不会写入新版本、替代印刷稿复查或向设备发送指令。

回执包含本地 `path`、纸宽和纸高、路径段数 `strokes`、落笔总长 `pen_down_mm`。长度是 WriterStudio 优化笔序之前的估计值，不含空程。传入 `include_file=true` 时，512 KiB 以内的工程还会随回复返回。客户端需要支持接收附件。

## 版面和字形能保留多少

| 内容 | 到写字机这一端会发生什么 |
| --- | --- |
| 字体、中文、英文、数字 | 直接读取最终墨迹。目标机不需要安装原字体，也不会用其他字体重新断行。|
| 表格、电路图、公式、手动移字 | 保留页面位置和相对大小。交点粘连、过细的线和密集的小字可能改变提笔位置或丢失细节。|
| 整体及分文字的粗细补偿 | 补偿会影响提取到的形状。固定笔尖的粗细由实物笔决定，粗细、提按和浓淡不能逐像素还原。|
| 纸纹、底图、投影与颜色 | 只取透明层的墨迹覆盖度。彩色、柔化和笔压效果不作为机器指令。|
| 笔顺 | TrueType、OpenType 字形通常只有轮廓。导出的路径估计墨迹中心，不代表作者的运笔顺序。|

适合使用分辨率较高、对比清晰的透明文字页。避免照片、实心插图和大面积填色。工具拒绝空白、过密和超出路径预算的页面。若所用字体缺字，请先检查 Panache 预览。

## 实现与验证

[导出模块](../crates/handwriting-core/src/writerstudio.rs) 按本页最大透明度通道值的三分之一划分墨迹，通过 Guo–Hall 细化提取骨架，沿相连像素追踪，在交叉处优先直行。不会跨空隙接笔。孤立墨点用像素内部的短笔画保留。分段平滑和简化保留分支接点，减少发给控制器的短线。

毫米坐标来自像素中心。Panache 左上角向下的纵坐标转换为 WriterStudio 左下角向上的纵坐标。分页、字体和纸张效果均在这一步之前由 Panache 处理。输出直接使用 [WriterStudio v1 工程格式](https://github.com/ZhengXieGang/WriterStudio/blob/ee21135c0331f4e16e9bae692ef7800e0b74e5f7/writerstudio/project.py)，无外部文件引用。普通字体的路径来自最终墨迹。若要保留书写者真实笔顺，需要像 [#139](https://github.com/SXP-Simon/Panache/pull/139) 那样在输入时就记录笔路。

运行 `cargo test --locked -p handwriting-core --test writerstudio` 检查坐标、断笔、交叉、闭环和异常输入。跨软件验证使用 WriterStudio 0.4.5 的 `load_project`、`collect_strokes` 和 `generate_from_document`，仅在内存中生成指令。对比图应注明模拟笔宽，并区分工程笔画和优化后的机器路径。
