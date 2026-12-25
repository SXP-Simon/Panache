# 一份双页工程和独立选出的第二页

使用[同一份 Rust 示例](https://github.com/SXP-Simon/Panache/blob/d08cb70b980cacd03715b28c33f714d6ff79d001/crates/handwriting-core/examples/writerstudio_book.rs)，参数为 148 mm、0.35 mm、centerline、off、种子 23。运行 cargo run --locked -p handwriting-core --example writerstudio_book -- target/plotter-demo。

![G-code 离线回放](pages.png)

- [两页工程](both.wsproj) 包含电阻实验和温度曲线。[独立第 2 页](second.wsproj) 保留源页码 2，工程里的当前页号从 0 开始。
- 页面 PNG 为透明原稿。两个 window.png 均由 WriterStudio 0.4.5 的真实 Qt 窗口离屏生成。界面中的参考网格不属于导出笔路。
- 整稿第 1 页生成 591 段落笔，共 1993.9 mm。整稿第 2 页和独立选页均为 452 段落笔，共 1386.9 mm。未连接设备。

在同一目录运行 python check.py 可核对两种导出的第 2 页。需要对应的 WriterStudio 环境。
