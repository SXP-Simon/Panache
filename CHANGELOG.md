# Panache 更新记录

## 未发布

- 重绘了预览空白页的插画。鸢尾花随主题变色，羽毛笔在深色模式下也保持白色。
- 新增「写字机」导出。可以把一页或整篇手稿保存为 WriterStudio 工程，也可以把当前页导出为原尺寸单线 SVG，插入已有工程。
- 写字机导出新增「更多格式」菜单，支持直导本页离线 GRBL 1.1 / grblHAL / Marlin / Klipper G-code（Z 轴抬笔 / `GrblM3`·`LaserM3M5`·`MarlinM280`·`KlipperSetServo`·`GrblHalM68` 五种舵机/即时模拟输出方言、自定义停靠/换笔坐标 `park_mm`、随旋转/两点对齐同步偏转的空走框定 `frame` / `frame_then_pause`、准确反映框定与 `merge_gap_mm` 的 `; Travel:` 统计、斜纸两点刚体对齐、工作台 `bed_mm` 越界前检、多色 `M0` / Klipper `PAUSE` 换笔暂停、短点驻留 `dot_dwell_ms`、微间隙接笔 `merge_gap_mm`、可选进度与断点续写标记 `progress`（`off`/`comments`/`m73`/`lcd`，默认 `off` 逐字节不变，拒绝 `mode: "frame"`，`m73`/`lcd` 勿发给原版 8 位 GRBL 1.1）、耗时预估与转角减速）、经典 HP-GL `.hpgl`（`40` 整数单位/mm、可选笔速 `VS`、可选笔压 `FS1..FS8`、自定义停靠坐标 `park_mm`、无落笔旋转空走框定 `frame_only` / `frame-hpgl`、`SP1..SP8` 笔轮映射、微间隙 `PD` 接笔、刚体平移/旋转/两点斜纸对齐与床尺寸预检）和开放的 `panache-plotter` v1 轨迹 JSON（左上原点毫米坐标、参考横线、分块及墨迹包围盒、笔色表、可选 SCARA 等弧长细分与引擎侧局部压感采样），并配套正式 JSON Schema（`docs/schemas/panache-plotter.v1.schema.json`，Draft 2020-12）、零依赖离线 Python 运动学参考套件（`examples/plotter/plotter_json_to_kinematics.py`，支持 CoreXY `A/B` 步进脉冲、2 连杆串联 SCARA 逆解/正解自检、V 型悬挂 Polargraph 绳长/静力张力比与弦垂误差解算，以及对称五连杆并联 SCARA 逆解/正解、传动角与 Type-2 奇异/翻转拦截，输出 `summary`/`csv`/`jsonl`）、零依赖离线轨迹/工程预检器（`examples/plotter/plotter_json_preflight.py`，双模式校验 `.plotter.json` v1 键白名单、`stats` 与压感/笔色一致性，以及 `.wsproj` v1 白名单、`E_WSPROJ_SCHEMA_LEAK` / `E_WSPROJ_PRIVACY_LEAK` 与 Top-N `--stroke-range <K>..` 空程热点）与零依赖离线 G-code 安全预检器（`examples/plotter/plotter_gcode_preflight.py`，模态模拟 Z 轴与全部 5 种舵机/模拟输出方言含反向连杆，拦截落笔空移 `E_DRAG_RAPID`、未设进给 `E_NO_FEEDRATE`、英制 `E_NON_METRIC`、越界 `E_BED_BOUNDS`、方言冲突/GRBL 80 字符行限 `E_DIALECT_INCOMPAT`、结束未抬笔 `E_END_PEN_DOWN` 与异常数值 `E_BAD_NUMBER`，支持 `--strict` 与 `summary`/`json` 报告）以及零依赖离线 HP-GL 笔轮与行程安全预检器（`examples/plotter/plotter_hpgl_preflight.py`，支持 `--max-pens` 默认 `8` / HP 7475A 用 `6`、`--bed-mm`、`--units-per-mm`、`--allow-negative`、`--strict` 与 `summary`/`json` 报告，安全跳过 `LB...ETX` 标签并拦截 `E_PEN_SWAP_DOWN`、`E_DRAW_WITHOUT_PEN`、`E_INVALID_CAROUSEL_SLOT`、`E_FLOAT_COORD`、`E_ODD_COORD_COUNT`、`E_PARAM_RANGE`、`E_BED_BOUNDS`、`E_END_PEN_DOWN` 与 `W_END_PEN_UNCAPPED`；同时修复 `hpgl.rs` 中途换槽 `SP<n>;` 前缺少显式 `PU;` 抬笔的潜在拖笔隐患）；核心、HTTP 服务、移动端桥接与 MCP 已统一打通五类格式。
- 单线 SVG 导出支持按需选择 AxiDraw / `vpype` 兼容的 Inkscape 分层（按笔色 `by_color`、按笔路来源 `by_kind`、遵循 AxiDraw 图层控制规范的 `axidraw`：含不落笔 `%0-guide` 纸框/横线/墨迹包围盒/四角 L 型套准参考层及多色间 `!pause-pen-*` 自动换笔暂停层，或 `preview`：在 `axidraw` 之上追加同样被 AxiDraw 跳过的不落笔 `%0-travel` 抬笔/换笔虚线层与 `%0-direction` 起笔圆点/中点运笔箭头诊断层），默认仍保持 `Blocks` 分块且既有模式逐字节不变；配套零依赖离线预检器 `examples/plotter/plotter_svg_preflight.py`（阻断 `<!DOCTYPE`/`<!ENTITY` 炸弹与超长数值，校验物理单位、`viewBox` 等比、AxiDraw `%`/`!` 图层、未转曲文本、嵌入位图、隐式填充与床尺寸越界）。
- 写字机支持加载 SVG 1.1 单线字体（Hershey / EMS `<font>`），打通 Flutter 工作台上传（跳过二进制 `FontLoader` 预览解析、PDF 预览回退霞鹜文楷）、桌面/MCP `LocalFonts` 自动扫描（解析 `<font-face font-family>` / `<font id>` 并忽略普通图形 SVG）、REST 服务 / 移动端桥接 / MCP `font_dir` 枚举与 `PrimaryFont` 缓存（保留非 `.svg` 为默认缺省字体，并允许 REST 与桥接在 `plotter_calibration=true` 时省略 `text` 直出标定样张），在核心、HTTP 服务、移动端桥接与 MCP 直出 100% 原生单线笔路，跳过骨架化，并与内置中文字库及手写数学符号自动混排；`MathPen` 直接从 SVG 矢量折线采样字高/数学轴/倾角且固定 `Handlee` 为度量基准（挂载中文回退字库不漂移数学度量），支持 SVG 1.1 `glyph-name`、`<hkern>` 字偶距与非数学正文 `2..=4` 字符连字（如 `fi`/`tt`）原生直出；单线主字库下独立 `MathPen` 数学符号、全套 59 个希腊字母及变体（优先尊重 `.svg` 自定义希腊字形，`ΑΒΕΖΗΙΚΜΝΟΡΤΧο` 14 个同形字母优先复用 `.svg` 原生拉丁轮廓，其余含 `µ`/`μ`/`κ`/`ϰ` 在 `Neat`/`Loose` 均走 `MathPen` 而非辅助 `Handlee` 或回退 TTF 轮廓）、裸定界符 `()` `[]` `{}` `|` `\` `∣` 及扩展定界符 `〈〉` `⟦⟧` `⟬⟭` `⦇⦈` `⦉⦊`（优先尊重 `.svg` 自定义字形，缺失时走微弧单线 `MathPen` 而不回退 `Handlee` 轮廓）、NFC 重音拉丁/拼音字母（`i` 自动去点）与缺失基础标点均保持 `Kind::Native`，支持矢量级 `latin_flow` 自然连写韵律（TTF/OTF 行为不变），保留 SVG `horiz-adv-x` 左右字距并仅对单线文本单元收紧横向/旋转扰动与步进下界（避免窄字形碰撞），并将开放多采样点原生笔画压感升级为弧长连续 C1 Hermite 入收笔曲线。
- 写字机笔路新增追踪后几何去毛刺、内框闭环度-1 端点堆排空（消除 `回`/`画` 1px 向上碎笔）、8 方向对称交点 `branch_cos` 前瞻（拐角保护的 11 步入笔弦、6 步穿透 1 px 孪生四向交点前瞻、候选覆盖下限 `0.70`、T 型停笔拦截——垂直/无前向延续保留活动 `edges` 的八向对穿检查（深度 `3` / 八向差 `3..=5`），`cos < 0.62` 斜入横架改查追踪前 `init_edges`（真实三向交点、深度 `>= 8` / 越过 2 px 交点颈部后 `dot <= -0.90` 以免误拆 `回` 底角顿笔），以及使用 12 步单次过交点前瞻的 `in_dy >= -0.45 -> out_dy <= -0.48`（`ov[1] <= -1.8`、`out_dy - in_dy <= -0.38`）向上突变劫持过滤（仅当剩余路径通过 `decompose_rect_box` 时以惰性 `closes_box_loop` 豁免近闭环方框收边，以保住 `明` 中「日」字左壁并避免 `由` 闭环漏拆）和真实三向交点 `cos < -0.35` 发卡弯止步（豁免 `横撇`），消除 `建`/`方`/`马`/`书`/`承`/`阅`/`病`/`痛` 误并）、横穿见证五重守卫交叉断笔重连（`十`/`王`/`丰`/`井`/`表`；极共线 `dot_tt >= 0.94` 时放宽 `lateral` 至 `(2.2 × scale).max(0.35 × gap)` 仍需横穿见证；另增设面向斜向弯撇 `女字底` 跨 `撇点` 长点断笔的 5 顶点 `\` 见证弦重连通道，合并 `要`/`妥`/`姿`/`耍`/`婆`/`安`/`姜`/`妻`/`娄`/`妄`/`娶`/`婪` 末段反向撇尾并保持 `提` 画不变）、T 型与锐角缩颈交点直行保护、小圆环自适应抽稀、轴对齐「口/囗」类方框（含带楷体顿笔角点及微缺口近闭环四壁框）三笔拆解、楷体连写 `┌`（宽高比放宽至 `>= 0.38`，以两走廊校验覆盖 `厂`/`广`/`疒`/`斤` 等向左撇出的 `竖撇` 左上框）、不对称右腿与内收钩尖 `冂`（`眼`/`艮`/`房`/`周`/`内`）、右开口四壁 C 框（`追`）与成对四壁框 `└` 规范化拆分（保持 `匚`/`凵` 单笔竖折完整）、倾斜竖画（`|dx/dy| <= 0.45`，交点悬挂单端陡撇 `<= 0.62`）/交点捺画/横折/竖折/竖钩（含 `母`/`阅` 类右鼓弯钩底端起笔逆向）矫正，矫正右→左的扛肩横与水平交点封口横（`绝` 类 `ady <= 0.08 × adx`）、提画与顺时针闭环方向（保留单调收锋的平撇与提画），在混合模式将错字划消线保留为原生单线，将粗细补偿副笔紧随主笔成组并保持单色稿 `ink_depth_sigma` 墨色归并，并用端点桶精确 `0.205 mm` 欧氏门控 `groups()`、带同列约束与碎片高度检查的 `2.45 × unit_h` 防腰斩自适应行带、`0.14 × rh` 宽部首间隙合字守卫（`cell_w >= 0.18 × rh` 且 `comb_w <= 1.18 × rh`，辅以带右框/顶左点/内芯/无双左壁校验的 `门` 窄左壁前瞻合字，排除 `11`/`1问`/`川川`）与递归部首层级（递归深度上限提至 `6`；前置上三包围 `冂`/`门` 先外框后内芯（`同`/`周`/`冈`/`网`/`用`/`内`/`肉`/`向`/`问`/`间`/`闻`/`阅`/`闭`/`闲`）、左上包围 `广`/`厂`/`疒`/`尸`/`户`（按 `丶 -> 一 -> 横折 -> 尸右短竖 -> 尸封横 -> 丿 -> 疒左翼 -> 内芯` 规范输出）、双侧字头 `艹`/`⺮`（`一 -> 左丨 -> 右丿 -> 下部`、`左⺮ -> 右⺮ -> 下部`，附 `no_wide_bend` 与忽略 `Kind::Extra` 的 `is_fused_half` 排除 `能` 右上 `匕` 宽折弯笔，阻止 `箱`/`篮`/`筷`/`答`/`笑`/`药` 被左右拆分劈裂）与右上 `气字头`（`Rule 0g`，先 `丿 -> 上横 -> 内部短横架 -> 横斜钩 ⺄` 再内芯，兼容断角 `⺄` 并覆盖 `气`/`氧`/`氢`/`氮`/`氛`/`氯`/`氦`/`氖`/`氩`）及屋盖包围 `Rule 0h`（`雨字头` 复合字按 `上横 -> 左垂点 -> 横钩 -> [右短钩] -> 中竖 -> 左点 -> 右点 -> 下部内芯` 覆盖 `雪`/`雷`/`雾`/`需`/`霜`/`露`/`震`/`霞`；`宀`/`冖`/`穴` 按 `[顶中点] -> 左垂点 -> 横钩 -> [右短钩] -> [穴字头八字撇捺] -> 下部内芯` 覆盖 `宝`/`家`/`安`/`定`/`字`/`宇`/`宙`/`写`/`军`/`冠`/`空`/`究`）及 `弋`/`戈`/`氐` 斜钩 `Rule 0i`（按 `[左/上部构件] -> 斜钩 -> [右穿斜撇] -> [末点]` 覆盖 `弋`/`式`/`武`/`贰`/`戈`/`戊`/`戌`/`戍`/`成`/`我`/`戒`/`战`/`或`/`栽`/`载`/`找`/`浅`/`线`/`残` 与 `氏`/`纸`/`低`/`底`，并以底谷右偏 `>= 0.86 × cw` 与顶折 `<= 0.22 × cw` 排除 `电`/`屯`/`比`/`北`/`儿`/`毛` 等 `竖弯钩` 及 `凤`/`凡` `横斜钩`）与底部 `皿`/`心` 部首 `Rule 0j`（`Rule 0j-1` 置于 `Rule 0b` 前，以底长横显著右伸 `bar.right >= frame_right + 0.08 × cw` 区分封闭 `囗`/`四`/`日`/`目`/`田`，按 `[上部] -> [角点碎笔] -> 左竖 -> 横折（或上横->右竖） -> 内左竖 -> 内右竖 -> 底长横` 矫正复合 `皿字底` 如 `盒`/`盖`/`盐`/`监`/`盟`/`孟`/`蓝`/`温`——实字独体 `皿` 因在 `groups()` 阶段已融为单批次而保持全局聚合逻辑不变；`Rule 0j-2` 置于 `Rule 0i` 与 `Rule 1` 之间，按 `[上部] -> 左点 -> 卧钩 -> [钩尖] -> [中点] -> [右点]` 覆盖 `心`/`想`/`念`/`怨`/`忠` 并兼容 `CharCell` 拆离左点后的独体 `心` 右子格）及底部 `四点底 灬` `Rule 0k`（置于 `Rule 0j-2` 与 `Rule 1` 之间，支持 3–4 笔组以兼容 `groups()` 内左二点粘连如 `熊 64px`、上部主干融并最左点如 `焦 64px` 及邻近碎笔 `stub_ids`，按 `[上部] -> 四点（含微碎笔）从左到右` 矫正 `点`/`热`/`然`/`照`/`焦`/`熟`/`熊`/`烈`/`燕`/`黑` 并显式排除 `卧钩` 宽底及 `⺗` 中竖钩如 `恭`/`慕`）优先于左右拆分 `Rule 1`（增设双侧上半部约束防止底角短点误拆）、左右结构 `Rule 1` 规范标记及支持多笔组与右部外探 `竖撇`/`斜撇` 的上段左界、排除右上 `横折` 拐角误判平捺扫尾与最优非薄片分界选取，防止 `明`/`朋`/`新`/`好`/`吹`/`唱`/`喝`/`鸭`/`稳`/`秘`/`秒` 等穿插跳笔；中轴对称 `小`/`少` 先中后翼（增加左右翼合计纵跨 `<= 0.78 × ch` 与中干间距 `<= 0.28 × cw` 校验防止 `花` 下部 `化` 误判）、全包围 `囗` 最后封口、三面包围 `凵`/`匚`、右上包围 `勹`（`Rule 2c-1`，先 `丿 -> 𠃌` 再内芯，兼容断角与角点碎笔，覆盖 `句`/`包`/`勺`/`匀`/`勾`/`勿`/`匆`/`旬`/`匍`）与满宽 `𠃌`（`Rule 2c-2`，`司`/`习`，配合 `Rule 0c` `is_u_full` 左下角采样点守卫防止误判为 `凵` 底托）、悬挑 T 钩框 `可`（`Rule 2d`，先 `一 -> 左中口 -> 右竖钩 亅`，覆盖 `可`/`哥`/`何`/`奇`）、`走字底` `先外后内`、`建字底` `廴` `先内后外`（`Rule 2a` `is_bottom_sweep` 要求真实 `平捺` 右下斜度以防平直底横误判为 `辶`）、交叉独体字 `力`/`九` 规范笔序与收笔贯腰横/提字元 `Rule 0a-3`（`女`/`女字旁`/`女字底`：`撇点 ㄑ -> 撇 丿 -> [微碎笔] -> 横/提 一`，支持 `ch >= 0.38 × cw` 扁平子格、1–3 段拆裂 `撇点`、微下拱 `覆仰横` 与拆分贯腰横，覆盖 `女`/`安`/`好`/`姑`/`妥`/`耍`/`妻` 等）与 `Rule 0a-4`（`子`/`子字旁`/`子字底`：`横撇 乛 -> 弯钩 亅 -> [微碎笔] -> 横/提 一`，兼容粘连 `横撇+弯钩` 双笔子格覆盖 `子`/`字`/`好` 右半部，并以右上折角连续性、内横排除与对立上点排除严格拒绝 `于`/`干`/`平`/`草`/`七`/`木`）与 `Rule 0a-5`（`竖弯钩 乚` 末笔笔顺：覆盖整笔 `乚` 与被横/斜撇拆分的双段 `乚`，含窄画布 `儿` 宽间隙 `CharCell` 合字与 `化 64px` 跨竖分断 `撇` 顺笔，将多笔左右合体字让渡 `Rule 1` 递归处理右子格并排除 `尤`/`龙`/`山`/`出`/`凶`/`十`/`土`/`士`/`干`/`于`/`寸`/`才`/`九`/`力`/`弋`/`戈`/`心`/`乙`）与 `Rule 0a-6`（`方`/`方字旁`/`万` `先横折钩后撇` 笔顺：覆盖整笔与断角双段 `横+竖钩`，兼容 `放`/`施` 类内收钩尖并严格排除 `勹`/`夕`/`久`/`欠`/`饣`/`九`/`几`/`凡`）与 `Rule 0a-7`（`长` 与未粘连右旁 `长` 字系如 `张`/`账`/`胀` 规范笔顺 `右上短撇 -> 中横 -> 左竖(+提) -> 右下捺`：`怅` 因 `忄` 与中横物理粘连保持原样，兼容连写 `竖提` 与反向追踪 `提` 画，并以 `ur_pie.bottom <= bar.top + 0.05×ch` 及 `stem.top <= bar.top - 0.22×ch` 排除 `衣`/`表`/`展`/`农`/`旅`/`良`/`食`）及 `Rule 0a-8`（`火`/`火字旁`/`灭` 规范笔顺 `左点 -> [微碎笔] -> 右短撇 -> 中竖撇 -> 右下捺/点`，覆盖 `火`/`灭`/`灯`/`烧`/`炒`/`煤`/`炮`/`烟`/`烦`/`燥`/`灿`/`烤`/`烘` 等未粘连子格：物理粘连的 `竖撇+捺` 保持原样不改全局追踪拓扑，并以宽幅斜扫 `竖撇` `cp0[0] >= cp1[0] + 0.28×cw` 与向下/右下 `左点` `lp1[0] >= lp0[0] - 0.03×cw` 排除 `木`/`禾`/`米`/`水`/`永`/`求`/`衣`/`表`/`少`/`小`/`州`/`心`/`必`/`示`）与 `Rule 0a-9`（`马`/`马字旁` 规范笔顺 `横折 -> 竖折折钩 -> [微碎笔] -> 底横/提`，双分支覆盖分离 `横折 + 竖折折钩` 及粘连 `横折+竖折` 上腔体 + 右下 `折钩`，兼容左右双向追踪的 `底提`，覆盖 `妈`/`驱`/`驰`/`驶`/`骗`/`驯` 等未粘连子格，严格跳过 `Kind::Native` 并以真实右上折角、上腔体弧长与底提高于钩底守卫排除 `鸟`/`乌`/`弓`/`与`/`亏`/`写`/`母`/`包`/`句`）及 `Rule 0a-10`（`斤` 与右旁/包围 `斤` 规范笔顺 `顶平撇 -> 左竖撇 -> [微碎笔] -> 中横 -> 右竖`，兼容右→左与左→右双向追踪的 `顶平撇` 及邻近微碎笔，覆盖 `斩`/`所`/`新`/`祈`/`折`/`听`/`近`/`欣`/`匠`/`斧`/`渐` 等未粘连子格，严格跳过 `Kind::Native` 并以 `right_stem` T 型下挂及直竖守卫排除 `厂`/`广`/`反`/`后`/`盾`/`户`/`尺`/`尸`/`毛`/`手`/`千`/`升`/`牛`/`生`/`失`/`矢`）与 `Rule 0a-11`（`牛` 规范笔顺 `左短撇 -> 上短横 -> 下长横 -> 中竖`、`牜` `牛字旁` 规范笔顺 `左短撇 -> 上短横 -> 竖 -> 提`（三分支覆盖整竖整提、断提尖与断竖整提）及 `生` 规范笔顺 `左短撇 -> 上横 -> 中横 -> 中竖 -> 底长横`，覆盖 `牛`/`件`/`解`/`物`/`特`/`牧`/`牲`/`牺`/`牡`/`胜` 等未粘连子格，严格跳过 `Kind::Native`、校验可选微碎笔邻近核心笔划并排除 `午`/`失`/`矢`/`朱`/`禾`/`木`/`千`/`升`/`手`/`毛`/`丰`/`王`/`土`/`士`/`年`/`开`/`井`/`半`/`平`/`干`/`于`/`寸`/`才`/`告`）及 `Rule 0a-12`（`石` 与 `石字旁` 规范笔顺 `横 -> 撇 -> 口左竖 -> 口横折 (或口上横 -> 口右竖) -> 口底横`，覆盖标准三笔 `口` `K1`、断角四笔 `口` `K2` 及粘连三壁 `コ` 含可选底右延尾 `K3`，覆盖 `石`/`破`/`硅`/`砖`/`硝`/`硬`/`砂`/`确`/`碗`/`碑`/`矿` 等未粘连子格，严格跳过 `Kind::Native`、校验微碎笔邻近核心笔划并排除 `右`/`后`/`布`/`有`/`百`/`白`/`古`/`台`/`叶`/`名`/`吉`/`口`/`日`/`目`/`田`/`厂`/`广`/`压`/`历`/`厅`/`原`/`左`/`在`/`友`）与 `Rule 0a-13`（`虫` 与 `虫字旁` 规范笔顺 `口 -> 中竖 -> 提 -> 点`，将外层 `all_centerline` 子格上限放宽至 `2..=8` 并保留 `Rule 0a-3` 的 `3..=7` 上界，覆盖封闭四壁 `口` `C0`、`口左竖+三壁横折横` `C1`、标准三笔 `口` `C2` 与断角四笔 `口` `C3` 四种拓扑，兼容双向追踪 `提` 与邻近微碎笔，覆盖 `虫`/`虽`/`融`/`蚊`/`蚁`/`蜡`/`触`/`蝇`/`强`/`蚀`/`虾`/`独` 等未粘连子格，严格跳过 `Kind::Native` 并排除 `中`/`串`/`申`/`甲`/`由`/`口`/`日`/`目`/`田`/`土`/`工`/`品`/`吕`/`贵`/`遗`/`车`/`东`/`本`/`果`/`束`/`史`/`吏`/`更`/`里`/`重`）与 `Rule 0a-14`（`贝`/`见`/`页` 字系规范笔顺：抽离 `insert_stub_after_nearest_core` 复用邻近微碎笔回插，覆盖 `贝`（`左竖 -> 横折 (或上横 -> 右竖) -> 撇 -> 点`）、`见`（末笔为 `竖弯钩`）与 `页`（`顶横 -> 短撇 -> 贝体`），兼容可选邻近微碎笔并覆盖 `贝`/`贫`/`见`/`视`/`质`/`货`/`页`/`项`/`顺`/`须`/`顾`/`预`/`领` 等未粘连子格，严格跳过 `Kind::Native` 并排除 `目`/`日`/`口`/`田`/`由`/`甲`/`申`/`四`/`皿`/`且`/`具`/`直`/`真`/`县`/`同`/`周`/`冈`/`网`/`用`/`内`/`肉`/`向`/`风`/`凤`/`凡`/`几`/`月`/`丹`/`册`/`央`/`久`/`欠`/`只`/`兄`/`兑`/`克`/`儿`/`元`/`先`/`光`）及 `Rule 0a-15`（`车` 与 `车字旁` 规范笔顺：覆盖 `che_full` `上横 -> [撇折上尖] -> 撇折 -> 下长横 -> 中竖` 与 `che_radical` `上横 -> [撇折上尖] -> 撇折 -> 中竖 -> 提`，兼容 1–2 段拆裂上横、完整 `ㄥ` 或拆裂 `撇+中横`、1–2 段中竖、1–2 段下横/`提` 及经 `insert_stub_after_nearest_core` 回插的邻近微碎笔，覆盖 `车`/`转`/`轮`/`轻`/`较`/`软`/`轴`/`辅`/`军`/`辆`/`辑`/`库`/`暂`/`辉`/`斩`/`连`/`轨`/`输` 等未粘连子格，严格跳过 `Kind::Native` 并排除 `东`/`乐`/`练`/`牛`/`生`/`午`/`年`/`丰`/`王`/`土`/`士`/`干`/`于`/`开`/`井`/`羊`/`美`/`半`/`平`/`手`/`毛`/`失`/`矢`/`朱`/`未`/`末`/`本`/`木`/`禾`/`中`/`申`/`由`/`甲`/`田`/`虫`/`母`/`舟`/`特`/`物`/`牧`/`衣`/`表`/`长`/`马`/`书`/`专`/`传`/`云`/`去`/`至`/`室`/`牙`），以及置前的 `Rule 3a` 宽顶盖/底横包夹（吸纳居中 `0.32..=0.66 × cw` 的 `亠` 点、拒绝穿心顶盖与越界底横并仅放行无点双全高竖干粘连横如 `林 80px`）与 `Rule 3b` 递归上下分层/品字三角堆叠/`亠` 居中点横头（兼容楷书扛肩横 `ov_y <= 0.11 × ch` 与拆分上横跨度，附 `has_lr_cleft` 四象限防腰斩守卫，覆盖 `品`/`晶`/`森`/`众`/`想`/`立`/`主`/`京`/`高` 并保护 `求`/`戈`/`犬`/`发` 右上点不被误提），且仅对中心线结构元放宽按规范行高 `canonical_rh` 计步的单字空程余量）及「先横后竖」交叉惩罚取代固定 9 mm 分行，减少跨字往返空程。
- 写字机导出新增可选滚珠润墨微旋点画（`Options::dot_dab`、MCP `dot_dab` 与 CLI `--dot-dab`，默认关闭且标定页不可用）：将长度与对角线不超过 `clamp(max(0.45 × pen_mm, 1.45 × scale_mm), 0.06, 0.32)` mm 的开放极短点画（如 `i`/`j` 顶圆点、句点、冒号/分号点）展开为 `28°` 倾角、`11 点钟` 逆时针扫过 `405°` 的 7 顶点微椭圆轨迹，跨 `.wsproj`/`.svg`/`.plotter.json`/`.gcode`/`.hpgl` 五格式一致生效。
- 新增 `handwriting-core` 的 `diy_plotter_kit`、`scara_multipen_demo` 与 `plotter_calibration_sheet` 示例，并在渲染引擎（`plotter_calibration=true`）、MCP `export_writerstudio(calibration=true)` 与 Flutter 工作台「硬件标定 → 载入标定样张」打通四分区纯矢量硬件标定页五格式离线导出；工作台 `toGcode` / `toHpgl` 同步支持 `mergeGapMm` 微间隙接笔。
- 新增零新外部依赖的无头命令行前端 `panache-plot`（`crates/handwriting-core/src/bin/panache-plot/`），支持 `stdin -> stdout` 管道将 Markdown/LaTeX（内置零依赖预处理，支持 `\textcolor{<color>}{<body>}` 多笔着色、正文与 `\text*`/`\mbox`/`\hbox` 盒子的 LaTeX/Markdown 转义标点（`\_`、`\%`、`\&`、`\#`、`\$`、`\{`、`\}`、`\*` 及 `\textunderscore`/`\textbackslash`/`\textasciitilde`/`\textasciicircum`，保留代码与 `\\` 路径原样）、`tikzcd` 交换图与显式坐标 `tikzpicture` 原生矢量编译（纯文本节点支持 `\_`/`\%`/`\&`/`\#`/`\$`/`\{`/`\}`/`\*` 转义标点，不支持语法及 `circuitikz` 原样保留）、`--raw` 直传与 `--hand-drawn-tables`）、离线 `.docx`/`.pdf` 或免字体的四分区硬件标定页（`--stats` 同步输出与 `--origin` 一致的 `fiducial_a_mm`/`fiducial_b_mm` 靶标坐标）直接离线导出为 `json`、`gcode`、`frame-gcode`、`frame-pause-gcode`、`hpgl`、`svg`、`dxf`（零依赖严格 AutoCAD DXF R12 `AC1009` 1:1 mm ASCII：`$INSUNITS=4`、`$MEASUREMENT=1`、无 `100`/`5` 组码、无 `-0.0000`、`PEN_<k>_<HEX>` 分层映射标准 ACI `1..=255`，可选 `--dxf-guides` 在 `0_GUIDE` ACI `8` 层附加纸框与参考横线，支持刚体变换/`--bed-mm`/`--max-segment-mm`/`--stroke-range` 保留笔槽与 `--out-dir --pen-layers` 拆分单笔 `.dxf`，并配套零依赖离线预检器 `examples/plotter/plotter_dxf_preflight.py`（阻断二进制 DXF、奇数行/缺 `EOF`/未闭合 `POLYLINE`、R13+ 组码 `100` 与实体、`TEXT`、非 mm 单位、非法 ACI 与越界/畸形数值，默认跳过 `0_GUIDE`））、`wsproj` 或 `html`（零外部依赖与严格离线 CSP 的自包含 HTML5 Canvas 交互回放与 `--stroke-range <K>..` 断点续写定位器：支持多页切换、`0.25x..16x` 播放调速、快捷键、换笔分色顺序预演、空走虚线、笔压粗细、落笔序号、信纸参考线/`bed_mm` 超界提示与分笔过滤，支持 `--profile` 继承速度/床尺寸/分色默认、`--all-pages` 与 `--out-dir` 输出 `book.preview.html`，拒绝 `--pen-layers`），支持 `-V`/`--version`、`--list-papers`/`--paper`（含 `-landscape`）、`--list-profiles`（默认表格，配合 `-f json` 输出 JSON）与 `--profile <preset>`（7 款内置机型 `writerstudio-z`/`eleksdraw-servo`/`idraw-grbl`/`corexy-marlin`/`klipper-pen`/`axidraw-svg`/`hp7475a`；大小写与 `-`/`_` 归一化；显式参数始终优先，提供 `--no-pause-on-color` 关闭预设默认换笔暂停，跨模式或切换不同 `--servo-dialect` 时不注入不兼容默认值；`--inspect` 与 `--out-dir` 的 `manifest.json` 在启用时写入规范化 `profile` 字段，其中 `hp7475a` 预设使用横置 `297×215 mm` 行程）、`--font-size-mm`/`--line-spacing-mm`/`--margin-mm`/`--first-line-y-mm` 物理毫米级横格纸对齐排版（自适应高分辨率精确长宽比画布；仅 `--first-line-y-mm` 自动启用 `--ruled` 并覆盖上边距为 首行−行距）、`--grid`/`--grid-cell-mm <2..=50>`/`--first-line-indent` 物理正方形方格稿纸等距排版与段首空两格（默认格距 `8 mm`，锁定字号=行距=列距且默认 `standard` 样式与 `word_spacing=0`，拒绝冲突的 `--font-size*`/`--line-spacing*`；在 `.plotter.json` 输出 `guide.style="grid"` 与可选 `ruling_x_mm`，在 SVG `%0-guide`、DXF `0_GUIDE` 与 HTML 预览绘制收口网格并在 `--inspect` 输出 `column_count`/`cell_count`，同时保持 `.wsproj` 的 `guide.style="lines"`）、`--stroke-range <START..[END]>` 单页 1-based 闭区间笔画切片与断点续写（支持 `START..`、`START..END`、`START..=END`、`..END` 与 `..=END`，保留刚体对齐变换、非按色重排模式的块边界、`PauseOnColor` 顺序与 HP-GL 全页 `SP2..SP8` 笔槽编号；`color_grouped` 多色/含退化笔画时合并为单块，非 HP-GL 格式按切片内首次出现顺序重新编号笔号且保留真实色值，G-code 同步输出 `; Stroke range:` 头注释）、`--gcode-progress <off|comments|m73|lcd>`（`comments` 写入与 `--stroke-range` 1:1 对应的 `; Stroke K/N` 标记并兼容全部固件；`m73`/`lcd` 输出时间加权 `M73 P.. R..` 与 `<= 16` 字符 `M117` LCD 进度及换笔色提示，面向 Marlin/Klipper/OctoPrint，勿发给原版 8 位 GRBL 1.1；拒绝 `frame-gcode` 与非 G-code 格式）、`--inspect` 无顶点预检 JSON（启用横线时附加 `ruling_mm`，切片时附加 `stroke_range`）、`--ink-color`、完整 Z 轴弹簧笔/反向舵机连杆/进给/加速度/无转角减速/`--no-pen-carousel` 运动学参数、`--out-dir` 单次排版多页批量导出（及 `--pen-layers` 按笔色拆分为独立单笔 `.gcode`/`.hpgl`/`.svg`/`.dxf` 与 `manifest.json` `pen_files` 清单，配套零依赖离线整包预检器 `examples/plotter/plotter_bundle_preflight.py`：防路径穿越与符号链接越界，原进程串调全部五类预检器与 `hp7475a` 6 笔轮/`profile` 默认，并核验 `book.preview.html` 离线 CSP 与内嵌轨迹一致性）、`--origin`、`--offset-mm`、`--angle-deg`、`--two-point-align` 刚体对齐与旋转空走框定，并自动补全随包数学字母子集回退，便于接入 `vpype`、Python 与自制写字机自动化脚本；Flutter 客户端 `.plotter.json` 导出同步对齐 `pens`、`color`/`pen_index`、弧长连续 C1 压感包络与可选 `maxSegmentMm` 等弧长细分。
- 试写前可以按实际纸宽和笔宽预览，放大检查小字、交点和抬笔路线。中文、英文或数字单独调细后，导出时更不容易漏笔。
- 表格、分数线和电路图优先沿原来的线条走笔。在 WriterStudio 中可以分块移动或隐藏内容，纸张辅助线不会被画出来。
- 使用 MCP 的 AI 客户端也能按指定版本导出一页、一节或整份手稿。

