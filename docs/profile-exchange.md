# 我的笔迹 · 档案交换与 MCP

档案把笔迹参数和可选的汉字笔路一起保存，供不同草稿复用。工作台和 MCP 各自保存在本地。通过用户选定的 `.panache-profile.json` 文件交换，不扫描对方的资料目录。

## 工作台入口

在「笔迹 → 我的笔迹」从当前设置或照片创建档案。先试写，再保存并应用。个人样本可在编辑页继续补写，优先录入常用写法。照片只提供排版建议，原图不会存进档案。使用远程服务时，分析和试写会把相应图片或样本发送给该服务。

同字异写、连续书写节奏、光学字距和数学笔压可以一起保存。表格或方格稿请先核对固定字位，正文中未采集的字仍由基础字体提供。为了便于和旧稿交换，工作台字号与行距应用时四舍五入到整数像素，字距与扰动保留小数。

## 保存与查询

先用 `measure_handwriting` 分析图片，或者从自己要保留的书写参数开始。用 `handwriting_profiles` 提交一个 `operation`。下例是一份可以实际创建的档案。

```json
{"operation":{"action":"create","name":"课堂笔记","changes":{"font":"李国夫手写体.ttf","font_size":48,"ink":"#1b4165","word_spacing":4.2,"perturb_theta_sigma":0.024}}}
```

- `list` 按名称列出档案，每页最多 50 条。把 `next_offset` 传入下一次的 `offset`。返回 null 表示已经到末页。
- `get` 传 `id` 读取最新版本。普通回读中的 `hand_samples` 只含计数，不能用计数替代原始笔路。
- `update` 传 `profile` 和新 `name` 或局部 `changes`。不传的字段保留，null 删除单个参数。
- `delete` 按 `profile` 删除档案。已有草稿仍持有各自的参数和笔迹副本。

`profile` 是返回的 `{"id":"…","revision":1}`。更新、导出、删除和应用都检查版本。如果版本过期，先重读并核实要使用的设置。

## 应用与重放

在 `tune_handwriting` 的 `draft_id`、`expected_revision` 旁传入上述 `profile`。本次显式的 `changes` 优先，不会改写档案。档案不含笔路时清除旧草稿的自定义样本，避免混用两个人的笔迹。未指定的其他参数沿用草稿。在横线纸上先检查行距，必要时显式覆盖。保留手动微调时传 `preserve_local_adjustments=true`。应用后用 `preview_handwriting` 核对原稿和新版本。

## 交换格式

`export` 传 `profile` 和新的绝对文件路径 `path`，不会覆盖已有文件。文件可能含个人笔迹，请按本人意愿导出并妥善保管。`import` 传入绝对路径创建新档案，重名时会拒绝。

```json
{"version":1,"name":"课堂笔记","changes":{"ink":"#1b4165","word_spacing":4.2}}
```

- UTF-8 JSON 至多 640 KiB，名称 1–48 个字符，首尾不留空白，不含控制字符。
- `changes` 至少包含一项，不允许 null。可用 `font`（渲染端提供的字体文件名）、`ink`、`font_size`、`line_spacing`、`word_spacing`、`font_size_sigma`、`line_spacing_sigma`、`word_spacing_sigma`、`perturb_x_sigma`、`perturb_y_sigma`、`perturb_theta_sigma`、`ink_depth_sigma`、`ink_thickness`、`ink_opacity`、`ink_softness`、`writing_rhythm` 和 `optical_spacing`（整数 0–100）、`math_pen_dynamics`（布尔值）。取值范围见 `describe_controls`。
- 可在 `changes.hand_samples` 放入完整的 [v1 笔迹包](hand-samples.md) 对象。交换文件不含字体二进制、原始图片或逐点时间和压力。
