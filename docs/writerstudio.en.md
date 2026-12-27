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
| Add just the page on screen to a drawing | **Save page .svg** | Use **Insert → SVG Vector**. Check placement after import because WriterStudio resets the local origin. The SVG uses millimetres at 1:1 scale. |
| Drive a Z-axis or SG90 servo GRBL plotter | **More formats → Page GRBL G-code** | Offline GRBL 1.1 (`G21`, `G90`, corner slowdown, `< 72` chars/line). Engine/API exports also support spring-pen `z_pressure_mm` and `taper_mm`. |
| Build custom CoreXY / SCARA / Python tools | **More formats → Open trajectory .plotter.json** | Vendor-neutral `panache-plotter` v1 JSON (top-left mm, precomputed `ruling_y_mm`, block `bbox_mm`, `air_travel_mm`, and `pressure`; engine/API exports sample `0.25..=1.0` ink pressure while the dialog fallback uses constant `0.9`). |

The SVG, G-code, and `.plotter.json` actions leave the preview open so you can turn the page and save another one. Over HTTP, the mobile C ABI bridge, or MCP (`export_writerstudio`), set `plotter_format` / `format` to `wsproj`, `svg`, `json`, or `gcode` (plus optional `plotter_gcode` / `gcode` config for Z-axis spring pressure or servo PWM). Run `cargo run --locked -p handwriting-core --example diy_plotter_kit -- target/diy-demo` to generate a sample STEM homework sheet in all offline formats.

## Anthropomorphic strokes and path order

Panache aligns extracted right-to-left upward-slanted horizontal bars and upward ticks back to left-to-right writing order (preserving tapered falling strokes), rotates closed loops to a counter-clockwise upper-left entry, records simulated cross-out slashes as native 2-point lines in Hybrid mode, and groups strokes into adaptive rows and character cells instead of a fixed 9 mm grid to cut cross-page air travel.

## Before the first run

With the machine disconnected, set WriterStudio 0.4.5 to keep the last machine settings when opening a project. Check for an old start marker, which can shift each page by a different amount. Verify the paper size, axis directions, pen lift (or servo PWM dwell values), and travel limits. Preview the final path order in WriterStudio or your sender, then do a pen-up dry run and test on scrap paper.

Font outlines give an estimate of where the pen should travel. A fixed-width pen cannot reproduce pressure changes, and small gaps may fill in. Use a finer pen or a larger font if loops close up.
