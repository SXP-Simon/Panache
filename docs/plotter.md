# 单线 SVG 和毫米轨迹

在仓库根目录运行下面的命令。最后一个参数指定一个新目录，程序不会覆盖已有目录。

```sh
cargo run --locked -p handwriting-core --example plotter -- crates/handwriting-core/examples/plotter.json plot-output
```

[示例页](../crates/handwriting-core/examples/plotter.json)包含两行公式、串联 RLC 电路和比较大小的流程图。可以把同一份 JSON 直接传给本地 MCP 的 `export_pen_paths`，从 `structuredContent` 读取 `svg` 字符串和 `trajectory` 对象。Rust 调用入口是 `handwriting_core::render::plotter::Sheet::render`。计算在本地完成，不调用外部渲染程序，也不连接设备。

| 命令行输出 | 用途 |
| --- | --- |
| `plot.svg` | 物理尺寸为毫米的单线图。每一笔独立使用一个无填充的 `path`，仅含 M、L 命令。 |
| `strokes.json` | `strokes` 按落笔顺序保存，每笔是一组 `[x,y]` 点。相邻笔之间抬笔，禁止跨笔连线。 |
| `native.png` | 同一布局、同一笔路的原生墨迹。 |
| `preview.png` | 用 `pen_mm` 指定的定宽圆笔重放导出点列。两张预览图都是每毫米 6 像素。 |

## 放置单页对象

```json
{
  "width_mm": 148, "height_mm": 210, "pen_mm": 0.42, "seed": 134,
  "items": [
    {"x_mm": 12, "y_mm": 15, "em_mm": 10, "source": "α/β = γ/δ"},
    {"x_mm": 12, "y_mm": 40, "em_mm": 8, "source": "\\begin{circuitikz}\\draw (0,0) to[R] (4,0);\\end{circuitikz}"}
  ]
}
```

- 页面左上角为原点，向右、向下为正。`x_mm` 和 `y_mm` 定位对象原生墨迹图块的左上角。导出点记录笔尖中心，坐标保留到 0.001 mm。纸张宽 10–420 mm、高 10–594 mm，笔宽 0.1–2 mm。线宽会计入边界检查，重叠由输入方安排。
- `em_mm` 是字号，范围 2–15 mm。电路或流程图中的一个坐标单位为 1.75 倍字号，图内纵轴向上，坐标跨度最多 300 mm。使用内嵌 Handlee 的笔宽、字高等度量选取已有的手写数学笔形。固定 `seed` 和对象顺序可重放。
- `source` 可写一行 Unicode 数学符号、分式和上下标，或一个完整的 [CircuiTikZ 环境](math-support.md#常见-circuitikz-电路)。例如 `∫`、`∇`、`α`、`β`、`∈`、`≥`、`⇒` 都有原生笔路。普通汉字、英文字母、数字、实心接点及其他没有可用中心线的内容会让整页导出失败。标签遵循同一规则。保留文字排版时仍可使用普通 PNG 或 PDF 导出。
- 每页 1–64 项，源码共不超过 8192 个 UTF-8 字节，单行数学内容不超过 256 个字符，轨迹最多 32768 点。命令行输入文件上限为 64 KiB。

## 在 WriterStudio 中导入

选择 SVG 导入并打开 `plot.svg`，保留原始物理比例。[WriterStudio 的 SVG 导入逻辑](https://github.com/ZhengXieGang/WriterStudio/blob/77fb17cbf42161f9f1d576e6669e2195f3179aea/writerstudio/content/svg_import.py)会将图形包围盒左下角移至原点，纵轴转为向上。按原比例导入时，点坐标对应 `(x − min_x, max_y − y)`，整页的空白边距需要在目标纸张上重新定位。`strokes.json` 供读取 Panache 轨迹的程序使用，不是 WriterStudio 的项目或字库文件。