## v1.30.2 (2026-12-27)

- 新增 iPhone 和 iPad 安装包。下载 IPA，用自己的 Apple 账户签名安装后，就能离线写稿。
- 桌面版、安卓版和网页版体积更小，所有内置字体都保留了。安卓更新更省流量，安装后会多占一些空间。
- 在「笔迹」里可以单独调节中文粗细，不影响英文和数字。切换回原来的字体时会恢复上次的设置。
- 工作台的参数分成九组。字体和排版可以分开调，删除线、公式与表格、导出设置也能直接找到。
- 点顶栏的齿轮打开设置，点粉红爱心打开「支持作者」。

## v1.30.1 (2026-12-26)

- 修复「整理文本」把聊天粘贴的表格公式写成反斜杠原文、把绝对值竖线误当成分列符的问题。旧版已生成的表格再次整理时也能恢复这些公式。
- 手机端上传或更换纸张背景、添加轮换底纸、插入插图时，可从系统相册按分组和缩略图选图，也可从文件或云盘选择图片。已上传的背景显示预览和「更换背景」按钮。

## v1.30.0 (2026-12-25)

### 中英文和数字的笔画可以分开调了

- 在「笔迹 → 字迹滤镜」里调好整体笔画粗细后，可以单独把英文调细，或把数字加粗。补偿设为 0 时跟随整体粗细，切回用过的字体组合会恢复上次的设置。
- 四套内置预设重新搭配了中英文字体。「拍照作业本」和「方格工整笔记」改用主字体自带的英文和数字，「数理推导作业」和「英文作文手稿」的英文字号更小、笔画更轻。套用推荐字体时会保留自己调过的粗细。

