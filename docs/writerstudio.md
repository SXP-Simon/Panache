# 把 Panache 手写页交给 WriterStudio

实验功能。适合已经在 Panache 调好字体、行距和页边距，希望用实体笔写在纸上的单页稿件。导出的 `.wsproj` 可以在 [WriterStudio](https://github.com/ZhengXieGang/WriterStudio) 打开。WriterStudio 负责笔路检查、设备标定和 G-code 生成。Panache 不连接串口，也不会下发运动指令。

## 从透明 PNG 导出

在 Panache 导出透明背景的 PNG。保留整页画布，解压 ZIP 后选择需要的那一页。在仓库根目录运行下面的命令，输出文件名需尚未使用。

```sh
cargo run --locked -p handwriting-core --example writerstudio -- 0.png 148 page.wsproj
```

中间的 148 是**整页纸宽**，单位为毫米。1480 × 2100 像素的稿件对应 148 × 210 毫米的 A5 纸。高度按画布比例计算，四周的留白也按相同比例保留。输入前裁边会改变版面。纸张两个方向各支持 10–1000 毫米。

1. 在 WriterStudio 打开工程，核对页面宽高、朝向和四边留白。检查细小的标点、字母内孔、分数线和交叉处。整页是一个静态笔画对象，可以编辑笔画。需要改字、换字体时回到 Panache 修改并重新导出。
2. 先看原始路径。已有的字形变化和徒手格线都在墨迹里，再加一次抖动可能使交点偏移。检查自动优化笔序后相邻笔画是否被连接。
3. 在 WriterStudio 中按自己的设备核对纸张原点、可达范围、笔宽和抬落笔行程。首次使用先走空程，再在废纸上试写小样。文稿中不含机器参数和标定信息。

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

毫米坐标来自像素中心。Panache 左上角向下的纵坐标转换为 WriterStudio 左下角向上的纵坐标。分页、字体和纸张效果均在这一步之前由 Panache 处理。输出直接使用 [WriterStudio v1 工程格式](https://github.com/ZhengXieGang/WriterStudio/blob/ee21135c0331f4e16e9bae692ef7800e0b74e5f7/writerstudio/project.py)，无外部文件引用。和 [#139](https://github.com/SXP-Simon/Panache/pull/139) 保存原生中心线的方式相比，这一路径能处理现有字体，但没有原始笔顺。

运行 `cargo test --locked -p handwriting-core --test writerstudio` 检查坐标、断笔、交叉、闭环和异常输入。跨软件验证使用 WriterStudio 0.4.5 的 `load_project`、`collect_strokes` 和 `generate_gcode`，仅在内存中生成指令。对比图应注明模拟笔宽，并区分工程笔画和优化后的机器路径。
