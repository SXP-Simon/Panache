# 笔迹测量接口

三端使用同一套 Rust 测量与字体排序逻辑。支持 PNG 和 JPEG，最大 16 MiB、1600 万像素。服务端可以设置更小的上传或像素上限。移动端在设备内分析，桌面端由本机服务分析。使用托管的 Web 版本时，图片会发送到所连接的服务。

## 输入

| 字段 | 含义 |
| --- | --- |
| `file` | 用户选择的图片。移动端使用现有的临时上传文件，MCP 改传本机绝对路径 `path` |
| `mode` | `sheet` 默认，或 `guided`、`notes` |
| `target_size` | 试写字号，整数 16–180 像素，默认 48 |
| `request_id` | HTTP 与 C ABI 可选，取消操作使用。建议每次创建新 UUID，仅接受 1–64 个字母、数字、下划线或短横线 |

- `sheet` 请打印[采集表](hand-profile.html)，字头向上拍摄。写字区域 156 × 104 毫米，四个空心方标的中心在矩形角点外侧，沿两轴各偏移 4 毫米。程序用连通区域的形状和相对位置寻找标记，按四点透视逆变换采样到 1200 × 800 像素，并清除格线。光照校正根据分块亮度的第 80 百分位插值估计纸面亮度，无法恢复过曝、折痕或被遮挡的内容。旧表也可以直接裁出 6 × 4 等宽格子，每行依次写「明月山河天地」。
- `guided` 使用白底或透明底的 6 × 4 网格图片，每格一个字，文字顺序同上，四周留白，无需印出格线。只从图像估计墨迹，不从静态图片推断笔顺、速度或压力。真实轨迹可另存为[笔迹包](hand-samples.md)。
- `notes` 选择浅色背景上的横排笔记，至少两行，合计至少六个分开的墨迹组。图片先校正光照，再在 ±12° 范围内搜索行方向，按投影切分行和有效区域。字形比例按墨迹组估计，不做 OCR。大幅透视、竖排、多栏、密集连笔和插图可能导致误分或无法测量。分组数不能当作字数。

## 调用和取消

- HTTP 用 `POST /api/measure_handwriting` 提交 `multipart/form-data`。取消用 `POST /api/measure_handwriting/{request_id}/cancel`。
- C ABI 使用 `handwriting_bridge_call`。`command` 传 `measure_handwriting`，`fields` 用字符串传入选项，`files.file` 提供 `name` 和应用数据目录内的 `path`。沿用现有 `data_dir`、`font_dir`。取消用 `command=cancel_measure_handwriting`，`task_id` 传原请求的 `request_id`。
- 取消请求返回 `cancelled` 布尔值，表示是否找到进行中的测量。原请求在下次检查点以 `cancelled` 结束。解码期间可能要等待当前步骤结束。分析不创建渲染任务，不将图片、路径或测量结果写入任务队列。调用者仍负责清理自己的临时上传文件。
- MCP 使用只读工具 `measure_handwriting`，由工具请求上下文传递取消信号，详见[使用说明](../crates/panache-mcp/README.md#个人笔迹参数)。

## 返回结果

`measurements` 返回分析图像中的字高、间距、近似笔宽、墨色、重心和波动量。`samples` 是采集格数或有效墨迹组数，`rows` 为行数，`rectified` 表示是否做过几何校正。长边超过 2304 像素的图片会先缩小。像素读数需按分析图比例理解。

`candidates` 最多包含三款内置字体，按 `fit.error` 从小到大排列。该值描述缩放后的字形外框比例误差，不表示身份或识别置信度。每项都有 `font` 和可单独试写的 `changes`，顶层 `changes` 取首选结果。试写沿用已有的渲染入口。分析不会替用户保存或修改草稿。

图片无法分割时，接口返回 `invalid_sample`。请检查留白、方向、光照和四个方标，或改用裁好的采集表。`invalid_image` 表示格式或解码错误，`image_limit`、`upload_limit` 表示超限。
