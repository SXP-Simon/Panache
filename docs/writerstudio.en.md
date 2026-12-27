# Send a page to a pen plotter

[中文指南](writerstudio.md)

Panache exports static pen paths. You can open a whole project in [WriterStudio](https://github.com/ZhengXieGang/WriterStudio) or insert a single page into a drawing. Panache leaves calibration and machine control to the plotter software.

## Preview a page

1. Check line breaks and margins in the regular preview. Select **Pen plotter** beside PDF and ZIP on desktop, or open the export menu on a phone. If the option is missing on the web, check that the server supports plotter export.
2. Enter the full sheet width, including margins, in millimetres. Panache scales the height to match the canvas. The A4 and A5 buttons set the width only. For landscape paper, enter the width of the long edge.
3. Draw a line on scrap paper and enter its measured width. Start with **Hybrid** and **Width compensation → Off**. Hybrid keeps original lines for tables, fraction bars and wires, and traces the centre of the ink for text. Try **Light** if heavy strokes look too thin.
4. Select **One** or **All** and choose **Update preview**. Zoom in on punctuation, intersections and narrow loops. **Pen lifts** shows travel in orange. **Path types** distinguishes original strokes, estimated centrelines and extra passes. These colours and the paper guides stay out of the pen paths.

## Choose a file

| Goal | In Panache | In WriterStudio |
| --- | --- | --- |
| Open one or more pages as a project | **Save .wsproj** | Save any work in progress, then use **File → Open**. You can hide or move separate blocks of writing. |
| Add just the page on screen to a drawing | **Save page .svg** | Use **Insert → SVG Vector**. Check placement after import because WriterStudio resets the local origin. Uses 1:1 mm; optional AxiDraw/`vpype` Inkscape layers (`by_color` / `by_kind`) are available via engine/API/MCP. |
| Drive a Z-axis or servo GRBL / Marlin plotter | **More formats → Page GRBL G-code / Framing G-code** | Offline GRBL 1.1 / Marlin (`G21`, `G90`, `frame` / `frame_then_pause`, rigid 2-point skewed-sheet align, `bed_mm` bounds check, `M0` pen swaps, duration estimate, `< 72` chars/line). Engine/API exports also support `z_pressure_mm`, `taper_mm`, `dot_dwell_ms` (gel/fountain-pen micro-dot dwell), `merge_gap_mm` (keep same-pen micro-gaps pen-down), and `LaserM3M5` / `MarlinM280` dialects. |
| Drive a classic HP-GL pen plotter (HP 7475A / Roland / Inkcut / Chiplotle) | **More formats → Page classic HP-GL (.hpgl)** | Offline HP-GL at 40 integer units/mm (pure ASCII, `< 72` chars/line, zero `-0`). Engine/API/bridge/MCP exports support `velocity_cm_s` (`1..=120`), 8-slot `pen_carousel` (`SP1..SP8`), `merge_gap_mm` (same-slot `PD` chaining), and pre-write `bed_mm` bounds checking. |
| Build custom CoreXY / SCARA / Python tools | **More formats → Open trajectory .plotter.json** | Vendor-neutral `panache-plotter` v1 JSON (top-left mm, `ruling_y_mm`, block `bbox_mm`, `ink_bbox_mm`, `estimated_seconds`, `pens`/`color`/`pen_index`, optional `max_segment_mm` arc subdivision for SCARA/BrachioGraph, and `pressure`). |

The SVG, G-code, HP-GL, and `.plotter.json` actions leave the preview open so you can turn the page and save another one. Over HTTP, the mobile C ABI bridge, or MCP (`export_writerstudio`), set `plotter_format` / `format` to `wsproj`, `svg`, `json`, `gcode`, or `hpgl` (with optional `svg_grouping`, `max_segment_mm`, `plotter_gcode` / `gcode`, `plotter_hpgl` / `hpgl`, and `plotter_calibration` / `calibration` + optional `calibration_height_mm` to emit the 4-block pure-vector hardware calibration sheet in any format without rasterizing manuscript text). The workbench dialog also includes **Hardware calibration → Load calibration sheet** to preview and export the same 4-block sheet directly, and its `toGcode` / `toHpgl` helpers accept `mergeGapMm`. You can also upload an **SVG 1.1 single-line font** (Hershey / EMS `<font>`) as the primary font across core, HTTP, bridge, and MCP `tune_handwriting(font_path=...)` to emit 100% native single-line strokes with automatic TTF/CJK and `MathPen` fallbacks. Run `cargo run --locked -p handwriting-core --example diy_plotter_kit -- target/diy-demo` or `scara_multipen_demo` to generate offline sample bundles, or `plotter_calibration_sheet -- target/cal-demo 148 210 0.35` for the CLI calibration generator. For headless scripts and `vpype`/Python pipelines without a GUI or HTTP server, build the zero-extra-dependency `panache-plot` CLI (`cargo build --locked -p handwriting-core --bin panache-plot`), which reads Markdown/LaTeX from `stdin` (or `--input`) and writes clean `json`, `gcode`, `frame-gcode`, `hpgl`, `svg`, or `wsproj` to `stdout` (or `--output`), supports `--calibration` without `--font`, `--fallback-font`, `--svg-grouping`, `--max-segment-mm`, `--lift`, `--merge-gap-mm`, `--dot-dwell-ms`, `--bed-mm`, `--velocity-cm-s`, and deterministic `--seed`.

## Anthropomorphic strokes and path order

Panache prunes dangling geometric spurs post-trace, preserves unbroken through-bars at T-junctions and diagonal-jog acute junctions, uses adaptive closed-loop simplification for small punctuation rings, decomposes axis-aligned rectangular frames (`口`/`囗`) into three human strokes while keeping ovals (`0`/`o`) as a single counter-clockwise loop starting near 11 o'clock, aligns upward-slanted horizontal bars, upward ticks, bottom-to-top vertical stems, junction-anchored `捺`/`横折`/`竖折`/`乚`, and hooked vertical stems (`亅`) back to natural writing order (preserving tapered falling strokes and monotonic rising ticks), records simulated cross-out slashes as native 2-point lines in Hybrid mode, keeps width-compensation extra passes paired immediately after their parent stroke (even beyond `0.21 mm` offsets), and groups strokes into adaptive rows, character cells, and recursive radical hierarchies (horizontal-before-vertical on crossings) instead of a fixed 9 mm grid to cut cross-page air travel.

## Before the first run

With the machine disconnected, set WriterStudio 0.4.5 to keep the last machine settings when opening a project. Check for an old start marker, which can shift each page by a different amount. Verify the paper size, axis directions, pen lift (or servo PWM dwell values), and travel limits. Preview the final path order in WriterStudio or your sender, then do a pen-up dry run and test on scrap paper.

Font outlines give an estimate of where the pen should travel. A fixed-width pen cannot reproduce pressure changes, and small gaps may fill in. Use a finer pen or a larger font if loops close up.