### 图表更像随手画的

- 实验折线在两个测量点之间会有轻微起伏，每一段仍准确经过给定的数据点。
- 交换图里的直箭头和弯箭头各有细微变化，箭头方向、双线间距和标签留白保持不变。
- 开启「手绘格线」后，表格虚线也会随运笔轻微弯曲，粗细、长短和间隔略有变化。交点和单元格里的文字仍在原位。

### 从讲义和实验记录转写

- 只粘贴一段讲义时，正文引用也能沿用表题中写明的「表 2」或「Table 3.1」。用 `\crefrange` 连续引用公式、图表或章节时，会写出起止编号，避免重复「式」「图」等字样。
- 转写 siunitx 测量值时，括号里的不确定度会按末位精度展开。例如，`9.810(12)` 会写成 9.810 ± 0.012，单位和科学计数法也会保留。

### 通过 MCP 写手稿

- 可以按命令、环境名或中文关键词查找交换图、证明树、表格和测量单位等示例，返回的 Markdown 可直接建稿。搜索「正弦」还能拿到带坐标轴和虚线辅助线的函数图示例。
- 建稿时就能指定英文字体、字号比例、数字是否跟随英文字体，以及英文和数字各自的粗细补偿。旧稿沿用原有设置。

## v1.29.0 (2026-12-25)

