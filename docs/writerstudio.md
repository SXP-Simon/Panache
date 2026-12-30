# 把 Panache 手写页交给 WriterStudio

[English quick start](writerstudio.en.md)

实验功能。适合已经在 Panache 调好字体、行距和页边距，希望用实体笔写在纸上的稿件。导出的 `.wsproj` 可以在 [WriterStudio](https://github.com/ZhengXieGang/WriterStudio) 打开。WriterStudio 负责笔路检查、设备标定和 G-code 生成。Panache 不连接串口，也不会下发运动指令。

## 从 Flutter 工作台开始

1. 先用常规预览调好行距、字体和字迹。在桌面或 Web 工作台点击与「导出 PDF」「导出图片 ZIP」并列的「写字机」。手机上打开导出菜单，选择「写字机」。旧引擎没有声明支持时，原来的两个入口照常显示。
2. 第一次会预览当前页，默认纸宽 210 mm、笔宽 0.35 mm、混合模式、关闭补偿。整页宽度包括两侧留白。A4、A5 快捷项只输入纸宽，高度由原画布比例决定。若为横向纸张，请填横向实测宽度。
3. 按实际用笔在纸上划线量宽。选择单页或全部后点「更新预览」。手机可以在设置和画面间切换。在同一份工程内翻页、缩放或开启「显示空程」都不需要重新生成。注意小数点、空心字母、格线交点以及笔尖离纸边的距离。放大到想比较的位置，只改笔宽、补偿或笔路模式再更新，可以在原位置看新结果。换纸宽、换页码范围或改稿后会重新显示整页。
4. 一页有多种来源时，可以打开「区分笔路」。绿色表示原生线条，蓝色表示从墨迹推算的中心线，粉色表示补线。图例同时列出每类的名称和条数。可以叠加橙色空程。关闭后回到真实笔宽的单色模拟，保存的工程始终相同。
5. 确认后点「保存 .wsproj」。画面来自即将保存的工程。想把一页插入已有工程时，点「导出本页 .svg」保存原尺寸单线矢量图。预览会留在当前页，方便继续翻页导出。若正文、字体、字迹设置、逐字微调或引擎变化，请先更新预览。取消文件选择后，可直接重试保存。
6. 在桌面保存到本地文件时，可点击「复制路径」，在 WriterStudio 中打开工程或插入 SVG 时粘贴。系统只返回文件名或远程地址时不会显示该按钮。Web 请在浏览器下载列表确认结果。手机上请把工程传到装有 WriterStudio 的电脑。

### 纸张预设、辅助线、分块对象与单线 SVG

- **纸张预设与信纸辅助线**：从稿件导出的 `.wsproj` 会匹配 WriterStudio 内置的纸张预设名（如 `A4`、`A5`），并在 `page.guide` 写入信纸辅助线。横线纸按 Panache 的实际行高和页边距设置 `style: "lines"`，空白纸显式设为 `style: "none"`（避免上游缺省回退为满页 `10 × 10 mm` 方格）。辅助线仅用于界面对齐，不会写入 G-code。
- **不重叠版面带对象**：每页按至少 `max(0.35 × 字号缩放, 2.4 mm)` 的纵向留白自上而下拆分为最多 128 个静态对象（单块仍命名为 `Panache`，多块命名为 `Panache 1..K`），任意两块包围盒不重叠（`check_layout` 无重叠告警），保持阅读顺序，可在 WriterStudio 中单独隐藏表格框或平移某段电路图、公式（适合预印表套打与局部微调）。离线单张透明 PNG 仍保持单对象。
- **1:1 物理毫米单线 `.svg`**：输出声明 `width="<w>mm" height="<h>mm" viewBox="0 0 <w> <h>"`（1 用户单位 = 1 mm，左上原点），默认按版面带分组为 `<path id="panache">` 或 `panache-1..k`（`SvgGrouping::Blocks`）。按需可选 AxiDraw / `vpype` 兼容的 Inkscape `<g inkscape:groupmode="layer">` 分层导出（`by_color` 按色分笔、`by_kind` 按原生/中心线/补线分层、`axidraw`：输出不落笔的 `%0-guide` 纸张/横线/墨迹包围盒/四角 L 型套准参考层、编号笔层 `1-pen-#...` 与多色之间的 `!pause-pen-{n}-{hex}` 自动换笔暂停层，兼容 `axicli --mode plot` 与 `--mode layers --layer N`；或 `preview`：在 `axidraw` 之上追加不落笔的 `%0-travel` 橙色空程/紫色换笔虚线层与 `%0-direction` 青色起笔圆点/弧长中点运笔箭头层，浏览器可直接核查运笔方向与空程且 AxiDraw 自动跳过）。可在 WriterStudio 通过「插入 → SVG 矢量图」放入现有页面而不覆盖当前工程（注意上游 `import_svg` 会把插入对象局部原点归零，放置后请核对位置）。MCP 工具 `export_writerstudio` 也支持 `"format": "svg"`（单页导出）及 `"svg_grouping"`。配套零依赖离线预检脚本 `examples/plotter/plotter_svg_preflight.py`（支持 `--bed-mm`、`--require-physical-units`、`--no-axidraw-layers`、`--allow-negative`、`--strict` 与 `--format summary|json`，阻断 `<!DOCTYPE`/`<!ENTITY` `E_UNSAFE_XML` 与超长非有限数值 `E_INVALID_COORD`，按 AxiDraw 规则跳过 `%` 层并记录 `!` 暂停层，拦截 `E_UNCONVERTED_TEXT`、`E_EMBEDDED_RASTER`、`E_VIEWBOX_SCALE_MISMATCH`、`E_BED_BOUNDS` 与隐式填充 `W_FILLED_SHAPE`）。
- **开放轨迹 `.plotter.json`（`panache-plotter` v1）**：无厂商锁定格式，统一使用左上原点物理毫米坐标，包含 `preset_name`、`guide.ruling_y_mm`（预计算横线参考，`reference_only: true`）、`stats`（含 `pen_down_mm`、`air_travel_mm`、`ink_bbox_mm` 与 `estimated_seconds`）、分块 `bbox_mm`、笔色表 `pens`、每笔 `color` / `pen_index` 与逐顶点压感数组 `pressure`；可选 `max_segment_mm` 对长直线做等弧长细分并线性插值压感，消除 SCARA / BrachioGraph 等非线性连杆臂的弦高误差。提供正式 Draft 2020-12 契约 [`docs/schemas/panache-plotter.v1.schema.json`](schemas/panache-plotter.v1.schema.json) 与零第三方依赖的离线运动学解算脚本 `examples/plotter/plotter_json_to_kinematics.py`（支持 `--kinematics corexy` 输出 `A/B` 步进脉冲、`scara` 串联 2 连杆逆解/正解自检、`polargraph` V 型悬挂双绳绳长/静力张力比与弦垂误差，以及 `fivebar` 对称五连杆并联 SCARA 逆解/正解、传动角与 Type-2 奇异/翻转拦截，支持 `summary`/`csv`/`jsonl`）及双模式离线预检脚本 `examples/plotter/plotter_json_preflight.py`（支持 `--kind auto|plotter-json|wsproj`、`--bed-mm`、`--hotspot-top`、`--strict` 与 `summary`/`json` 报告，校核 `.plotter.json` v1 契约/`stats` 与压感笔色一致性、拦截 `.wsproj` v1 字段或隐私泄露并给出 `--stroke-range <K>..` 空程热点）。核心层、HTTP API、移动端桥接与 MCP 导出从墨迹采样的 `0.25..=1.0` 局部压感；工作台弹窗「更多格式」从当前已预览 `.wsproj` 零重排生成，并已补齐 `pens`、`color`/`pen_index`、弧长连续 C1 压感包络与可选 `maxSegmentMm` 等弧长细分。注意 `.wsproj` 文件严格保持 v1 白名单，不含 `pressure`、`color` 或 `pen_index` 字段。
- **离线确定性 GRBL / grblHAL / Marlin / Klipper `.gcode`（单页）**：同时支持 **Z 轴抬笔**（核心层/API 可选弹簧笔压感 `z_pressure_mm` 与起收笔渐入渐出 `taper_mm` 自动细分）和 **舵机/模拟输出控制**（`GrblM3`、`LaserM3M5`、`MarlinM280`、`KlipperSetServo` `SET_SERVO SERVO=pen ANGLE=..` 与 `GrblHalM68` 即时模拟输出 `M68 E.. Q..` 五种方言，带停顿与收尾复位；Klipper 需配置 `[servo pen]` 与 `[pause_resume]`/`PAUSE` 宏，使用 `PAUSE` 替代 `M0` 并省略 `M2`；serde/CLI 兼容 `grblhal_m67`/`grblhal-m67` 别名），支持自定义停靠/换笔坐标 `park_mm`（默认 `None` 等价 `[0, 0]`）、随 `angle_deg` / `two_point_align` 同步偏转的 `frame` 空走框定 / `frame_then_pause` 先框后写、准确反映框定与 `merge_gap_mm` 的 `; Travel:` 统计、两点刚体斜纸对齐（拒绝 `> 3%` 比例漂移）、工作台行程 `bed_mm` 越界前检、多色换笔暂停分组、短点驻留 `dot_dwell_ms`（对 `<= 0.45 mm` 标点/小数点在落笔后追加 `G4 P..` 停顿，默认 `0` 保持输出逐字节不变）、微间隙接笔 `merge_gap_mm`（`0..=1.0` mm，默认 `0` 关闭，同色非短点相邻端点不抬笔直连以消减接点墨团）、可选进度与续写标记 `progress`（`off` | `comments` | `m73` | `lcd`，默认 `off` 逐字节不变；`comments` 发射与 `--stroke-range` 1:1 对应的 `; Stroke K/N` 并兼容全部控制器；`m73`/`lcd` 发射时间加权 `M73 P.. R..` 与 `<= 16` 字符 `M117` LCD 进度及换笔色提示，面向 Marlin/Klipper/OctoPrint，勿发给原版 8 位 GRBL 1.1；拒绝 `frame` 模式）、转角减速、单行 `< 72` ASCII 字符、零 `-0` 与 `; Bounds:` / `; Est. time:` 头注释。配套零依赖离线安全预检脚本 `examples/plotter/plotter_gcode_preflight.py`（支持 `--dialect auto|grbl-1.1|grblhal|marlin|klipper`、`--bed-mm`、`--strict` 与 `--format summary|json`，模态模拟 Z 轴与全部 5 种舵机/模拟输出方言并拦截 `E_DRAG_RAPID`、`E_NO_FEEDRATE`、`E_NON_METRIC`、`E_BED_BOUNDS`、`E_DIALECT_INCOMPAT`、`E_END_PEN_DOWN` 与 `E_BAD_NUMBER`）。工作台预览弹窗直接显示预估耗时并支持一键导出空走框定 G-code。Panache **不连接任何串口或 USB 设备**；上机前务必先抬笔空程核对原点、可达行程与抬落笔方向/脉宽。
- **离线经典 HP-GL `.hpgl`（单页）**：按标准 `40` 整数绘图单位/mm 输出纯 ASCII 指令（`IN;`、`VS<n>;`、`FS<n>;`、`SP1;`..`SP8;`、`PU`/`PD`、`PU<park>;`、`SP0;`），每行严格 `< 72` 字符且不含 `-0`；任务中途切换笔槽时在 `SP<n>;` 前显式发射 `PU;`，防止未自动抬笔的 DIY HP-GL 桥接器或刻字机拖笔回槽。核心层、HTTP API、移动端桥接与 MCP 支持 `velocity_cm_s`（`1..=120`）、`force`（可选笔压 `FS1..FS8`，CLI 可用 `--hpgl-force`）、`park_mm`（自定义收尾停靠坐标，默认 `None` 等价 `PU0,0;`）、`frame_only`（无落笔旋转空走框定，CLI 可用 `--format frame-hpgl`）、`pen_carousel`（默认将墨色按首次出现顺序分组映射至 8 槽笔轮）、`merge_gap_mm`（同笔槽微间隙续写 `PD`）、刚体平移/旋转/两点斜纸对齐（`offset_mm`、`angle_deg`、`two_point_align`，拒绝 `> 3%` 比例漂移）及写前 `bed_mm` 越界检查，可直接交付 HP 7475A/Roland/Graphtec、Inkcut 或 Chiplotle。配套零依赖离线安全预检脚本 `examples/plotter/plotter_hpgl_preflight.py`（支持 `--bed-mm`、`--max-pens` 默认 `8` / HP 7475A 用 `6`、`--units-per-mm`、`--allow-negative`、`--strict` 与 `--format summary|json`，安全跳过 `LB...ETX` 标签并拦截 `E_PEN_SWAP_DOWN`、`E_DRAW_WITHOUT_PEN`、`E_INVALID_CAROUSEL_SLOT`、`E_FLOAT_COORD`、`E_ODD_COORD_COUNT`、`E_PARAM_RANGE`、`E_BED_BOUNDS`、`E_END_PEN_DOWN` 及 `W_END_PEN_UNCAPPED`）。工作台弹窗「更多格式」同步提供单笔 `SP1;` `.hpgl` 快捷导出。
- **离线整包导出预检（`examples/plotter/plotter_bundle_preflight.py`）**：针对 `panache-plot --out-dir`（含 `--pen-layers`）生成的多页/分笔目录，零第三方依赖校验 `manifest.json` 白名单与 `profile`、拦截路径穿越/符号链接（`lstat` + `O_NOFOLLOW`、`E_UNSAFE_PATH`）、缺失/空文件/超限与未登记文件（`W_UNLISTED_FILE`），原进程串联 `plotter_{gcode,hpgl,svg,dxf,json}_preflight.py`（自动按 `manifest` 宽高设默认床尺寸，对 `hp7475a` 默认 6 槽笔轮、对 `corexy-marlin`/`klipper-pen` 推导方言），并核验 `book.preview.html` 离线 CSP（`default-src 'none'`）、零外链与 `#panache-plotter-data` 轨迹统计一致性（退出码 `0` / `2` / `1`）。
- **拟人化运笔与逐字成字笔序**：骨架路径消除 `ends == false` 阶段内框左壁的 1px 向上碎笔（首步采用右/下优先向并即时排空新暴露度-1 端点），对全部 8 个进入方向在 `line.len() >= 2` 时对称启用交点 `branch_cos` 直行前瞻（使用拐角保护的 11 步入笔弦、6 步单步穿透 1 px 孪生四向交点前瞻、候选覆盖阈值 `0.70`、T 型止步——垂直/无前向延续保留活动 `edges` 的八向对穿检查（深度 `3` / 八向差 `3..=5`），`cos < 0.62` 斜入横架改查追踪前 `init_edges`（真实三向交点、深度 `>= 8` / 越过 2 px 交点颈部后 `dot <= -0.90` 以免误拆 `回` 底角顿笔），以及 12 步单次过交点前瞻的 `in_dy >= -0.45 -> out_dy <= -0.48`（`ov[1] <= -1.8`、`out_dy - in_dy <= -0.38`）向上突变劫持过滤（仅当剩余路径通过 `decompose_rect_box` 时以惰性 `closes_box_loop` 豁免近闭环方框收边，以保住 `明` 中「日」字左壁并避免 `由` 闭环漏拆）和真实三向交点 `cos < -0.35` 发卡弯止步（豁免 `横撇`），避免 `建`/`方`/`马`/`书`/`承`/`阅`/`病`/`痛` 竖/撇/横折误并），并以横穿第三笔见证等五重守卫重连 `十`/`王`/`丰`/`井`/`表` 及 `方` 交叉断笔（`dot_tt >= 0.94` 且有横穿见证时允许横向偏移 `(2.2 × scale).max(0.35 × gap)`，不误并平行等号、虚线或 `口` 直角；并设 5 顶点 `\` 见证弦斜向弯撇重连通道，合并 `女字底` 跨 `撇点` 长点断笔与反向撇尾而零影响 `提` 画）；自动矫正右→左的扛肩横与水平交点封口横（`绝` 类 `ady <= 0.08 × adx`）、提画（保留单调收锋的平撇）、倾斜竖画（`|dx/dy| <= 0.45`，交点悬挂单端陡撇 `<= 0.62`）的由下往上逆笔、交点锚定的「捺/横折/竖折/竖弯钩」右下→左上逆向追踪、明显钩谷或右鼓弯钩（`母`/`阅` 类底端起笔逆向）的「竖钩/横折钩」逆笔与顺时针闭环（平滑重排为逆时针 11 点起笔）；追踪后以空间哈希几何剪除单端毛刺，T 型交点与锐角交点对角缩颈保护直行主干，小圆环使用自适应容差抽稀，将轴对齐的「口/囗」类方框（含带楷体顿笔角点及 1–5 px 微缺口的近闭环四壁框）拆解为人类三笔顺序并保留 `0`/`o` 单笔闭环，并在补偿前拆分楷体连写的 `┌`（上横+左竖，宽高比放宽至 `>= 0.38`，以两走廊校验覆盖 `厂`/`广`/`疒`/`斤` 等向左撇出的 `竖撇` 左上框）、不对称右腿与内收钩尖 `冂`（`眼`/`艮`/`房`/`周`/`内`）、右开口四壁 C 框（`追`）及与 `┐` 成对出现的四壁框 `└`（左竖+底封口，保持 `匚`/`凵` 的单笔竖折完整）；混合模式将错字涂改划消线记录为 2 点原生单线笔路；笔路规划改用端点桶精确 `0.205 mm` 欧氏门控 `groups()`、带同列约束与碎片高度检查的 `2.45 × unit_h` 防腰斩自适应行带、`0.14 × rh` 宽部首间隙合字守卫（`cell_w >= 0.18 × rh` 且 `comb_w <= 1.18 × rh`，辅以带右框/顶左点/内芯/无双左壁校验的 `门` 窄左壁前瞻合字，排除 `11`/`1问`/`川川`）与递归部首层级（递归深度上限提至 `6`；前置上三包围 `冂`/`门` 先外框后内芯（`同`/`周`/`冈`/`网`/`用`/`内`/`肉`/`向`/`问`/`间`/`闻`/`阅`/`闭`/`闲`）、左上包围 `广`/`厂`/`疒`/`尸`/`户`（按 `丶 -> 一 -> 横折 -> 尸右短竖 -> 尸封横 -> 丿 -> 疒左翼 -> 内芯` 规范输出）、双侧字头 `艹`/`⺮`（`一 -> 左丨 -> 右丿 -> 下部`、`左⺮ -> 右⺮ -> 下部`，附 `no_wide_bend` 与忽略 `Kind::Extra` 的 `is_fused_half` 排除 `能` 右上 `匕` 宽折弯笔，阻止 `箱`/`篮`/`筷`/`答`/`笑`/`药` 被竖向劈裂）与右上 `气字头`（`Rule 0g`，`丿 -> 上横 -> 内部短横架 -> 横斜钩 ⺄ -> 内芯`，兼容断角 `⺄` 覆盖 `气`/`氧`/`氢`/`氮`/`氛`/`氯`/`氦`/`氖`/`氩`）及屋盖包围 `Rule 0h`（`雨字头` 复合字按 `上横 -> 左垂点 -> 横钩 -> [右短钩] -> 中竖 -> 左点 -> 右点 -> 下部内芯` 覆盖 `雪`/`雷`/`雾`/`需`/`霜`/`露`/`震`/`霞`；`宀`/`冖`/`穴` 按 `[顶中点] -> 左垂点 -> 横钩 -> [右短钩] -> [穴字头八字撇捺] -> 下部内芯` 覆盖 `宝`/`家`/`安`/`定`/`字`/`宇`/`宙`/`写`/`军`/`冠`/`空`/`究`）与 `弋`/`戈`/`氐` 斜钩 `Rule 0i`（按 `[左/上部构件] -> 斜钩 -> [右穿斜撇] -> [末点]` 覆盖 `弋`/`式`/`武`/`贰`/`戈`/`戊`/`戌`/`戍`/`成`/`我`/`戒`/`战`/`或`/`栽`/`载`/`找`/`浅`/`线`/`残` 与 `氏`/`纸`/`低`/`底`，并以底谷右偏 `>= 0.86 × cw` 与顶折 `<= 0.22 × cw` 排除 `电`/`屯`/`比`/`北`/`儿`/`毛` 等 `竖弯钩` 及 `凤`/`凡` `横斜钩`）与底部 `皿`/`心` 部首 `Rule 0j`（`Rule 0j-1` 置于 `Rule 0b` 前，以底长横右伸 `bar.right >= frame_right + 0.08 × cw` 区分封闭 `囗`/`四`/`日`/`目`/`田`，按 `[上部] -> [角点碎笔] -> 左竖 -> 横折（或上横->右竖） -> 内左竖 -> 内右竖 -> 底长横` 矫正复合 `皿字底` 如 `盒`/`盖`/`盐`/`监`/`盟`/`孟`/`蓝`/`温`——实字独体 `皿` 在 `groups()` 阶段已融为单批次，未改动全局聚合；`Rule 0j-2` 置于 `Rule 0i` 与 `Rule 1` 之间，按 `[上部] -> 左点 -> 卧钩 -> [钩尖] -> [中点] -> [右点]` 覆盖 `心`/`想`/`念`/`怨`/`忠` 并兼容 `CharCell` 拆离左点后的独体 `心` 右子格）及底部 `四点底 灬` `Rule 0k`（置于 `Rule 0j-2` 与 `Rule 1` 之间，支持 3–4 笔组以兼容 `groups()` 内左二点粘连如 `熊 64px`、上部主干融并最左点如 `焦 64px` 及邻近微碎笔，按 `[上部] -> 四点从左到右` 矫正 `点`/`热`/`然`/`照`/`焦`/`熟`/`熊`/`烈`/`燕`/`黑`，并显式排除 `卧钩` 宽底及 `⺗` 中竖钩如 `恭`/`慕`）优先于左右拆分 `Rule 1`（增设双侧上半部约束防止底角短点误拆）、左右结构 `Rule 1` 规范标记及支持多笔组与右部外探 `竖撇`/`斜撇` 的上段左界、排除右上 `横折` 拐角误判平捺扫尾与最优非薄片分界选取，防止 `明`/`朋`/`新`/`好`/`吹`/`唱`/`喝`/`鸭`/`稳`/`秘`/`秒` 等穿插跳笔；中轴对称先中后翼（增加左右翼合计纵跨 `<= 0.78 × ch` 与中干间距 `<= 0.28 × cw` 校验防止 `花` 下部 `化` 误判）、全包围 `囗` 先外框再内芯最后封口、三面包围 `凵` 先内后框与 `匚` 上横→内芯→左竖→底封口、右上包围 `勹`（`Rule 2c-1`，先 `丿 -> 𠃌` 再内芯，兼容断角与角点碎笔，覆盖 `句`/`包`/`勺`/`匀`/`勾`/`勿`/`匆`/`旬`/`匍`）与满宽 `𠃌`（`Rule 2c-2`，`司`/`习`，配合 `Rule 0c` `is_u_full` 左下角采样点守卫防止误判为 `凵` 底托）、悬挑 T 钩框 `可`（`Rule 2d`，`一 -> 左中口 -> 右竖钩 亅`，覆盖 `可`/`哥`/`何`/`奇`）、`走字底` 先外后内、`建字底` `廴` 先内后外（`Rule 2a` `is_bottom_sweep` 要求真实 `平捺` 右下斜度以防平直底横误判为 `辶`）、交叉独体字 `力`/`九` 规范笔序与收笔贯腰横/提字元 `Rule 0a-3`（`女`/`女字旁`/`女字底`：`撇点 ㄑ -> 撇 丿 -> [微碎笔] -> 横/提 一`，支持 `ch >= 0.38 × cw` 扁平子格、1–3 段拆裂 `撇点`、微下拱 `覆仰横` 与拆分贯腰横，覆盖 `女`/`安`/`好`/`姑`/`妥`/`耍`/`妻` 等）与 `Rule 0a-4`（`子`/`子字旁`/`子字底`：`横撇 乛 -> 弯钩 亅 -> [微碎笔] -> 横/提 一`，兼容粘连 `横撇+弯钩` 双笔子格覆盖 `子`/`字`/`好` 右半部，并以右上折角连续性、内横排除与对立上点排除严格拒绝 `于`/`干`/`平`/`草`/`七`/`木`）与 `Rule 0a-5`（`竖弯钩 乚` 末笔笔顺：覆盖整笔 `乚` 与被横/斜撇拆分的双段 `乚`，含窄画布 `儿` 宽间隙 `CharCell` 合字与 `化 64px` 跨竖分断 `撇` 顺笔，多笔左右合体字让渡 `Rule 1` 处理右子格并排除 `尤`/`龙`/`山`/`出`/`凶`/`十`/`土`/`士`/`干`/`于`/`寸`/`才`/`九`/`力`/`弋`/`戈`/`心`/`乙`）与 `Rule 0a-6`（`方`/`方字旁`/`万` `先横折钩后撇` 笔顺：覆盖整笔与断角双段 `横+竖钩`，兼容 `放`/`施` 类内收钩尖并严格排除 `勹`/`夕`/`久`/`欠`/`饣`/`九`/`几`/`凡`）与 `Rule 0a-7`（`长` 与未粘连右旁 `长` 字系如 `张`/`账`/`胀` 规范笔顺 `右上短撇 -> 中横 -> 左竖(+提) -> 右下捺`：`怅` 因 `忄` 与中横物理粘连保持原样，兼容连写 `竖提` 与反向追踪 `提` 画，并以 `ur_pie.bottom <= bar.top + 0.05×ch` 及 `stem.top <= bar.top - 0.22×ch` 排除 `衣`/`表`/`展`/`农`/`旅`/`良`/`食`）及 `Rule 0a-8`（`火`/`火字旁`/`灭` 规范笔顺 `左点 -> [微碎笔] -> 右短撇 -> 中竖撇 -> 右下捺/点`，覆盖 `火`/`灭`/`灯`/`烧`/`炒`/`煤`/`炮`/`烟`/`烦`/`燥`/`灿`/`烤`/`烘` 等未粘连子格：物理粘连的 `竖撇+捺` 保持原样不改全局追踪拓扑，并以宽幅斜扫 `竖撇` `cp0[0] >= cp1[0] + 0.28×cw` 与向下/右下 `左点` `lp1[0] >= lp0[0] - 0.03×cw` 排除 `木`/`禾`/`米`/`水`/`永`/`求`/`衣`/`表`/`少`/`小`/`州`/`心`/`必`/`示`）与 `Rule 0a-9`（`马`/`马字旁` 规范笔顺 `横折 -> 竖折折钩 -> [微碎笔] -> 底横/提`，双分支覆盖分离 `横折 + 竖折折钩` 及粘连 `横折+竖折` 上腔体 + 右下 `折钩`，兼容左右双向追踪的 `底提`，覆盖 `妈`/`驱`/`驰`/`驶`/`骗`/`驯` 等未粘连子格，严格跳过 `Kind::Native` 并以真实右上折角、上腔体弧长与底提高于钩底守卫排除 `鸟`/`乌`/`弓`/`与`/`亏`/`写`/`母`/`包`/`句`）及 `Rule 0a-10`（`斤` 与右旁/包围 `斤` 规范笔顺 `顶平撇 -> 左竖撇 -> [微碎笔] -> 中横 -> 右竖`，兼容右→左与左→右双向追踪的 `顶平撇` 及邻近微碎笔，覆盖 `斩`/`所`/`新`/`祈`/`折`/`听`/`近`/`欣`/`匠`/`斧`/`渐` 等未粘连子格，严格跳过 `Kind::Native` 并以 `right_stem` T 型下挂及直竖守卫排除 `厂`/`广`/`反`/`后`/`盾`/`户`/`尺`/`尸`/`毛`/`手`/`千`/`升`/`牛`/`生`/`失`/`矢`）与 `Rule 0a-11`（`牛` 规范笔顺 `左短撇 -> 上短横 -> 下长横 -> 中竖`、`牜` `牛字旁` 规范笔顺 `左短撇 -> 上短横 -> 竖 -> 提`（三分支覆盖整竖整提、断提尖与断竖整提）及 `生` 规范笔顺 `左短撇 -> 上横 -> 中横 -> 中竖 -> 底长横`，覆盖 `牛`/`件`/`解`/`物`/`特`/`牧`/`牲`/`牺`/`牡`/`胜` 等未粘连子格，严格跳过 `Kind::Native`、校验可选微碎笔邻近核心笔划并排除 `午`/`失`/`矢`/`朱`/`禾`/`木`/`千`/`升`/`手`/`毛`/`丰`/`王`/`土`/`士`/`年`/`开`/`井`/`半`/`平`/`干`/`于`/`寸`/`才`/`告`）及 `Rule 0a-12`（`石` 与 `石字旁` 规范笔顺 `横 -> 撇 -> 口左竖 -> 口横折 (或口上横 -> 口右竖) -> 口底横`，覆盖标准三笔 `口` `K1`、断角四笔 `口` `K2` 及粘连三壁 `コ` 含可选底右延尾 `K3`，覆盖 `石`/`破`/`硅`/`砖`/`硝`/`硬`/`砂`/`确`/`碗`/`碑`/`矿` 等未粘连子格，严格跳过 `Kind::Native`、校验微碎笔邻近核心笔划并排除 `右`/`后`/`布`/`有`/`百`/`白`/`古`/`台`/`叶`/`名`/`吉`/`口`/`日`/`目`/`田`/`厂`/`广`/`压`/`历`/`厅`/`原`/`左`/`在`/`友`）与 `Rule 0a-13`（`虫` 与 `虫字旁` 规范笔顺 `口 -> 中竖 -> 提 -> 点`，将外层 `all_centerline` 子格上限放宽至 `2..=8` 并保留 `Rule 0a-3` 的 `3..=7` 上界，覆盖封闭四壁 `口` `C0`、`口左竖+三壁横折横` `C1`、标准三笔 `口` `C2` 与断角四笔 `口` `C3` 四种拓扑，兼容双向追踪 `提` 与邻近微碎笔，覆盖 `虫`/`虽`/`融`/`蚊`/`蚁`/`蜡`/`触`/`蝇`/`强`/`蚀`/`虾`/`独` 等未粘连子格，严格跳过 `Kind::Native` 并排除 `中`/`串`/`申`/`甲`/`由`/`口`/`日`/`目`/`田`/`土`/`工`/`品`/`吕`/`贵`/`遗`/`车`/`东`/`本`/`果`/`束`/`史`/`吏`/`更`/`里`/`重`）与 `Rule 0a-14`（`贝`/`见`/`页` 字系规范笔顺：抽离 `insert_stub_after_nearest_core` 复用邻近微碎笔回插，覆盖 `贝`（`左竖 -> 横折 (或上横 -> 右竖) -> 撇 -> 点`）、`见`（末笔为 `竖弯钩`）与 `页`（`顶横 -> 短撇 -> 贝体`），兼容可选邻近微碎笔并覆盖 `贝`/`贫`/`见`/`视`/`质`/`货`/`页`/`项`/`顺`/`须`/`顾`/`预`/`领` 等未粘连子格，严格跳过 `Kind::Native` 并排除 `目`/`日`/`口`/`田`/`由`/`甲`/`申`/`四`/`皿`/`且`/`具`/`直`/`真`/`县`/`同`/`周`/`冈`/`网`/`用`/`内`/`肉`/`向`/`风`/`凤`/`凡`/`几`/`月`/`丹`/`册`/`央`/`久`/`欠`/`只`/`兄`/`兑`/`克`/`儿`/`元`/`先`/`光`）及 `Rule 0a-15`（`车` 与 `车字旁` 规范笔顺：覆盖 `che_full` `上横 -> [撇折上尖] -> 撇折 -> 下长横 -> 中竖` 与 `che_radical` `上横 -> [撇折上尖] -> 撇折 -> 中竖 -> 提`，兼容 1–2 段拆裂上横、完整 `ㄥ` 或拆裂 `撇+中横`、1–2 段中竖、1–2 段下横/`提` 及经 `insert_stub_after_nearest_core` 回插的邻近微碎笔，覆盖 `车`/`转`/`轮`/`轻`/`较`/`软`/`轴`/`辅`/`军`/`辆`/`辑`/`库`/`暂`/`辉`/`斩`/`连`/`轨`/`输` 等未粘连子格，严格跳过 `Kind::Native` 并排除 `东`/`乐`/`练`/`牛`/`生`/`午`/`年`/`丰`/`王`/`土`/`士`/`干`/`于`/`开`/`井`/`羊`/`美`/`半`/`平`/`手`/`毛`/`失`/`矢`/`朱`/`未`/`末`/`本`/`木`/`禾`/`中`/`申`/`由`/`甲`/`田`/`虫`/`母`/`舟`/`特`/`物`/`牧`/`衣`/`表`/`长`/`马`/`书`/`专`/`传`/`云`/`去`/`至`/`室`/`牙`）与 `Rule 0a-16`（`礻` 示字旁 `点 -> 横撇 -> 竖 -> 右点` 与 `衤` 衣字旁 `点 -> 横撇 -> 竖 -> 右短撇 -> 右点` 规范笔顺：在 `ch >= 1.68 × cw` 窄长左部子格下覆盖 `A1a` 完整 `横撇`、`A1b` 粘连 `横+竖`、`A2` 拆裂 `横+撇+竖`、`A3` 拆裂 `横+撇竖+下撇`、`B1` 融合 `点+撇`、`B2` 融合 `点+竖` 六类拓扑及倒 V 融合下翼 `^`、双向追踪 `下撇` 与邻近微碎笔回插，覆盖 `seed=42` 变动字 `礼`/`社`/`视`/`祝` 及 `seed=7` `祥`/`祈`/`禅`/`被`/`袖`/`裤`/`襟`/`褪`/`禧`/`祀`/`祷`/`初`/`补`/`衫`/`裕`/`裙`/`裸`/`袜`/`祖`/`袍` 等未粘连子格，严格跳过 `Kind::Native` 并排除 `木`/`禾`/`米`/`火`/`水`/`氵`/`忄`/`讠`/`方`/`户`/`尸`/`广`/`厂`/`疒`/`永`/`衣`/`表`/`林`/`村`/`树`/`校`/`根`/`和`/`科`/`种`/`程`/`稳`/`粉`/`精`/`糖`/`施`/`旅`/`族`/`洗`/`海`/`清`/`良`/`郎`/`说`/`读`/`请`/`词`/`王`/`丰`/`土`/`牛`/`生`/`车`/`马`/`虫`/`石`/`贝`/`页`/`斤`/`女`/`子`）及 `Rule 0a-17`（`钅` 金字旁规范笔顺 `左斜撇 -> 上短横 -> 中短横 -> 下横 -> 竖 -> 提` 或整笔 `竖提`：在 `ch >= 1.35 × cw`、`5..=7` 批次子格下要求三道分离横阶、`竖` 不越上横且穿下横、`竖提` 具备底部回折上挑并兼容双向追踪 `提` 画与邻近微碎笔回插，覆盖 `seed=42` `80px` 变动字 `钱`/`铁`/`银` 及 `seed=7` `铜`/`锁`/`锡`/`铃`/`钢`/`钓`/`钠`/`锈`/`锌`/`钻`/`钧`/`钟`/`钉`/`铅`/`锦` 等未粘连子格，严格跳过 `Kind::Native` 并排除 `饣`/`彳`/`亻`/`禾`/`木`/`牛`/`生`/`矢`/`车`/`石`/`礻`/`衤`/`竹`/`气`/`王`/`丰`/`土`/`干`/`平`/`年`）与 `Rule 0a-18`（`耳` / `耳字旁` 规范笔顺 `上横 -> 左竖 -> 内上横 -> 内下横 -> 底横/提 -> 右长竖`：在 `ch >= 0.48 × cw`、`6..=7` 批次子格下要求双侧外伸上横、居中内缩两条内短横（跨度 `0.45..=+0.20` 干距）、左侧外伸且止于右长竖底之上的底横/`提`、止于底横/`提` 附近的左竖与向下出头的右长竖，兼容邻近微碎笔回插，覆盖 `seed=42` 变动字 `耳` 及 `seed=7` `聪`/`聆`/`耶`/`闻`/`耸`/`聘`/`聋`/`取`/`耻`/`耿`/`职`/`联`/`耽`/`辑` 等未粘连子格，严格跳过 `Kind::Native` 并排除 `目`/`日`/`口`/`田`/`且`/`具`/`直`/`真`/`县`/`贝`/`见`/`页`/`甘`/`其`/`身`/`自`/`白`/`百`/`首`/`面`/`由`/`甲`/`申`/`四`/`皿`/`车`/`虫`/`石`/`王`/`丰`/`土`/`干`/`平`/`井`/`开`/`门`/`间`/`问`/`同`/`周`/`用`/`月`/`丹`/`册`/`肉`/`内`/`再`/`而`/`西`/`亚`/`工`/`木`/`林`/`禾`/`社`/`礼`/`祥`/`初`/`补`/`衫`/`非`/`冉`/`串`）与 `Rule 0a-19`（`矢` / `矢字旁` 规范笔顺 `左上短撇 -> 上短横 -> 下横 -> 中撇 -> 右下捺/点`：在 `ch >= 0.65 × cw`、`5..=6` 批次子格下兼容完整交叉 `shi_intact` 与交点转折拆裂 `shi_xsplit`（`中撇上段+右下捺/点` 与 `中撇下段`）双拓扑及邻近微碎笔回插，以 `sp.top <= 0.06`、`ub.top >= sp.top + 0.08` 与其余笔划均低于 `sp.top` 严防 `失`/`牛`/`生`/`朱`/`天` 误判，覆盖 `seed=42` 变动字 `矢`/`知`/`短`（`64px`）与 `矢`/`知`（`80px`）及 `seed=7` `21` 处命中子格（含 `短`/`矮`/`痴`/`侯`/`矣`/`嫉`/`矫`/`矩`/`疾`），严格跳过 `Kind::Native` 并排除 `失`/`跌`/`铁`/`秩`/`迭`/`夫`/`天`/`大`/`犬`/`太`/`牛`/`物`/`特`/`牧`/`生`/`午`/`朱`/`禾`/`和`/`科`/`木`/`林`/`千`/`升`/`手`/`毛`/`气`/`钅`/`针`/`铜`/`银`/`先`/`选`/`洗`/`告`/`无`/`央`/`车`/`轮`/`石`/`破`/`社`/`礼`/`视`/`祥`/`初`/`补`/`衫`/`耳`/`取`/`聪`/`目`/`日`/`口`/`田`/`且`/`甘`/`其`/`白`/`百`/`王`/`丰`/`土`/`干`/`平`/`井`/`开`）、置前的 `Rule 3a` 宽顶盖/底横包夹（吸纳居中 `0.32..=0.66 × cw` 的 `亠` 点、拒绝穿心顶盖与越界底横并仅放行无点双全高竖干粘连横如 `林 80px`）与 `Rule 3b` 递归上下分层/品字三角堆叠/`亠` 居中点横头（兼容楷书扛肩横 `ov_y <= 0.11 × ch` 与拆分上横跨度，附 `has_lr_cleft` 四象限防腰斩守卫，覆盖 `品`/`晶`/`森`/`众`/`想`/`立`/`主`/`京`/`高` 并保护 `求`/`戈`/`犬`/`发` 右上点不被误提），且规范空程余量仅对含 `Kind::Centerline` 的结构元生效并按规范行高 `canonical_rh` 计步），字元内对相交横竖施以交叉惩罚以遵循「先横后竖」，消除旧版 `9 mm` 硬网格腰斩跨线汉字导致的横页往返跳笔。
- **单线 SVG 1.1 字体直出（Hershey / EMS）**：上传、放入个人字体目录（桌面/MCP `LocalFonts` 自动递归扫描 `.svg` 单线字体并忽略普通图形 SVG）、放入服务端/移动端/MCP `font_dir`（`/api/fonts_info`、桥接 `fonts` 与 MCP `Engine` 统一枚举并按 `PrimaryFont` 缓存，同时保留非 `.svg` 字体为默认缺省字体），或通过 MCP `tune_handwriting(font_path=...)` 传入 SVG 1.1 `<font>` 单线字体时，直接将字形矢量折线归一化并写入 `NativeInk`（100% 原生笔路、跳过 Guo–Hall 骨架化，即使在 `2.2 mm` 小字号或作业笔记模式也不会被重采样丢笔）；Flutter 工作台支持直接选择 `.svg` 单线字体并跳过二进制 `FontLoader` 预览解析（PDF 预览回退霞鹜文楷，不抛 `FormatException`）；REST 服务与移动端桥接亦支持在 `plotter_calibration=true` 时省略 `text` 直出标定样张；`FontBook::new` 对单线主字库固定将 `Handlee` 置于 `fonts[0]`（避免挂载中文 `--fallback-font` 时改变纯拉丁/数学度量），且 `MathPen::sample_book` 直接从 SVG 矢量折线采样 `x` 高、数学轴、小写高度、大写高度与中段倾角（夹紧 `±0.22`）；解析 SVG 1.1 `id`/`font-family`、`glyph-name`、`<hkern u1/g1 u2/g2 k="..."/>` 字偶距与 `2..=4` 字符连字 `<glyph unicode="fi">`（`Standard` / `Homework` / `latin_flow` 下非数学正文贪婪最长匹配原生直出，`fine_edit`/等宽/方格/数学公式下自动关闭连字以保 1:1 映射与变量语义）；启用单线主字库时，独立 `MathPen` 数学符号（如 `+`、`=`、`α`、`∈`、`ℝ`、`∑`、`≤`、`∞`）、全套 59 个希腊字母及变体（优先尊重 `.svg` 自定义希腊字形，`ΑΒΕΖΗΙΚΜΝΟΡΤΧο` 14 个同形字母优先复用 `.svg` 原生拉丁轮廓并避免触发不必要回退加载，其余含 `µ`/`μ`/`κ`/`ϰ` 在 `Neat`/`Loose` 下均走 `MathPen` 而非辅助 `Handlee` 或回退 TTF 轮廓）、裸定界符 `()` `[]` `{}` `|` `\` `∣` 与扩展定界符 `〈〉` `⟦⟧` `⟬⟭` `⦇⦈` `⦉⦊`（先尊重 `.svg` 自定义字形，缺失时以二次微弧单线直出而不回退 `Handlee` 轮廓）、常见 NFC 预组合重音拉丁/拼音字母（如 `Café`/`naïve`/`über`/`señor`/`nǚ`，`i` 自动去点）以及极简字体缺失的基础标点（`.` `,` `:` `;` `-` `_` `/` `'` `"` `!` `?`）均保持 100% `Kind::Native`（TTF/OTF 字体路径不变）；`latin_flow > 0` 会对单线折线做确定性细分与温和正向形变并施加词内基线微起伏（不对 `rigid` 单元写入栅格 `MotionMap`）；单线字符布局改用 `keep_single_line_bearings` 保留 SVG `horiz-adv-x` 与左右字距（补偿负 `left` 并保留右最小留白），同时仅对单线主字库下的文本单元收紧 `word_spacing_sigma` / `perturb_x_sigma` / `perturb_theta_sigma` 并确保步进不低于墨宽余量，杜绝 `1`/`i`/`l`/`ï`/`!`/`:` 等窄字形相互碰撞；开放多采样点原生笔画的 `.plotter.json` 压感已升级为弧长连续 C1 Hermite 入笔/收笔曲线；未覆盖的中文仍自动回退到 Panache 内置 TTF。

### 自制写字机接入示例（`diy_plotter_kit`）

在仓库根目录运行下面的命令，可一次性生成一张包含中文、LaTeX 分式/根式、伏安法电路图与手绘表格的 A5 作业页的整套离线交付物（`homework.png`、`homework.wsproj`、`homework-p1.svg`、`homework.plotter.json`、`homework-p1-z.gcode`、`homework-p1-servo.gcode`、`homework-p1.hpgl`），并打印笔路统计与 CoreXY / SCARA 映射提示：

```sh
cargo run --locked -p handwriting-core --example diy_plotter_kit -- target/diy-demo
```

运行下面的命令可生成纯矢量四分区离线硬件标定样张（`calibration.wsproj`、`calibration.svg`、`calibration.plotter.json`、`calibration-z.gcode`、`calibration.hpgl`），涵盖对角基准点 `A/B` 与正交毫米标尺、笔宽重叠量规（`0.15–0.50 mm`）、抬落笔与 `dot_dwell_ms` 短点阶梯（`4.0–0.05 mm`）以及 11 点逆时针圆/尖角/三笔「口」回差检测块，并保证四块纵向包围盒互不重叠；同一标定页也已通过引擎参数 `plotter_calibration=true`、MCP `export_writerstudio(calibration=true, calibration_height_mm=...)` 及 Flutter 工作台「硬件标定 → 载入标定样张」打通五格式直出（工作台 `toGcode`/`toHpgl` 同步支持 `mergeGapMm`）：

```sh
cargo run --locked -p handwriting-core --example plotter_calibration_sheet -- target/cal-demo 148 210 0.35
```

### 无头 UNIX 管道命令行前端（`panache-plot`）

需要把 Panache 直接嵌入 Python / Node 脚本、`vpype` 管线或自动化流程而不启动 GUI / HTTP 守护进程时，可运行零额外依赖的 `panache-plot` 二进制（默认从 `stdin` 读取 Markdown/LaTeX、向 `stdout` 输出无杂讯结果，`--stats` 仅写入 `stderr`）：

```sh
cargo build --locked -p handwriting-core --bin panache-plot
# 免字体直出四分区硬件标定页 G-code
./target/debug/panache-plot --calibration --format gcode -o cal.gcode
# stdin -> stdout 管道：SVG 1.1 单线主字库 + 中文回退 -> 分层 SVG / 舵机 G-code
printf '实验公式：$E = mc^2$\n' | ./target/debug/panache-plot \
  --font path/to/EMS.svg --fallback-font assets/font_assets/霞鹜文楷.ttf \
  --format svg --svg-grouping by-kind > out.svg
./target/debug/panache-plot --help
```

支持 `--format json|gcode|frame-gcode|frame-pause-gcode|hpgl|frame-hpgl|svg|dxf|wsproj|html`（`dxf` 生成零依赖严格 AutoCAD DXF R12 `AC1009` 1:1 mm ASCII，含 `$INSUNITS=4`/`$MEASUREMENT=1`、无 `100`/`5` 组码、无 `-0.0000`、`PEN_<k>_<HEX>` 分层映射标准 ACI `1..=255`，配合 `--dxf-guides` 在 `0_GUIDE` ACI `8` 层附加纸框与横线，兼容 `--origin`/`--offset-mm`/`--angle-deg`/`--two-point-align`/`--bed-mm`/`--max-segment-mm`/`--stroke-range` 与 `--out-dir --pen-layers`，配套零依赖离线预检脚本 `examples/plotter/plotter_dxf_preflight.py`（支持 `--bed-mm`、`--require-r12`、`--require-mm-units`、`--include-guide-layer`、`--allow-negative`、`--strict` 与 `--format summary|json`，默认跳过 `0_GUIDE` 并拦截 `E_BINARY_DXF`、`E_ODD_PAIR_STREAM`、`E_MISSING_EOF`、`E_UNCLOSED_POLYLINE`、`E_R12_VIOLATION`、`E_UNCONVERTED_TEXT`、`E_NON_MM_UNITS`、`E_INVALID_ACI`、`E_BED_BOUNDS` 与 `E_INVALID_COORD`）；`html` 生成零外部依赖、严格离线 CSP 的单文件 HTML5 Canvas 笔路回放与 `--stroke-range <K>..` 断点续写定位器，支持多页切换、`0.25x..16x` 播放/逐笔定位、`pause-on-color` 分色预演、空走虚线/落笔序号/笔压/横线参考/`bed_mm` 超界预警与分笔显隐，支持 `--profile` 继承速度/床尺寸/分色默认、`--all-pages`、`--stroke-range` 与 `--out-dir` 导出 `book.preview.html`，拒绝 `--pen-layers`）、`-V`/`--version`、`--list-papers`、`--list-profiles`（默认表格，配合 `-f json` 输出结构化 JSON）、`--profile <preset>`（内置 7 款机型 `writerstudio-z`、`eleksdraw-servo`、`idraw-grbl`、`corexy-marlin`、`klipper-pen`、`axidraw-svg` 与横置 `297×215 mm` 行程的 `hp7475a`；大小写及 `-`/`_` 自动归一化，显式参数无论前后顺序始终优先，可用 `--no-pause-on-color` 关闭预设默认换笔暂停，跨模式或切换不同 `--servo-dialect` 覆盖不会注入不兼容参数，启用时 `--inspect` 与 `manifest.json` 自动附带规范化 `profile` 字段）、`--paper <preset>`（如 `a4`、`a5`、`a5-landscape`、`letter`，显式宽高优先）、`--font-size-mm`/`--line-spacing-mm`/`--margin-mm`/`--first-line-y-mm`（物理毫米级横格纸对齐排版：自适应高分辨率精确长宽比画布；仅 `--first-line-y-mm` 自动启用 `--ruled` 并覆盖上边距为 首行−行距对齐 `ruling_y_mm[0]`）、`--grid`/`--grid-cell-mm <2..=50>`/`--first-line-indent`（物理正方形方格稿纸等距排版与段首空两格：默认格距 `8 mm`，锁定字号=行距=列距且默认切换为 `standard` 样式与 `word_spacing=0`，拒绝冲突的 `--font-size*`/`--line-spacing*`；在 `.plotter.json` 输出 `guide.style="grid"` 与可选 `ruling_x_mm`，在 SVG `%0-guide`、DXF `0_GUIDE` 与 HTML 预览绘制收口网格并在 `--inspect` 输出 `column_count`/`cell_count`，同时保持 `.wsproj` 的 `guide.style="lines"` 兼容 WriterStudio）、`--stroke-range <START..[END]>`（单页 1-based 闭区间笔画切片与断点续写，支持 `START..`、`START..END`、`START..=END`、`..END`、`..=END`；不可与 `--all-pages`/`--out-dir` 联用，保留刚体对齐变换、非按色重排模式的块边界、`PauseOnColor` 顺序与 HP-GL 全页 `SP1..SP8` 笔槽编号；`color_grouped` 多色或含退化笔画时会合并为单块，G-code `--pause-on-color`/分层 SVG/`.plotter.json` 按切片内首次出现顺序从 `1` 编号笔号但保留原颜色；G-code 追加 `; Stroke range:` 注释，`--stats` 输出 `stroke_range=`）、`--inspect`（输出不含顶点的轻量 JSON 预检摘要，含页数、笔色、行程、包围盒、横线参考 `ruling_mm`、切片信息 `stroke_range`、耗时与标定靶标）、`--ink-color` 与正文/公式 `\textcolor{<color>}{<body>}` 多笔着色、`--origin bottom-left|top-left`、`--offset-mm dx,dy`、`--angle-deg deg`、`--two-point-align pax,pay,pbx,pby,max,may,mbx,mby`、`--raw`（跳过 Markdown/LaTeX 预处理并按引擎内部标记直传）、`--hand-drawn-tables`、`--max-segment-mm`、`--lift z|servo`、`--pen-up`、`--pen-down`（舵机模式支持反向连杆 `pen_up > pen_down`）、`--z-feed`、`--z-pressure-mm`、`--taper-mm`、`--servo-dialect`、`--servo-dwell-ms`、`--servo-pin`、`--draw-feed`、`--travel-feed`、`--accel`、`--no-corner-slowdown`、`--merge-gap-mm`、`--dot-dwell-ms`、`--dot-dab`（将 `<= clamp(max(0.45 × pen_mm, 1.45 × scale_mm), 0.06, 0.32)` mm 的开放极短点画展开为 `28°` 倾角、`11 点钟` 逆时针 `405°` 的 7 顶点微椭圆滚珠润墨轨迹，跨全部五类格式生效且不可用于标定页）、`--pause-on-color`、`--bed-mm W,H`、`--velocity-cm-s`、`--no-pen-carousel` 以及 `--out-dir --pen-layers`（按笔色拆分为独立单笔文件并在 `manifest.json` 记录 `pen_files`）等参数；`--calibration --stats` 会按 `--origin` 同步在 `stderr` 打印 `fiducial_a_mm`/`fiducial_b_mm` 十字靶标坐标，便于无缝接入 `--two-point-align` 两点斜纸对齐与旋转空走框定。默认自动预处理常用 Markdown/LaTeX（`$...$`/`$$...$$`、上下标、`\frac`、`\sqrt`、`\binom`、`\boxed`、`\cancel`、`\textcolor`、`\mathbb`/`\mathcal`/`\mathfrak`、矩阵/`cases`、`tikzcd` 交换图与显式坐标 `tikzpicture` 状态图（纯文本节点支持 `\_`/`\%`/`\&`/`\#`/`\$`/`\{`/`\}`/`\*` 转义标点；暂不支持的 TikZ 写法及 `circuitikz` 原样保留）、正文与 `\text*`/`\mbox`/`\hbox` 盒子的 LaTeX/Markdown 转义标点（`\_`/`\%`/`\&`/`\#`/`\$`/`\{`/`\}`/`\*` 与 `\textunderscore`/`\textbackslash`/`\textasciitilde`/`\textasciicircum`，保留代码与 `\\` 路径原样）与 GFM 管道表格）并按需挂载随包数学字母子集；`-i` 传入 `.docx`/`.pdf` 时直接离线提取正文与 OMML 公式。全程离线运行，不连接任何串口或 USB 硬件。

### 交给 WriterStudio 前

先保存 WriterStudio 中正在做的工作。在「机器控制 → 参数 → 读取」中确认选择「使用上次使用的参数」，再通过「文件 → 打开」选择工程。Panache 不携带设备参数。WriterStudio 0.4.5 选择从文件读取参数时，可能把设备配置和写字起点换成默认值。检查时保持设备断开。

1. 在「机器控制 → 控制 → 起点校准」检查「写字起点」。沿用旧参数也会保留旧起点。普通手动标记会把每页**有墨迹的区域**移到标记处，两页内容高度不同时，整页留白可能相对错位。旧标记不再适用时，先记录原设置，用「移除手动标记点」清掉它，再按当前纸张和机型重新标定。
2. 逐页核对纸张、轴向、原点、抬笔高度和可达行程。以 210 mm 高的页面为例，工程点 `(10, 190)` 按默认方向对应 `(10, 20)` mm。若沿用旧标记，位置还会偏移。版面检查只看页面几何，不能证明机器一定够得着。
3. 在「参数 → 书写」中先将「笔画抽稀」设为 0。用「生成预览」检查标点、闭环和交点，再检查实际输出坐标。若相邻短线粘在一起，可以在导出 G-code 时取消「优化书写笔序（缩短空程）」做离线比较。该开关只影响这次文件导出。
4. 保留从 Panache 导出的原件。WriterStudio 另存工程时可能加入本机参数、起点和字体路径，也可能移除 Panache 的来源标记。分享副本前检查内容。确认设置后先用一张废纸试写。

默认深色线模拟笔尖落在纸上的痕迹，橙色线只显示抬笔移动。空程不含从机器原点到第一笔的定位和最后回程。WriterStudio 可能合并端点、改变顺序，试写前还要在其预览中逐页确认。多页工程需要按自己的机型安排换纸。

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

单页文件保存 `doc.page` 和 `doc.objects`，多页文件保存 `doc.pages`。每个对象都使用绝对毫米坐标和单位变换。顶层 `metadata.panache` 记录选择的笔宽、补偿方式、源页码、每页路径数与落笔距离，供客户端查看。外部编辑器调整笔路或另存后，这些信息可能失效或丢失。

在 Panache 生成的工程里，`metadata.panache.pages[i].stroke_kinds` 按**最终排列顺序**给每一笔一个字母。`N` 代表原生线条，`C` 代表从墨迹估算的中心线，`E` 代表为粗笔画追加的走线。例如 `NCE` 表示先走一笔原生线条，再走一笔中心线和一笔补线。这个标记只给预览使用，不改变 WriterStudio 对象、坐标或颜色。早期工程没有这项信息，仍可按普通墨色查看。

文档生成接口使用 `writerstudio` JSON 选项。纸宽必填，页码从 1 开始，省略页码表示整稿。每页最多 25,000 条笔路、500,000 个点。整稿最多 200 页、60,000 条笔路、800,000 个点和 24 MiB，也受当前平台限制。指定空白页、超出范围或取消操作时不交付残缺工程。大稿可只选一页，或关闭补偿后重试。

### 用 WriterStudio 离线核对导出结果

这一步供开发者和希望比对笔路的用户选用。Panache 日常导出不依赖 Python。准备 Python 3.10 以上、`fontTools>=4.40` 和可信的 [WriterStudio 0.4.5 源码](https://github.com/ZhengXieGang/WriterStudio/tree/ee21135c0331f4e16e9bae692ef7800e0b74e5f7)。使用上面生成的样稿，在 Panache 根目录运行以下命令，把 `/path/to/WriterStudio` 换成包含 `writerstudio/` 的源码根目录。

```sh
PYTHONPATH=/path/to/WriterStudio python3 -B scripts/check-writerstudio.py \
  target/plotter-demo/both.wsproj --selected target/plotter-demo/second.wsproj
```

- 只检查一份工程时省略 `--selected`。跨节导出时，单页记录的是节内页码。如果第 2 节第 1 页对应整稿第 3 页，加上 `--book-page 3` 指明对应关系。
- 只用自己生成的 Panache 静态工程。检查器限制文件大小和字段，拒绝参考图、动态对象、机器配置等内容。仅凭结构无法证明来源。
- 脚本在临时目录里用 WriterStudio 打开、另存并重载副本。先关闭优化及斜抬落笔，逐点核对从左下到左上的换算。再用默认设置回放，核对落笔次数、长度和边界。指定单页后还会比对整稿对应页的笔画和默认输出。失败时退出码非零。
- 输出的「工程」是源笔画数，「默认回放」是处理相近端点后的落笔次数。指令只在内存里生成和解析，不写入原件所在目录，不连接设备。实物笔宽和可达范围还要单独核实。

同一环境下运行 `PYTHONPATH=/path/to/WriterStudio python3 -B scripts/tests/test_writerstudio.py` 可检查页码、坐标和异常输入处理。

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
    B --> D[普通字体和剩余墨迹]
    B --> J[实心电路接点]
    J --> K[按实物笔宽走相连同心圈]
    K --> G
    C --> E[保留走线、转折和共享交点]
    D --> F[提取中心线和可选补线]
    E --> G[统一到纸面毫米坐标]
    F --> G
    G --> H[安排笔序并写入工程]
```

- 两层使用同一次排版。原生笔路跟随缩放、旋转和移字，不再栅格化描一遍，也不额外补粗。文字即使压在图线上，也能单独保留。
- 电路里，普通交叉和带实心点的相交含义不同。混合模式保留接点的中心和两条半径，根据实测笔宽从中心向外画相连的圈。关闭字迹补偿仍会填实接点。同一电路中相邻支路都标了同一个端子时，实心点或空心圈只画一次。只取中心线时可能丢失实心点。
- 空心端子会先裁掉圆里的导线，再把线头固定在圆周上。笔尖沿手绘圆弧转弯，减少逐个像素走出台阶的情况。与空心端口相交的实心区域仍按实际裁切后的墨迹处理。
- 手写数学符号在屏幕上需要密集采样来平滑边缘。导出时只去掉同一直线上、方向相同且没有其他笔路经过的辅助点。原始控制点、转折、闭环和表格路径保留。这样可以减少无效坐标，不会把手绘线拉成直尺线。
- 遇到局部扭曲、擦除、裁切或不支持的旧版布局，受影响的字形用完整墨迹提取中心线。隐藏的内容不会凭空重现。选择 `centerline` 可让整页都走这条路径。透明 PNG 只剩像素，也只能用中心线。
- 单独调淡一个字或一根线时，会按微调参数帮助识别仍然可见的局部墨迹。完全透明的部分不会落笔。渐隐、扭曲和裁切后的区域按画面识别，过淡的尾部可能缩短。实体笔不能还原每一个深浅层次。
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

先用 `preview_handwriting` 确认稿件和版本，再调用 `export_writerstudio`。例如将第 4 版整份稿件放到 148 mm 宽的纸上，保留原生笔路，用 0.35 mm 的笔轻补较粗的字。将 `draft_id` 替换成实际稿件编号。

```json
{"draft_id":"your-draft-id","revision":4,"width_mm":148,"all_pages":true,"mode":"hybrid","pen_mm":0.35,"compensation":"light","include_file":true}
```

- 只取第 2 节时加上 `"section":2`。只取该节第 2 页时去掉 `all_pages`，传入 `"section":2,"page":2`。两种选择不能同时使用。省略范围仍取第 1 节第 1 页。
- `source_pages` 按成品顺序列出来源。若第 1 节有 1 页、第 2 节有 2 页，整稿第 3 页对应原稿第 2 节第 2 页。在 WriterStudio 接口里选页时从 0 开始计数，这一页的 `page_index` 是 2。只导出这一页后，索引变为 0。
- 每次导出只读同一个版本。省略版本时取调用开始时的最新版。保留原稿分页和逐字调整，仅本次隐藏底纸。透视照片请先换成平面稿。不会写入新版本，也不计作印刷稿复查。
- 回执给出本地 `path`、纸宽和纸高、总页数 `pages`、路径数 `strokes`、原生条数、补线条数和落笔总长 `pen_down_mm`。长度为 WriterStudio 优化之前的估算，不含空程。开启 `include_file` 后，支持附件的客户端还可收到 512 KiB 以内的工程。过大时仍可在服务所在机器上取完整文件。

更多参数和测试命令见 [MCP 工具说明](../crates/panache-mcp/README.md#导出-writerstudio-工程)。

### 在 WriterStudio 里取回预览

若两端都已配置 MCP，可由同一客户端依次调用两个服务。两端在同一台电脑上时，用 Panache 返回的本地绝对路径。在不同电脑上时，先传递工程，再使用目标电脑上的路径。请勿直接传入远端服务返回的文件路径。

1. **先保存 WriterStudio 正在编辑的文档**，确认已断开设备，核对参数读取和起点。上游 0.4.5 的 [`open_project`](https://github.com/ZhengXieGang/WriterStudio/blob/ee21135c0331f4e16e9bae692ef7800e0b74e5f7/writerstudio/ai/tools.py#L1450) 会直接替换当前文档。若有多个窗口或不能确认目标服务，先在目标窗口手动「文件 → 打开」，跳过下面的打开调用。
2. 确认目标服务和文档可以替换后，调用 `open_project`，传入 `{"path":"/本机绝对路径/实验记录.wsproj"}`。用 `list_pages` 对照 `source_pages`、页数和纸张尺寸。
3. 对每一页调用 `switch_page`，参数从 `{"page_index":0}` 开始。再用 `check_layout` 核对边界，用 `render_preview` 请求 `{"width_px":1110,"include_references":false}`，逐页查看返回的 PNG。
4. 一页可以有多个静态对象。版面检查只能发现对象之间的重叠，仍需在预览中检查同一块内的文字与表格。WriterStudio 0.4.5 的 [MCP 回图](https://github.com/ZhengXieGang/WriterStudio/blob/ee21135c0331f4e16e9bae692ef7800e0b74e5f7/writerstudio/ai/tools.py#L2153) 使用 0.35 mm 线宽。要预估其他笔尖的效果，请看 Panache 的写字机预览。需要改字或调整位置时，回到 Panache 修改原稿，按新版本重新导出。

两端只交换静态工程，Panache 不会主动查找 WriterStudio 窗口或替换其中的文档。开发者可用[隔离的双端检查](../crates/panache-mcp/README.md#用两个-mcp-服务验证工程交接)复查整个过程。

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

[导出模块](../crates/handwriting-core/src/writerstudio.rs) 通常以本页最大不透明度（Alpha）的三分之一作为识别门槛。整体笔画调细时，渲染器仍会给细线保留一部分墨量。直接从稿件导出时，以这部分墨量限制门槛，避免同页深色接点让整行细字消失。

插图可以保留自己的颜色和不透明度。若同页的正文更淡，导出器会按笔色的不透明度和整页墨色估算正文能达到的深度。如果在「笔迹」里单独调细了中文、英文或数字，导出时还会考虑字形与整页两次调细后保留的墨量。每页只参考该页实际排入的文字。只在可能漏写的墨块上降低门槛。局部调淡某个字时，恢复中心线用的墨量也受该字原来能达到的深度限制，避免把淡字当作需要多走一遍的粗笔画。

水平、垂直或对角相邻的候选像素视为同一块。如果常规门槛会丢掉这块墨迹三分之一以上的像素，而且丢失的部分超出深色笔画周围一像素的边缘，才使用较低门槛。完全透明的地方始终不写，粗细补偿仍使用原始墨量。相连的深浅笔画可能互相影响，建议放大检查小数点和细笔。透明 PNG 没有笔画粗细参数，仍用整页门槛。

如果在透明原稿里已经能看到断笔，中心线也会断开。单独调细英文或数字时，一个字可能分成几块深色墨迹。新稿让同一个字的这些部分围绕共同的中心移动和旋转，仍保留各笔的浓淡和不同字之间的变化。这一步也影响常规预览和图片导出。重开带有匹配微调记录的旧稿会沿用原来的旋转中心，避免已移动的文字错位。

用 Guo–Hall 细化提取骨架，沿相连像素追踪，在交叉处优先直行。不会跨空隙接笔。孤立墨点用像素内部的短笔画保留。分段平滑和简化保留分支接点，减少发给控制器的短线。

毫米坐标来自像素中心。Panache 左上角向下的纵坐标转换为 WriterStudio 左下角向上的纵坐标。分页、字体和纸张效果均在这一步之前由 Panache 处理。输出直接使用 [WriterStudio v1 工程格式](https://github.com/ZhengXieGang/WriterStudio/blob/ee21135c0331f4e16e9bae692ef7800e0b74e5f7/writerstudio/project.py)，无外部文件引用。普通字体的路径来自最终墨迹。若要保留书写者真实笔顺，需要像 [#139](https://github.com/SXP-Simon/Panache/pull/139) 那样在输入时就记录笔路。

运行 `cargo test --locked -p handwriting-core --test writerstudio` 检查坐标、断笔、交叉、闭环和异常输入。跨软件验证使用 WriterStudio 0.4.5 的 `load_project`、`collect_strokes` 和 `generate_from_document`，仅在内存中生成指令。对比图应注明模拟笔宽，并区分工程笔画和优化后的机器路径。
