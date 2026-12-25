# 给出能处理的错误

下列两张图使用后续 Flutter 界面原型和模拟任务回执。视图还将调整，图中没有实际连接设备。

| [中文，整稿第 2 页空白](blank-zh.png) | [英文，纸高超限](size-en.png) |
| --- | --- |
| ![手机空页错误](mobile-blank-zh.png) | ![手机纸高错误](mobile-size-en.png) |

## 真实接口复测

使用本机 HTTP 服务，画布为 740 × 1050 像素。正常稿为一页手绘表格，每次只改变下表中的一个条件。

| 输入 | 任务结果 | 可行操作 |
| --- | --- | --- |
| 纸宽 850 mm，高度按比例变为约 1206 mm | writerstudio_size | 改用正确的实际纸宽或调整原稿长宽比 |
| 选择第 2 页 | writerstudio_page | 核对页码 |
| 空格替换正文 | writerstudio_blank | 选择含墨迹的页 |
| 生成长稿后立即取消 | cancelled | 等待取消完成，结果请求返回 409 |

非法模式、0 宽度、附带串口字段、预览与导出混用或同时要求 PDF 均在提交时得到 HTTP 400。这组用例执行完毕后，测试任务的结果目录为空。超过 12000 像素的长边另有 Rust 单测，返回 writerstudio_limit。

可用 `cargo test --locked -p handwriting-core --test writerstudio_book` 复核条件和错误码。