### 写作业和做笔记

- 新增「拍照作业本」「数理推导作业」「英文作文手稿」「方格工整笔记」四个预设。可以一起换成推荐字体，也可以保留自己的字体。切换后能撤销，已经对齐的横线和纸张尺寸会保留。
- 多页手写稿可以按顺序轮换几张实拍底纸，让每一页都有自己的纸纹和折痕。
- 「英数字书写节奏」可以调节英文和数字连写时的疏密。想让公式有轻重变化，可以打开「模拟数学笔压」。
- 作业笔记换行时会尽量把小数、千分位、百分号和单位留在一起，例如 `4.7 kΩ` 和 `25 °C`。标准排版的换行规则保持不变。

### 公式更像同一支笔写出来的

- 黑板粗体、花体、哥特体、求和号、积分号和圈运算符会跟随手写字体的笔宽与倾斜。矩阵和分段函数的同行文字对齐，括号随分式和矩阵一起长高。
- 导数撇号、张量上下标和带下伸笔画的字母更容易看清。新增任意根指数、求值竖线、上下花括号、约分划线、同位素标记和试卷填空线等写法。
- `f(x)/g(x)` 会把两边的函数分别放进分子、分母。`输入/输出`、`12元/kg` 保留行内斜线。要写中文分式，可以输入 `(路程)/(时间)`。

### 整理 LaTeX 文稿和绘制图表

- 整理文本时可以识别常用的导言区宏、章节、列表、定理和证明、公式编号与引用、脚注、算法伪代码和三线表。再次整理时会保护已有的上下标和卷积星号。
- 扩展了微积分、线性方程组、物理量与单位、化学反应、电化学、逻辑推理和证明树的常用写法。遇到无法转换的命令，可从提示跳回原文检查。
- 画交换图时，横竖连线可以用 `CD` 或 `xymatrix`。要画斜线、跨格或弯曲箭头，把完整的 `tikzcd` 环境粘到正文，点击「生成预览」。明确指定节点坐标的 `tikzpicture` 也能画出棱柱等投影。自环、相对定位等不支持的写法会保留源码。
- 函数图可以画常用初等函数和虚线辅助线。电路图增加了可调元件、受控源、命名节点与支路标注，也能绘制折线、矩形和圆。

[查看公式与绘图示例](https://github.com/SXP-Simon/Panache/blob/v1.29.0/docs/math-support.md) · [查看本版全部改动](https://github.com/SXP-Simon/Panache/compare/v1.28.0...v1.29.0)

## v1.28.0 (2026-12-22)

### 新手引导与实拍纸体验

- **实拍作业纸新手教程前置与入口增强**：将「用自己拍的作业纸，怎么写得像真的？」5 步可点击教程前置到新手教程第一屏，支持从教程直达「纸张」「字体排版」「笔迹」面板及「框选书写区域」；宽屏顶栏与空编辑态冷启动的「新手教程」入口更醒目。
- **清晰化横线对齐与通俗参数说明**：将中文按钮「不满意排版？」更名为「对齐横线与区域」；用更直白的日常语言补齐上传底纸前的拍纸小贴士、上传后的预览引导，以及「排版预设」「字迹滤镜」「笔迹扰动」「PNG 成稿柔化」与「透明 PNG」的说明，明确区分「字迹浓淡」与「透明 PNG」。
- **无损一键调自然**：上传纸张背景后与新手教程卡片提供「一键调自然 / 一键调成自然手写」（切换为作业笔记、浓淡 82%、边缘柔化 0.6 px、书写节奏 40%、光学字距 50%、字形变化 55%），严格保留已对齐的纸张尺寸、边距、行距与所选字体，并支持一键撤销。

### 作业排版与整理文本

- **整理文本题号与裸公式整理**：非图片 Markdown 链接剥离仅作用于真实链接目标，不再误吞 `[图片](7)`、`[图片](2)` 等括号题号，并清理行首复制残留的 `[图片]` 占位符；修复隐式乘积上标（如 `xe^{-x}`）、单侧极限上标（如 `0^+`）源码泄漏，折叠 `\,` / `\quad` 产生的多余空格、分离相邻算子（如 `\ln\cos x`），过滤 `aligned`/`gather` 末尾空行并保留推导续行行首的 `+`/`-` 符号。
- **作业笔记开箱断行与层级优化**：作业笔记模式（`LayoutStyle::Homework`）引入子句 > 词边界 > 公式关系符的分级断行优先级，避免将短公式、函数表达（如 `cos x`）与单侧极限从中间拆行，并保持一元负号与操作数一体、中文括号注释逐字自然排版；同步启用横线纸单行纵向适配消除冗余空横线，优化默认留白与版心宽度，补齐 `习题`/`例` 标题、`解：`/`证明：` 悬挂对齐、多步 `=` 推导缩进与 `·` 分情况层级（标准排版模式行为不变）。

## v1.27.1 (2026-12-21)

### 修复

- **裸 LaTeX 公式解析**：修复无定界符公式中含减号、斜线或花括号（如 `1-\frac{...}{...}`、`2-\sqrt{...}`、`x-1\sim`、`-t/2`）被误判为文件路径导致整行或局部源码外露的问题；支持混合正文中的 `\lim\limits_{...}`、带命令或嵌套花括号的裸上下标（如 `1^\infty`、`2^{\frac{1}{x}}`），并去除 `\cot^2`、`\csc^2`、`\sec^2` 等三角算子幂的多余括号，同时保持常规路径与历史解析兼容。

## v1.27.0 (2026-12-21)

### 书写质感与排版

- **汉字结构变化**：新增可调选项（默认关闭），可在工作台笔迹扰动设置或 MCP 中调整正文汉字内部的宽窄与重心。
- **连续书写节奏**（`writing_rhythm`）：新增 0–100 强度设置（默认关闭）。在断行后的连续汉字中，基线和字距一起缓慢收放；遇到标点、其他文字或换行后重新起笔。
- **光学字距**（`optical_spacing`）：新增 0–100 强度设置（默认关闭）。根据相邻字形每行实际墨迹的边缘和留白调整中文、常见句读标点、中英文开闭括号/引号/书名号以及中英文交界处的间隔，减少句读与括号周围的过大留白。
- **手绘格线**（`hand_drawn_tables`）：工作台「笔迹」新增开关（默认关闭），可为 Markdown 表格的实线添加手绘弧度和笔压变化，保留原有交点和单元格位置。

### 数学、电路与流程图

- **电表符号**：伏安法测电阻等电路题可在 CircuiTikZ 中使用 `to[ammeter]` 和 `to[voltmeter]`，手写预览与 MCP 导出中的 A、V 表头随支路接线，字母保持正立。
- **化学平衡箭头**：无条件化学平衡箭头 `⇌`、`⇋` 与带条件反应式共用手写笔路，工整和潦草模式均保留上下箭头的方向。
- **希腊字母 `κ`、`ϰ`**：工整模式下，李国夫手写体与缺字字体的 `κ`、`ϰ` 按正文笔宽补写；变体在两臂相交处回环，小字号改用开口写法。
- **微积分符号**：工整与潦草模式的 `∇`、`∂`、`ℏ` 按纸张字体的笔宽和字高书写，分式、上下标沿用局部字号。
- **椭圆流程图节点**：算法流程图支持用 `node[ellipse]` 绘制手写开始框和结束框，椭圆按标签宽高留白，斜向箭头停在框线上。
- **函数作图**：支持在同一手绘坐标系中绘制常数、一次和二次函数，可在正文或 MCP 的 `save_section` 中使用 [函数图示例](https://github.com/SXP-Simon/Panache/blob/v1.27.0/docs/math-support.md#函数图)，不支持的表达式整段保留原文。
- **混排与旧稿兼容**：同一份稿件可混排电表、椭圆流程图、函数图和上述手写符号。重新打开已精调的旧稿时，按保存时的规则绘制图形和符号，保留调整位置。

### 工作台与报错体验

- **分栏宽度调整**：宽屏工作台可拖动编辑区与预览之间的分隔条，调整文字和设置面板的宽度。松手后在本机记住栏宽，双击恢复默认；聚焦分隔条后也可用左右方向键调整，按 Enter 复位。
- **透明 PNG 裁切导出**：开启「透明 PNG（仅保留墨迹）」并刷新预览后，可选「裁去留白另存」，按当前页精调后的墨迹范围另存 PNG（四周最多保留 4 像素透明边距）。原稿、整页保存及 PDF 和 ZIP 导出保持不变。
- **参数校验报错细化**：当行距小于字号、字间距过小、参数超出允许范围，或纸张宽高不足以容纳当前边距和字号/行距时，前端和引擎会明确指明具体参数名称、当前值与有效范围，不再仅提示笼统的「参数超出范围」。

### 文档与安装入口

- 中英文 README 将下载表前置到工作台预览下方；Arch Linux 用户可在 README 和发布页找到社区维护的 AUR 包 `panache-app`。

## v1.26.0 (2026-12-11)

### 下载哪个安装包

打开 [本版发布页](https://github.com/SXP-Simon/Panache/releases/tag/v1.26.0)，展开 **Assets（资源）**，按设备选择文件名结尾与下表一致的安装包。

| 你的设备 | 安装包文件名结尾 |
| --- | --- |
| Windows 电脑（Intel 或 AMD，64 位） | `windows-x64.zip` |
| Mac（Apple M 系列芯片） | `macos-arm64.zip` |
| Linux 电脑（Intel 或 AMD，64 位） | `linux-x64.tar.gz` |
| 大多数安卓手机和平板 | `android-arm64-v8a.apk` |
| x86_64 安卓设备或模拟器 | `android-x86_64.apk` |

Windows、Mac 和 Linux 用户先解压，再从解压后的文件夹启动 Panache。安卓用户下载并打开 `.apk` 安装。不确定 Mac 的芯片时，可在「苹果菜单 → 关于本机」查看。

### 更新内容

- 桌面 MCP 支持直接导入本机 PDF 和 Word `.docx` 为手写稿。部分内容无法导入时先请用户确认，建稿后可用现有工具预览和导出。编辑导入节时保留公式、字面符号和题图。
- 移动端导入文档超出文件大小、PDF 页数或提取字符限制时，显示具体上限和处理办法。
- PDF 的混合扫描内容可能遗漏时先确认。分块扫描按同页可见图像覆盖范围判断，用户可改用原页填写。跨栏标题前后的双栏正文分别整理阅读顺序。
- Word 按段落样式绑定的标题和引用命名编号样式的列表保留多级自动编号，法律编号按十进制显示；无法导入的附加正文和专用字体符号给出提示。
- Android 文档选档读取失败时可从系统「文件」重选，取消保留草稿。
- 矩阵、行列式和分段函数的括号沿用正文采样笔宽及现有数学笔路；工整模式的根号转折、长顶线和分数线保留连续笔势，短线保持稳定。有效精调记录沿用旧笔迹和坐标。
- PDF 文字层中的常见指数和化学下标会结合基数位置保留为脚标，避免小字号指数被重排成独立一行。
- 修复斜线分式的分母上下标绑定，`m/s^{2}` 保持为每平方秒，显式 `(m/s)^{2}` 仍作用于整个分式；已有精调稿沿用保存时的脚标规则与笔迹。
- 简化 PDF 导入选项；扫描件可直接转入原页填写，Word 部分插图缺失时先确认再替换草稿，并为旧 `.doc` 提供转换提示。
- PDF 双栏识别兼顾常见窄栏距、中文短句和栏内局部表格；无文字层使用独立错误码以便切换原页填写。
- Word 内嵌题图可按正文顺序进入手写渲染，覆盖 DrawingML、VML 及脚注图片；无法保留的插图返回结构化提示，限制解码内存与重复引用开销。
- 修复 Word 理工科公式的组合数、分段函数、矩阵空项、函数与求和范围、向量和上下标注；隐藏占位不再泄漏或拼接数字。嵌套公式超出正文额度时有界退出。
- 改进 Word 正文导入，保留段落与表格的原始顺序、嵌套表格、列表编号、修订结果、文本框、脚注尾注和常见 Office 数学公式。
- 改进 PDF 文字层导入的分栏阅读顺序、旋转文字、嵌套内容和重复文字处理；无文字层的扫描件给出导入提示并保留当前草稿。
- 实线、虚线和双线答案框沿带轻微转折的笔路书写，保留框内留白和虚线、双线之间的间距。已有精调稿沿用保存时的边框笔迹。
- 更正 MCP 工作流程指南中的工具数量，说明实验工具开关以及宿主如何按需加载工具定义。

## v1.25.0 (2026-12-07)

### 数学手写笔形

- 在应用的「字体选择 → 数学符号笔形」可选「工整」或「潦草」。工整是默认值，适合讲义和誊写。潦草适合速记和演算，∃、Σ、积分和希腊字母沿各自的笔路书写，连写时起收笔会有轻微变化。ξ、ζ、ν 单独写或进入公式时都保留可辨的折返，小字号下的 β、π 留出辨认笔画的空隙。
- 两种根号都按根内文字取笔宽。工整模式的根钩和顶线衔接一致，潦草模式从短钩折回上升并连写到顶线。长分数线带起笔、行笔和收笔变化，较短的横线保持平稳。嵌套分式用分数线的长度区分层级，嵌套根式按实际墨迹留出间距。[同题笔迹和整页对照](https://github.com/SXP-Simon/Panache/pull/110)
- MCP 会提示代理为讲义选 `neat`（默认），为速记选 `loose`。建稿用 `save_section.style.math_writing_style`，改稿用 `tune_handwriting.changes.math_writing_style`。模式与整稿笔画粗细分别设置，建稿也可传 `style.ink_thickness`。应用可在「字迹滤镜 → 笔画粗细」同时调整正文和公式的轻重。

### 公式整理与旧稿

- 从聊天复制的极限和求和写法，例如 `lim _n→∞`、`lim n→∞` 和 `∑(k=1)ⁿ`，经「整理文本」后保留上下限。多行 TeX 即使带重复转义，也会保留极限、求和、代入竖线的下标和推导分行。
- 修复斜线紧邻 LaTeX 分式时的分组。比如 `a/\frac{b}{c}` 会把整个 b/c 放在分母，乘在分式旁边的项也会留在分式外。
- 分式、根式和希腊字形调整后，带有效精调记录的旧稿仍沿用原来的布局、字形和调整位置。切换模式时，精调按对应的布局生效。

## v1.24.1 (2026-12-04)

### 工作台与即时预览

- 预览队列限流结束后，即时预览会自动重试。等待期间点过手动预览，或一直按住排版滑块，都能在队列恢复后看到更新。继续改稿时，旧稿的报错和上一次松开滑块触发的预览都不会覆盖当前稿件。
- 整理 Markdown 后，可以交替使用工具栏和键盘快捷键撤销、重做。预览会跟随编辑器，代码中的公式等标记仍按原文显示。
- 即时预览读取结果时可以继续插入分页符。打开文件选择器的同时点击预览、导出 PDF 或 ZIP 时，工作台会优先处理文件选择，避免导出完成后错过保存窗口。

### 聊天公式整理与诊断

- 从聊天中复制分部积分等多行推导后，「整理文本」能还原重复转义的行内公式、块公式和 TeX 命令，保留微分前的间距、推导换行，以及矩阵和数组的行列。
- 只有等式、没有条件列的分段方程也能保留左大括号。通过 MCP 建稿时，分段方程中的嵌套分式可以正常整理和导出。
- 排查粘贴问题时，可在工作台或 MCP 启用 `PANACHE_TRACE_TEXT`，逐字符对照整理前后的完整文本。全文记录默认关闭。[启用方式与日志位置](https://github.com/SXP-Simon/Panache/blob/ff679e01/app/README.md#文本整理诊断)

## v1.24.0 (2026-12-03)

### 工作台与即时预览

- 字号、行距和字距都可以用滑块调节，也可以输入精确数值。开启即时预览后，拖动时先看当前页的效果，松手后按选定范围重新分页。
- 粘贴新稿后，即使即时预览正在渲染，也可以打开「整理文本」并应用。整理完成后，预览会更新为新稿。

### Markdown、公式与电路

- 同一页可以同时展示电路和它的 TeX 源码。整理 Markdown 后，行内代码和围栏代码保留字面内容，其中的公式、电路、插图标记和分页符都会照抄。编辑器按屏幕上的文字计算光标、字数和精调选区，复制时保留可见的代码边界。开启英文词距后，含代码的表格也能保持原列数。
- 从聊天中粘贴公式时，「整理文本」能识别重复转义的成对块公式定界符，保留 Unicode 求和符号的上下限，并修复整行公式被误当作换行间距移除的问题。
- 小字号下，直接嵌套的两层根号顶线接触时会自动拉开。正文与公式中的 43 个集合记号按所选字体书写，包括花括号、并交和集合关系符。李国夫手写体使用采样笔迹，其他字体优先使用原生字形，小字号的双弧和双横之间保留间距。
- 电路标签支持 `\qty`、`\unit` 以及单位中的 `µ`、`Ω` 和显式 `\mu`，常用单位写法不会让整张电路退回源码。正体微单位中的命令分隔空格会被忽略，例如 `\mathrm{\mu F}` 显示为 `μF`，显式指定的空格仍会保留。带有效精调记录的旧稿沿用原布局和字形位置。

### MCP 建稿与精调

- 建稿时可以直接选择透明字样并导出 PNG。上传底图后，可按艺术创作、清晰笔记或实拍纸选择处理方式。清晰横线纸上的笔记默认使用较稳定的字形，可通过 `style.relaxed_handwriting=true` 增加大小和倾斜变化。对有明显透视、阴影或焦差的照片，保留逐行和局部复核。
- 正文中夹有 Markdown 代码时，也可以通过 MCP 按原文核对并移动指定字形。

### 官网导览

- 首页新增滚动导览和真实样张，依次演示写作、字体、配色、TeX 扩展包、照片底纸、导出和连接 AI。滚轮、触控和方向键可以逐步浏览，开启系统「减少动态效果」时会关闭动画。[访问官网](https://heliannuits.me/Panache/)

## v1.23.0 (2026-12-02)

### 工作台与字体

- 「应用设置 → 主题配色」新增「靛蓝赤铜」和「琥珀石青」，均适配深浅模式。原生启动页分别提示引擎启动和工作台载入，启动失败可直接重试。
- 生成预览和导出文件时，进度条跟随引擎上报的进度。引擎完成后会继续提示正在读取结果，直到预览或文件可用。PDF 翻页等待时显示目标页码。
- 字体排版新增可编辑的实时笔迹样张。在字体选择画廊中，可以用同一句话对比内置、导入和英文字体。

### 公式与 TeX 扩展包

- 工作台新增 TeX 扩展包管理器，可按学科筛选、查看公式样张、编辑宏与绘图规则，并导入或导出包。演练场可以对照公式预览与真实手写效果。文本整理和公式预览共用草稿中的包定义，重新打开稿件时沿用原来的规则。
- 默认启用十个内置包，涵盖工程单位、热化学与电化学、电路与信号处理、量子与张量记号等内容。自定义规则支持带上下标注的反应箭头、单线或双线边框，以及可嵌套的上下标注。
- 包作者可用 JSON Schema 补全字段，用零依赖 Python CLI 检查规则和跨包冲突。管理器内提供中英文指南与可复制的 AI 编写提示。[扩展包指南与三个可导入示例](https://github.com/SXP-Simon/Panache/blob/v1.23.0/docs/tex-packages.md)
- 正文、公式和电路标签优先采用主字体的希腊字形。常用变量、单位和 θ/ϑ、φ/ϕ 等变体缺字时，按主字体笔迹补绘；随包李国夫手写体也对这组字符采用笔绘。已有精调键的旧稿保留原来的字形与位置。

### 照片排版、精调与导出

- 手工标定横线纸后，正文从实测线端开始，编号保留小缩进；弯曲横线可以补充中间测点。整页复查可逐行查看起笔位置、字高与下方横线的间距，也可核对流程图四角所在的格子。
- 倾斜表格压住下方正文时自动避让，轻触表框时保持原位置。已有精调记录的稿件保留原布局。已建立纸面投影的照片稿可让新增笔迹随局部纸色或两点柔化设置变化，默认关闭。
- 正文、公式和图表在缩放、旋转时保留笔画边缘的灰度，改善细笔和斜线的锯齿。透明 PNG 的预览、复制、保存与 ZIP 导出保留一致的彩色边缘。精调拖动字块时只重绘受影响区域，减少重复采样与内存分配。
- 新版精调稿可在上一版继续调整位置和角度。旧版重存后再升级，也可恢复原布局与透明度渐变，并保留旧版最后一次字块调整。

### MCP 写稿、复查与交付

- 新稿默认启用内置 TeX 包，也可选用配置中的自定义包。可按中英文学科词、包 ID 或命令查写法，续写沿用稿件保存的定义。保存含公式或 TeX 命令的节后，可从回执进入局部验收。
- 作业经验支持按题面或主题跨会话检索。导出时可记录实际采用的经验 ID，按文件和版本追溯。检索与验证可识别行内公式、根式和分式，并提示核对细分标签的适用范围。
- PDF 导出回执逐页核对本次成品与同版整页检查单的像素。从透明预览转为含底纸 PDF 时会说明比对范围；纯文本经验回执最多列出四页引用。复杂标记阻止局部文本替换时，首次返回即给出恢复方法。
- 实验性多轮选稿可记录候选稿、预览证据与取舍，按选定版本导出。报告区分首次交付即匹配和后续才匹配，并支持独立稿件的配对对照。设置 `PANACHE_MCP_RSI=1` 可启用。

## v1.22.0 (2026-11-27)

### 照片作业与手写排版

- 作业模式默认优先采用李国夫手写体，并给字形加上轻微变化。可在同一张原纸、同一处正文上比较当前字体和最多两款备选，再应用选中的字体。上传底纸后，工作台纸张设置会显示照片中的制造商、设备型号、镜头和 ISO。
- 在照片上指定一行的起止点，`natural_line` 会沿基线等比排字，短行自然留白。原生流程图的节点标签沿用正文字体，框线和箭杆按正文笔宽绘制；新作业的嵌入图可沿用正文用墨。复查能并排查看图与附近文字的原尺寸笔迹，也能对照图框四边与纸面方向，连同标签、箭头一起校正透视。[两张实拍作业与局部对照](https://github.com/SXP-Simon/Panache/pull/68)
- 在工作台的「纸张 → PNG 成稿柔化」中，可选清晰、均匀或两点渐变。切换档位时复用同一份笔迹，便于比较页首柔化和下方细字。MCP 支持用同组参数预览原尺寸裁区并导出 ZIP。精修后可直接导出 PDF，即使 PNG 渐变的两个端点暂时重合，也能保留字形调整。

### 用 MCP 写稿、复查与交付

- 可以先看指定用途的小样，再沿用选中的稿件版本。支持按字体家族名搜索内置字体；替换字体文件后，用 `fresh=true` 可重新渲染指定页。试验性的 `replace_section_text` 支持替换符合条件的独立正文行，无需重传节内图片。按编号调字时可传 `expected_texts` 核对原字，避免改错位置。
- 在稿件中直接或按组调参，可读回指定笔迹参数修改前后的有效值。等值设置会保留版本和手摆位置；需要保留精修时可传 `preserve_local_adjustments=true`。照片复查还会给出用于比较当地印字、手写墨色和边缘柔化的裁区。
- 多节稿导出会列出缺少整页复查的节和页。ZIP 回执会报告成品像素与最近检查单的匹配情况；启用导出柔化时会单独标明比对范围。可按版本、节、页或检查单编号找回历史记录，也可查某段补记加入前的末页。回执注明首次归档版本，以及末页是否来自重新分页。`PANACHE_MCP_PRESERVE_REVIEWS=1` 可在改稿和打印时保留已有检查记录。
- 支持附件的 MCP 客户端可用 `include_file=true` 随回复取得不超过 512 KiB 的完整 PDF 或 ZIP。较大文件保存在运行 Panache 的电脑上，回执注明取件位置。

### Linux 桌面版

- Linux x64 安装包改用 Ubuntu 24.04 构建，修复 v1.21.0 随包渲染服务和 MCP 在 Debian 13 上因要求 `GLIBC_2.43` 而无法启动的问题。发布流程会检查包内程序的 glibc 要求，并用随包 MCP 试跑预览和导出。

## v1.21.0 (2026-11-24)

- 在「关于与反馈 → 支持作者」可查看随应用提供的微信赞赏码。官网首页也可直接扫码支持 Simon。

- 桌面更新恢复时，若系统拒绝退出，助手释放后会显示“重新启动”，可直接重试。Windows 在窗口启动和销毁期间也能处理系统字体通知，调试控制台只会重定向成功打开的输出流。
- Android 更换 Activity 时会结束原宿主上的安装校验，离开前发出的权限请求不会在新宿主上触发安装。
- 不完整的电路数学标签会随原文保留。整理 Markdown 时，原文中的私用区字符和已配对的行内代码会保留，前面单独出现的反引号不影响后面的代码段。化学式的非零分母无论长度都按原数字转写。实时预览开启时，文本整理完成后会自动生成整理后的草稿。

- 内部重构涵盖工作台的文本整理、设置、预览和主题，桌面更新助手，以及 Rust 引擎的文档提取、段落换行、字形绘制与导出。HTTP、移动端和 MCP 的请求处理与后台任务分别归入对应模块。物理公式参数、LaTeX 节点输出和 Markdown 表格分隔各有独立入口。HTTP 任务存储统一管理下载租约，直到最后一个下载响应释放才允许清理成品。

- 纸张设置只在已上传底纸时显示「底纸拍摄设备」。展开填写后可继续向下滚动到页边距。

- MCP 续稿时可按节和评语来源筛选历史。用 `read_section(view="trajectory", section=2, feedback_origin="user_quote")` 可直接找回第 2 节记录的用户原话、关联版本和复盘 ID。轨迹支持用游标续读，翻页时补录的评语会在下一轮查询中出现。

## v1.20.0 (2026-11-23)

### PDF 与字体

- 导入 PDF 时，选「提取纯文字」可重新分页；选「按原页排手写」可保留分栏和表格，点按原行修改文字；选「在原页上填字」可在表单或扫描件上拖出矩形填写。难以可靠替换的文字会保留在底图。两种原页模式都需在关闭前导出，成品是按原打印尺寸生成的图片 PDF，文字无法搜索或复制。[界面与两页 PDF 样例](https://github.com/SXP-Simon/Panache/pull/15)
- 使用桌面自带引擎时，在「字体排版 → 本机字体库」按名称搜索已安装字体。要批量添加，打开「我的字体」文件夹，复制字体后刷新。Web 和移动端可用「从文件导入字体」。
- 本地 MCP 与桌面共享字体目录。用 `list_fonts(source="system", query="楷", limit=8)` 搜索，把 `entries[].id` 交给建稿的 `style.font` 或调稿的 `changes.font`。新稿的英文和数字默认跟随主字体。选用的个人或系统字体随稿保存，移走源文件后仍可预览旧版。

### 用 MCP 校准、复查与回看手稿

- 整页写偏时，用 `tune_handwriting(paper_guides=…)` 在原稿上重设参考线。只有一栏或几个字偏移时，用 `preview_handwriting(view="layout", region=…)` 圈选，再用 `adjust_glyphs` 的 `place_center` 移动，或用 `target_quad` 把字块放进纸面上的四个目标角。
- 导出前，用 `preview_handwriting(view="review")` 对照底纸、成品和参考线叠图，检查墨迹是否可见、指定区域以外是否有变化。传入 `region` 和 `compare_revision` 可放大同一区域对照两版。导出时会提示当前版本已复查的页面。
- 用 `annotate_review` 分别记录用户原话和模型观察；下次用 `read_section(view="trajectory")` 找回各版的修改理由和逐页复查结果。需要腾出空间时，先用 `storage_usage` 查用量，再用 `plan_cleanup` 预览、`apply_cleanup` 清理选中的废弃临时文件。已交付的 PDF、ZIP 和稿件历史都会保留。[MCP 工具与用法](https://github.com/SXP-Simon/Panache/blob/v1.20.0/crates/panache-mcp/README.md)

### 纸张、排版与导出

- 要把手写字叠在其他图片上，在「纸张」打开「透明 PNG（仅保留墨迹）」并刷新预览，再保存单页 PNG 或导出整稿图片 ZIP。MCP 可设置 `transparent_background`。半透明墨迹和精修会保留，PDF 仍带原底纸。
- 底纸照片中的相机与曝光信息会写入单页 PNG、ZIP 内每页的 EXIF，以及 PDF 属性的「主题」。缺失的制造商、机型、镜头和 ISO 可在「纸张 → 底纸拍摄设备」或 MCP 的 `camera` 参数组补录，导出会标明补录项。GPS、拍摄时间、序列号和缩略图不会随文件导出。移动端快速切换底纸时，也会保留最后选定的图片。[拍摄设备与导出指南](https://github.com/SXP-Simon/Panache/blob/v1.20.0/website/content/zh/guide/preview-export.md)
- 标准排版会把行末放不下的英文整词移到下一行，让常见闭合标点跟随前文。超过一行宽度的长词仍可逐字换行，原文中的显式换行会保留。
- 手写表格的实线外角可轻微出头，流程框、箭头和电路导线可随笔迹扰动轻微弯曲。将水平、垂直和旋转扰动归零可恢复齐整线条。小字号和无格纸上旋转后的细斜线也能保持连通。[图表笔迹对照](https://github.com/SXP-Simon/Panache/pull/9)

### 构建与升级

- 修复 Windows 打包时找不到 `flutter.bat` 的问题，更新器使用同一 Flutter SDK 的 Dart。
- Rust 调用方若使用完整结构体字面量，构造 `Parameters` 时需补上 `transparent_background: false` 和 `camera: Default::default()`，构造 `EncodedInkPage` 时需补上 `camera_exif: None`。已有序列化参数可按默认值读取。
- 普通说明文档的 PR 可跳过应用构建；版本提交仍在同一 SHA 上验证 Flutter UI、Rust 后端和 Flutter Mobile 后再发布。

## v1.19.0 (2026-11-22)

- 横线纸上的原生表格和流程图按纸面方向落笔，整图不会再因随机旋转偏离纸上的横线。

- 原生流程图的边框和连线随正文字体与字号取笔宽，支持用两笔短线画出开口箭头。

- App 与 MCP 的精细编辑支持导入的手绘插图。可单独调整能分离的图内标签与框线的粗细、柔化、墨色和浓度。

- MCP 导入斜拍信纸时保留原照片，按纸上横线投影字迹和插图；客户端可查看原底纸、自定参考线，并按字形微调剪切和透视。

- AI 客户端可按组查询手写参数、用补丁调整整稿，或在单页内按字形编号精修；旧版本可复查和导出。

- 桌面版随附本地 MCP，在「应用设置 → 连接 AI 客户端」可复制配置，支持从本地图片导入纸张并识线、分节保存 Markdown、回查旧稿、按页预览和导出手写 PDF 或图片 ZIP。
- 正文中的斜线旁有空格时保留行内写法。编辑分式简写时，输入框下方会提示两种写法。

## v1.18.1 (2026-11-22)

- 移动端参数输入框可完整显示百分比、小数和单位，并适应放大字号。
- Android 应用内更新改用独立任务启动安装器，改善覆盖安装后点击「打开」的体验。
- 官网与 README 新增 48 秒展示视频和双语入门入口。[观看展示片](https://heliannuits.me/Panache/journal/ink-on-paper/)
- 本版起 Panache 采用 AGPL-3.0-only。旧版及第三方代码、算法、字体保留原有许可。

## v1.18.0 (2026-11-21)

- 鸢尾主题以花瓣紫为主色，并微调工作台底色。参数控件和选中状态跟随自定义辅助色。
- 预览区使用随主题变化的矢量占位插画，恢复鸢尾花饰。深色工作台改用半透明黑。

[正式发布于北京时间 2026-11-21 21:08](https://github.com/SXP-Simon/Panache/releases/tag/v1.18.0) · [构建源码 9f12198](https://github.com/SXP-Simon/Panache/commit/9f12198f601b4e2a698d877861c6bc1cfdbddc01)

# 上游项目历史

# [1.34.0](https://github.com/14790897/handwriting-web/compare/v1.33.1...v1.34.0) (2026-10-03)


### Features

* make the three workspace columns resizable and remembered ([#91](https://github.com/14790897/handwriting-web/issues/91)) ([316e1d8](https://github.com/14790897/handwriting-web/commit/316e1d8a81683b2bbe5bd4f16a3ca93ed2dc9da7)), closes [#c8d4e3](https://github.com/14790897/handwriting-web/issues/c8d4e3) [#9db3](https://github.com/14790897/handwriting-web/issues/9db3)

## [1.33.1](https://github.com/14790897/handwriting-web/compare/v1.33.0...v1.33.1) (2026-10-03)


### Bug Fixes

* **backend:** 钉住 opencv-python<5 修复识别接口 500，并补齐三处测试空白 ([#85](https://github.com/14790897/handwriting-web/issues/85)) ([ee8075b](https://github.com/14790897/handwriting-web/commit/ee8075b62a2080e7e9164a4f34780dc00a9f44f3))

# [1.33.0](https://github.com/14790897/handwriting-web/compare/v1.32.3...v1.33.0) (2026-10-03)


### Features

* **desktop:** 增加 macOS 打包（arm64、未签名） ([#88](https://github.com/14790897/handwriting-web/issues/88)) ([1a85571](https://github.com/14790897/handwriting-web/commit/1a85571442797a32532b307781e5d6db8cc94b39))

## [1.32.3](https://github.com/14790897/handwriting-web/compare/v1.32.2...v1.32.3) (2026-10-03)


### Bug Fixes

* **desktop:** 桌面版图标改用站点图标，并把重模块移出启动路径 ([#84](https://github.com/14790897/handwriting-web/issues/84)) ([4e05cfb](https://github.com/14790897/handwriting-web/commit/4e05cfbcb8c7400ba9c6d937f3dd3dd6c7b399e5))

## [1.32.2](https://github.com/14790897/handwriting-web/compare/v1.32.1...v1.32.2) (2026-09-29)


### Performance Improvements

* reduce first-screen load time by deferring non-critical startup work ([#63](https://github.com/14790897/handwriting-web/issues/63)) ([2cedc37](https://github.com/14790897/handwriting-web/commit/2cedc370152b240df8b955938d771f7531c3d1ac))

## [1.32.1](https://github.com/14790897/handwriting-web/compare/v1.32.0...v1.32.1) (2026-09-29)


### Bug Fixes

* **desktop:** 构建脚本里的 Python 输出强制走 UTF-8，修发版构建失败 ([#79](https://github.com/14790897/handwriting-web/issues/79)) ([739803b](https://github.com/14790897/handwriting-web/commit/739803b5cfe6bc8db862a057d64eb80134894d0e))

# [1.32.0](https://github.com/14790897/handwriting-web/compare/v1.31.0...v1.32.0) (2026-09-29)


### Features

* add a Windows desktop build (Electron shell + packaged backend) ([#78](https://github.com/14790897/handwriting-web/issues/78)) ([1c01574](https://github.com/14790897/handwriting-web/commit/1c01574cab75e94cc5797591f278b6cf010379c6))

# [1.31.0](https://github.com/14790897/handwriting-web/compare/v1.30.1...v1.31.0) (2026-09-29)


### Features

* restructure home page into a top action bar and three columns ([#77](https://github.com/14790897/handwriting-web/issues/77)) ([890eb98](https://github.com/14790897/handwriting-web/commit/890eb985c3e7a59db4cc4bd782604e394a9192ce)), closes [#0056b3](https://github.com/14790897/handwriting-web/issues/0056b3) [#003d73](https://github.com/14790897/handwriting-web/issues/003d73)

## [1.30.1](https://github.com/14790897/handwriting-web/compare/v1.30.0...v1.30.1) (2026-09-29)


### Performance Improvements

* shrink PDF exports by lowering the embedded JPEG quality ([#61](https://github.com/14790897/handwriting-web/issues/61)) ([45c9f9e](https://github.com/14790897/handwriting-web/commit/45c9f9e77ab3d3bc5fb1821f7754b00ca70fb833))

# [1.30.0](https://github.com/14790897/handwriting-web/compare/v1.29.0...v1.30.0) (2026-09-29)


### Features

* add one-click Chinese letter formatting ([#67](https://github.com/14790897/handwriting-web/issues/67)) ([f41b350](https://github.com/14790897/handwriting-web/commit/f41b350ca7be56c5f4595509058e3980a363c611)), closes [#007](https://github.com/14790897/handwriting-web/issues/007) [#0056b3](https://github.com/14790897/handwriting-web/issues/0056b3) [#003d73](https://github.com/14790897/handwriting-web/issues/003d73)

# [1.29.0](https://github.com/14790897/handwriting-web/compare/v1.28.0...v1.29.0) (2026-07-28)


### Features

* add a persistent built-in letter preset ([#68](https://github.com/14790897/handwriting-web/issues/68)) ([af7f063](https://github.com/14790897/handwriting-web/commit/af7f063b37b43f2116e646a6a2e5e0ff6ce8f78d))

# [1.28.0](https://github.com/14790897/handwriting-web/compare/v1.27.2...v1.28.0) (2026-07-28)


### Features

* add manual page breaks and right-aligned lines ([#66](https://github.com/14790897/handwriting-web/issues/66)) ([3bcc098](https://github.com/14790897/handwriting-web/commit/3bcc098e770efb30a7b756ce29c2192983f7e3b0))

## [1.27.2](https://github.com/14790897/handwriting-web/compare/v1.27.1...v1.27.2) (2026-07-27)


### Bug Fixes

* remember full preview preference ([#65](https://github.com/14790897/handwriting-web/issues/65)) ([90b79dd](https://github.com/14790897/handwriting-web/commit/90b79dd89a69eaf2d96332a5aa06ad9dd5c495ea))

## [1.27.1](https://github.com/14790897/handwriting-web/compare/v1.27.0...v1.27.1) (2026-07-27)


### Bug Fixes

* prevent closing punctuation from starting a line ([#64](https://github.com/14790897/handwriting-web/issues/64)) ([0aaff84](https://github.com/14790897/handwriting-web/commit/0aaff84fecc6904a5d0c5acc96615e8a249cf0bd))

# [1.27.0](https://github.com/14790897/handwriting-web/compare/v1.26.0...v1.27.0) (2026-05-30)


### Features

* add SW update prompt and optimize caching strategy ([6a0feab](https://github.com/14790897/handwriting-web/commit/6a0feab456d1c7e53d37b4e9925a6619b16b22ec))

# [1.26.0](https://github.com/14790897/handwriting-web/compare/v1.25.2...v1.26.0) (2026-04-25)


### Features

* integrate PWA support with Workbox and remove legacy service worker ([fc83a58](https://github.com/14790897/handwriting-web/commit/fc83a58261337622e558a33818e5877401381414))

## [1.25.2](https://github.com/14790897/handwriting-web/compare/v1.25.1...v1.25.2) (2026-04-24)


### Bug Fixes

* update URLs to point to the new domain for the handwriting generation site ([e761196](https://github.com/14790897/handwriting-web/commit/e7611969ec86a0bbf86c2ec2c15ea37cb9814634))

## [1.25.1](https://github.com/14790897/handwriting-web/compare/v1.25.0...v1.25.1) (2026-04-22)


### Bug Fixes

* ensure SPA entry file is not cached for latest resource indexing ([9c7e02e](https://github.com/14790897/handwriting-web/commit/9c7e02e46cafc16ead85219233155db927309210))

# [1.25.0](https://github.com/14790897/handwriting-web/compare/v1.24.0...v1.25.0) (2026-04-22)


### Features

* add axios-retry for automatic request retries on network errors ([6298968](https://github.com/14790897/handwriting-web/commit/6298968593935f8a0fbdc81524893e5e18fef214))

# [1.24.0](https://github.com/14790897/handwriting-web/compare/v1.23.0...v1.24.0) (2026-04-21)


### Features

* add conditional rendering for preview header based on image availability ([fc83555](https://github.com/14790897/handwriting-web/commit/fc83555ddac9068019568d458756b55107cd6ab9))

# [1.23.0](https://github.com/14790897/handwriting-web/compare/v1.22.0...v1.23.0) (2026-04-21)


### Features

* replace alert messages with Swal toast notifications for improved user experience ([23f3427](https://github.com/14790897/handwriting-web/commit/23f34279cf0f0329ba45a2d328a9e31f0e69a7a5))

# [1.22.0](https://github.com/14790897/handwriting-web/compare/v1.21.1...v1.22.0) (2026-04-21)


### Features

* add BookSplash component with splash animation and user interaction ([2aebc96](https://github.com/14790897/handwriting-web/commit/2aebc966f12fe168c56207fe67dc6e88d226ed9f))

## [1.21.1](https://github.com/14790897/handwriting-web/compare/v1.21.0...v1.21.1) (2026-04-18)


### Bug Fixes

* 类型判断错误，导致图片参数无法识别 ([1b35ce8](https://github.com/14790897/handwriting-web/commit/1b35ce8498178cae25e090dde01d88a24a15e86b))

# [1.21.0](https://github.com/14790897/handwriting-web/compare/v1.20.4...v1.21.0) (2026-04-18)


### Features

* add custom 422 error response for improved field validation feedback ([7e073d3](https://github.com/14790897/handwriting-web/commit/7e073d31c51184890e82691effda2ccbde31c4de))

## [1.20.4](https://github.com/14790897/handwriting-web/compare/v1.20.3...v1.20.4) (2026-04-18)


### Bug Fixes

* sw 有网 → 用最新代码，同时写入缓存 → 离线 → 用缓存兜底 , 解决了更新后用户无法使用新页面的问题 ([5368cd4](https://github.com/14790897/handwriting-web/commit/5368cd489805cc512518da26e92ab1c9458eea50))

## [1.20.3](https://github.com/14790897/handwriting-web/compare/v1.20.2...v1.20.3) (2026-04-17)


### Bug Fixes

* enhance PWA install prompt handling to remember user dismissal ([17a100f](https://github.com/14790897/handwriting-web/commit/17a100f9f3dac991256c75448ff996177c4a75d1))

## [1.20.2](https://github.com/14790897/handwriting-web/compare/v1.20.1...v1.20.2) (2026-04-17)


### Bug Fixes

* update Sentry integration to remove middleware type specification ([ad9dc1a](https://github.com/14790897/handwriting-web/commit/ad9dc1afdb1be11082b5c3a8382e9150412dbf4b))

## [1.20.1](https://github.com/14790897/handwriting-web/compare/v1.20.0...v1.20.1) (2026-04-17)


### Bug Fixes

* update Sentry integration to use ASGI middleware type ([8ab319f](https://github.com/14790897/handwriting-web/commit/8ab319f74403de08301943dcd0fcb633a433a731))

# [1.20.0](https://github.com/14790897/handwriting-web/compare/v1.19.0...v1.20.0) (2026-04-17)


### Features

* refactor GenerateHandwritingParams and add form dependency generator ([20991ad](https://github.com/14790897/handwriting-web/commit/20991ad8975f6915f6b744115b19d951cc5a09e6))

# [1.19.0](https://github.com/14790897/handwriting-web/compare/v1.18.4...v1.19.0) (2026-04-17)


### Bug Fixes

* use run_in_threadpool for handwrite and generate_pdf to improve concurrency ([26ab988](https://github.com/14790897/handwriting-web/commit/26ab988475be0caab17182c74e92e02b378a45d9))
* 格式验证错误 ([96ab634](https://github.com/14790897/handwriting-web/commit/96ab634811267223303914aa7ee988e74e836bca))


### Features

* add queue management for handwriting generation with active task count and user feedback and semaphore ([f93ee91](https://github.com/14790897/handwriting-web/commit/f93ee91e2f8f4d47a12debecfc4ea14be6dc45b4))
* implement SQLite task storage for cross-process task management ([f02e50b](https://github.com/14790897/handwriting-web/commit/f02e50b11177cae5de075a565d4aa04b862b138b))
* implement task management for handwriting generation with WebSocket support ([b4a8259](https://github.com/14790897/handwriting-web/commit/b4a82591ec4493becb1efa93308a22482cd8f618))

## [1.18.4](https://github.com/14790897/handwriting-web/compare/v1.18.3...v1.18.4) (2026-03-11)


### Bug Fixes

* Failed to execute 'put' on 'Cache': Request method 'POST' is unsupported ([6dbbf73](https://github.com/14790897/handwriting-web/commit/6dbbf732e6f7fbfc518641a95f64432428c5ee2a))

## [1.18.3](https://github.com/14790897/handwriting-web/compare/v1.18.2...v1.18.3) (2026-02-09)


### Bug Fixes

* clean up temp directory PDF files ([1a48070](https://github.com/14790897/handwriting-web/commit/1a4807081e85488a02dfad66388d2302015c1d73)), closes [#56](https://github.com/14790897/handwriting-web/issues/56)

## [1.18.2](https://github.com/14790897/handwriting-web/compare/v1.18.1...v1.18.2) (2025-12-26)


### Bug Fixes

* update exposed port from 5000 to 5005 in Dockerfile ([e07b8c7](https://github.com/14790897/handwriting-web/commit/e07b8c7a13cfdad97c577327685fdc1d54538e1a))

## [1.18.1](https://github.com/14790897/handwriting-web/compare/v1.18.0...v1.18.1) (2025-12-26)


### Bug Fixes

* update gunicorn binding port from 5000 to 5005 in Dockerfile ([c55a7c0](https://github.com/14790897/handwriting-web/commit/c55a7c029d5ebca53f264d39deae6cfe3859bee7))

# [1.18.0](https://github.com/14790897/handwriting-web/compare/v1.17.1...v1.18.0) (2025-12-26)


### Features

* add multi-platform support for frontend Docker images in GitHub Actions workflow ([dadcc22](https://github.com/14790897/handwriting-web/commit/dadcc2208d605d316807e7bb64140250c58754f5))

## [1.17.1](https://github.com/14790897/handwriting-web/compare/v1.17.0...v1.17.1) (2025-12-26)


### Bug Fixes

* update backend port to 5005 in app.py, docker-compose.yml, and nginx.conf ([a9bf448](https://github.com/14790897/handwriting-web/commit/a9bf4488d8e30db5b36140f229686c4e1d7ef60c))

# [1.17.0](https://github.com/14790897/handwriting-web/compare/v1.16.0...v1.17.0) (2025-12-26)


### Features

* sync font assets and update docker-compose configuration ([535170d](https://github.com/14790897/handwriting-web/commit/535170deb0c4c5270d4bfd7d0df2b62e29dfba68))

# [1.16.0](https://github.com/14790897/handwriting-web/compare/v1.15.2...v1.16.0) (2025-12-26)


### Features

* chatwoot客服 ([26f23cf](https://github.com/14790897/handwriting-web/commit/26f23cf06019a91ed894ea1d6549864f86af2bc2))

## [1.15.2](https://github.com/14790897/handwriting-web/compare/v1.15.1...v1.15.2) (2025-12-26)


### Bug Fixes

* 将字体文件直接放入后端镜像 ([4bfe2c1](https://github.com/14790897/handwriting-web/commit/4bfe2c1a068d8aa92a5fe9620635552f17be9b55))

## [1.15.1](https://github.com/14790897/handwriting-web/compare/v1.15.0...v1.15.1) (2025-12-26)


### Bug Fixes

* update backend port mappings in docker-compose and nginx configuration ([c9864cd](https://github.com/14790897/handwriting-web/commit/c9864cd00b912324b9817b21685582cb93dabd76))

# [1.15.0](https://github.com/14790897/handwriting-web/compare/v1.14.0...v1.15.0) (2025-12-26)


### Features

* add full preview toggle for development environment in HomeView ([bc4afd4](https://github.com/14790897/handwriting-web/commit/bc4afd45ded75fd201565e97ac0e59db15aff414))

# [1.14.0](https://github.com/14790897/handwriting-web/compare/v1.13.4...v1.14.0) (2025-12-26)


### Features

* add environment-based preview mode ([813406f](https://github.com/14790897/handwriting-web/commit/813406fbbb2bb0bffb2441b48be9f7f886936127))
* implement multi-page preview and update backend port to 5001 ([bc54039](https://github.com/14790897/handwriting-web/commit/bc540393298f863c6cb4e9265933528c03cddad5))
* 实现多页预览模式并优化环境配置 ([1d494fb](https://github.com/14790897/handwriting-web/commit/1d494fbe6c6a843d575df33a9cc2fb355be1b640))

## [1.13.4](https://github.com/14790897/handwriting-web/compare/v1.13.3...v1.13.4) (2025-12-09)


### Bug Fixes

* 下载pandoc ([90a3f31](https://github.com/14790897/handwriting-web/commit/90a3f31f869ceca74e9ab76065b320625bc502fe))

## [1.13.3](https://github.com/14790897/handwriting-web/compare/v1.13.2...v1.13.3) (2025-12-09)


### Bug Fixes

* install pandoc ([e6497c3](https://github.com/14790897/handwriting-web/commit/e6497c33078d39d7f16373d3a52dcc1a511a7a27))

## [1.13.2](https://github.com/14790897/handwriting-web/compare/v1.13.1...v1.13.2) (2025-12-05)


### Bug Fixes

* 镜像过时 ([91bd115](https://github.com/14790897/handwriting-web/commit/91bd1156f151e2a934c4809fddb7790cedd203cf))

## [1.13.1](https://github.com/14790897/handwriting-web/compare/v1.13.0...v1.13.1) (2025-09-18)


### Bug Fixes

* seo ([106dd90](https://github.com/14790897/handwriting-web/commit/106dd908fd613f6fde2a1b06271456c89174bd1e))

# [1.13.0](https://github.com/14790897/handwriting-web/compare/v1.12.0...v1.13.0) (2025-07-12)


### Features

* text统一命名 ([0b92dc2](https://github.com/14790897/handwriting-web/commit/0b92dc25684aec61b1023716b7d67df21da5a20c))

# [1.12.0](https://github.com/14790897/handwriting-web/compare/v1.11.1...v1.12.0) (2025-07-12)


### Features

* 一键启动tasks.json ([bedde2b](https://github.com/14790897/handwriting-web/commit/bedde2b7e2a3fa6f19e92d06a7d604134ab415de))

## [1.11.1](https://github.com/14790897/handwriting-web/compare/v1.11.0...v1.11.1) (2025-07-08)


### Bug Fixes

* 响应式 ([caed098](https://github.com/14790897/handwriting-web/commit/caed09833a3ea65d102f01b70e04b34977116676))

# [1.11.0](https://github.com/14790897/handwriting-web/compare/v1.10.3...v1.11.0) (2025-07-08)


### Features

* cooldown ([04884d2](https://github.com/14790897/handwriting-web/commit/04884d2eba610d48ee6475c9c2d7fb2daf81fa24))

## [1.10.3](https://github.com/14790897/handwriting-web/compare/v1.10.2...v1.10.3) (2025-07-08)


### Bug Fixes

* rm zip ([ee944c8](https://github.com/14790897/handwriting-web/commit/ee944c8c207ec95a65fa198157df099c8ae9a5af))

## [1.10.2](https://github.com/14790897/handwriting-web/compare/v1.10.1...v1.10.2) (2025-07-08)


### Bug Fixes

* 截断 ([054003f](https://github.com/14790897/handwriting-web/commit/054003f93729dedb63f115ab5341b3e0e425ff0e))

## [1.10.1](https://github.com/14790897/handwriting-web/compare/v1.10.0...v1.10.1) (2025-07-08)


### Bug Fixes

* 后端清理文件失败 ([7b97483](https://github.com/14790897/handwriting-web/commit/7b97483a11aa42b45a2fa8abe2c3c150ec5f7569))

# [1.10.0](https://github.com/14790897/handwriting-web/compare/v1.9.0...v1.10.0) (2025-07-08)


### Features

* 主站最多一次十页 ([25bad47](https://github.com/14790897/handwriting-web/commit/25bad4771f53b4960c789eb40e85a5cce8a218cf))

# [1.9.0](https://github.com/14790897/handwriting-web/compare/v1.8.0...v1.9.0) (2025-07-08)


### Features

* pwa ([cfe12ad](https://github.com/14790897/handwriting-web/commit/cfe12ad0215ea1eb3c33564d30c7974edb4cbb66))

# [1.8.0](https://github.com/14790897/handwriting-web/compare/v1.7.2...v1.8.0) (2025-07-08)


### Features

* icon manifest ([d96989e](https://github.com/14790897/handwriting-web/commit/d96989e649e0a7524ae9d3d8fa3045c4486bd1c6))

## [1.7.2](https://github.com/14790897/handwriting-web/compare/v1.7.1...v1.7.2) (2025-07-07)


### Bug Fixes

* 容器目录挂载 ([7921a79](https://github.com/14790897/handwriting-web/commit/7921a793ff6fed75a1d924f956035a2e6d810bf7))

## [1.7.1](https://github.com/14790897/handwriting-web/compare/v1.7.0...v1.7.1) (2025-07-07)


### Bug Fixes

* 404 not found because nginx rule ([a95d3af](https://github.com/14790897/handwriting-web/commit/a95d3afb9a559c5d23be06abc28dddbd03e25042))

# [1.7.0](https://github.com/14790897/handwriting-web/compare/v1.6.0...v1.7.0) (2025-06-19)


### Features

* seo ([1018480](https://github.com/14790897/handwriting-web/commit/1018480968dcebbb1461b2f4121473549ea26564))

# [1.6.0](https://github.com/14790897/handwriting-web/compare/v1.5.3...v1.6.0) (2025-05-27)


### Features

* 增加arm平台构建 ([5012446](https://github.com/14790897/handwriting-web/commit/50124467831188cb5b116230de1347dabf17fcfe))

## [1.5.3](https://github.com/14790897/handwriting-web/compare/v1.5.2...v1.5.3) (2025-05-27)


### Bug Fixes

* pdf图片大小应该为原图格式 ([e28383d](https://github.com/14790897/handwriting-web/commit/e28383d411a254fccfdfd434ed1a1aa7c440e181))

## [1.5.2](https://github.com/14790897/handwriting-web/compare/v1.5.1...v1.5.2) (2025-02-19)


### Bug Fixes

* 防止邮件重复发送，以及提示免费 ([3dad59c](https://github.com/14790897/handwriting-web/commit/3dad59cfb5697610bb26c9f256d4c4eea5f62343))

## [1.5.1](https://github.com/14790897/handwriting-web/compare/v1.5.0...v1.5.1) (2025-02-15)


### Bug Fixes

* 重置时不清空text ([c7aac8b](https://github.com/14790897/handwriting-web/commit/c7aac8bbdd2e9097525aac480a94348c7f40c668))

# [1.5.0](https://github.com/14790897/handwriting-web/compare/v1.4.0...v1.5.0) (2025-02-14)


### Bug Fixes

*  反馈邮件发送地址 ([e2f906d](https://github.com/14790897/handwriting-web/commit/e2f906d6e60ed88b22b33cc4d468e858af0abbd7))
* clarity不能有报错才能运行 ([75760a1](https://github.com/14790897/handwriting-web/commit/75760a13e9a8a0d13bcd02cc23d5b8e683361ba1))
* clartity需要两个脚本开启 ([fb78b2e](https://github.com/14790897/handwriting-web/commit/fb78b2ec20d7489d50384e0e7e219cfd66609b1b))
* seo ([8c551f0](https://github.com/14790897/handwriting-web/commit/8c551f0fb959cc95aad92f5a6c23f117f66c4263))
* version update ([80f7ad0](https://github.com/14790897/handwriting-web/commit/80f7ad0f97cd3fb2cc59b845ae24eb06a7e01a41))
* 一个日志格式化错误 ([aee6b20](https://github.com/14790897/handwriting-web/commit/aee6b206402e3795399f0c1e3b3bb9f03bfabca8))
* 不支持doc文件 ([6b0864a](https://github.com/14790897/handwriting-web/commit/6b0864ad0af49e892647a542af95a243aac5de17))
* 依赖冲突 ([325a5b9](https://github.com/14790897/handwriting-web/commit/325a5b92eb6670a1839ffc3fcd4ec88cf1c6d43d))
* 依赖问题 ([84d6d8d](https://github.com/14790897/handwriting-web/commit/84d6d8d9f325ee4f4764fe2014ddbe4c2db3d41e))
* 修复alpha通道问题 ([c8c6f43](https://github.com/14790897/handwriting-web/commit/c8c6f43738e61b47c37662fa5a261b74f997e4dc))
* 完成任务后删除文件还有减少内存消耗 ([2bc6253](https://github.com/14790897/handwriting-web/commit/2bc6253ffe6b09d637a7103199b3bfa3391a3ee8))
* 延长超时时间 ([e6acd5a](https://github.com/14790897/handwriting-web/commit/e6acd5a1373bf5236e7e108f5519ce491b21f654))
* 文件删除冲突 ([8f7cc6a](https://github.com/14790897/handwriting-web/commit/8f7cc6a47d0c75b36fc71983771096315497bea3))
* 生成环境用hash ([52c650f](https://github.com/14790897/handwriting-web/commit/52c650fce13662e37b154d7d43830aa455453393))
* 错误显示 ([bf0080f](https://github.com/14790897/handwriting-web/commit/bf0080fdec4783e7aec8a114725b84e4503dacc5))


### Features

* CPU usage限制，字数限制 ([af9e8e1](https://github.com/14790897/handwriting-web/commit/af9e8e1d3875bbd0c39d5874000e230cf321a876))
* og  tc ([e3a22b9](https://github.com/14790897/handwriting-web/commit/e3a22b9aa6517c972ca2c50c884123f8ac15c994))
* seo ([f25f7a3](https://github.com/14790897/handwriting-web/commit/f25f7a3452dc99b1e2372bb45f40fbb9bdc9643b))
* 取消预览文本长度限制 ([8dea082](https://github.com/14790897/handwriting-web/commit/8dea0828e9fc6b0a949c5ae942b57ab0829f7fc7))
* 增加介绍页面 ([6412fc9](https://github.com/14790897/handwriting-web/commit/6412fc97d19ba5fedf879aac486672d9ef5275e6))
* 增加重置设置按钮 ([4137f91](https://github.com/14790897/handwriting-web/commit/4137f9136c77c3d1215637473f4eb1660ac0efdd))
* 字体大小检查 ([024eefe](https://github.com/14790897/handwriting-web/commit/024eefe241c259665be06926f0a0d08e4b61fa4d))
* 对上传的图像去除第四通道 ([fea1846](https://github.com/14790897/handwriting-web/commit/fea1846ffe4ecc05c9fca0f8dc08158bab74dd58))
* 文件读取报错处理 ([8c25b53](https://github.com/14790897/handwriting-web/commit/8c25b53adec5f90b71ea5811322a08d907d1eb54))
* 读取docx文件时保留原始格式 ([90fe128](https://github.com/14790897/handwriting-web/commit/90fe128f86d5b80c5cf79b57aeca4527eb39218d))
