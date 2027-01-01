//! Headless UNIX command-line frontend for Panache's offline pen-plotter engine.
//!
//! Reads Markdown/LaTeX from stdin (or `--input`) and writes deterministic
//! `panache-plotter` v1 JSON, offline GRBL/Marlin G-code, HP-GL, 1:1 mm SVG,
//! or WriterStudio `.wsproj` directly to stdout (or `--output`) without
//! starting a GUI, HTTP daemon, or touching serial/USB hardware.

mod diagram_prep;
mod html_preview;
mod prep;
mod profiles;

use handwriting_core::{
    Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest, document,
    writerstudio::{
        self, CalibrationSpec, Compensation, DxfConfig, GcodeConfig, GcodeMode, GcodeOrigin,
        GcodeProgress, HpglConfig, Mode, MultiPenMode, Options, PenLift, ServoDialect, StrokeRange,
        SvgGrouping, TwoPointAlign,
    },
};
use std::{
    env,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{self, ExitCode},
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_INPUT_BYTES: u64 = 4 * 1024 * 1024;
const MAX_FONT_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OutputFormat {
    Json,
    Gcode,
    FrameGcode,
    FramePauseGcode,
    Hpgl,
    FrameHpgl,
    Svg,
    Dxf,
    Wsproj,
    Html,
}

#[derive(Debug)]
struct Cli {
    help: bool,
    version: bool,
    list_papers: bool,
    list_profiles: bool,
    profile: Option<String>,
    resolved_profile: Option<&'static str>,
    inspect: bool,
    pen_layers: bool,
    paper: Option<String>,
    input: Option<PathBuf>,
    output: Option<PathBuf>,
    output_set: bool,
    out_dir: Option<PathBuf>,
    font: Option<PathBuf>,
    fallback_fonts: Vec<PathBuf>,
    calibration: bool,
    raw: bool,
    hand_drawn_tables: bool,
    format: OutputFormat,
    format_set: bool,
    width_mm: f64,
    width_set: bool,
    height_mm: Option<f64>,
    pen_mm: f64,
    layout: LayoutStyle,
    layout_set: bool,
    font_size: f32,
    font_size_set: bool,
    font_size_mm: Option<f64>,
    line_spacing: Option<f32>,
    line_spacing_mm: Option<f64>,
    margin_mm: Option<[f64; 4]>,
    first_line_y_mm: Option<f64>,
    ruled: bool,
    grid: bool,
    grid_cell_mm: Option<f64>,
    first_line_indent: bool,
    seed: u64,
    mode: Mode,
    compensation: Compensation,
    page: Option<usize>,
    all_pages: bool,
    stroke_range: Option<StrokeRange>,
    svg_grouping: SvgGrouping,
    svg_grouping_set: bool,
    dxf_guides: bool,
    max_segment_mm: Option<f64>,
    origin: GcodeOrigin,
    origin_set: bool,
    offset_mm: [f64; 2],
    offset_set: bool,
    angle_deg: f64,
    angle_set: bool,
    two_point_align: Option<TwoPointAlign>,
    servo_lift: bool,
    lift_set: bool,
    servo_dialect: ServoDialect,
    servo_dialect_set: bool,
    pen_up: Option<f64>,
    pen_down: Option<f64>,
    z_feed: Option<f64>,
    z_pressure_mm: Option<f64>,
    taper_mm: Option<f64>,
    servo_dwell_ms: Option<u16>,
    servo_pin: Option<u8>,
    draw_feed: Option<f64>,
    travel_feed: Option<f64>,
    accel: Option<f64>,
    no_corner_slowdown: bool,
    no_pen_carousel: bool,
    ink_color: Option<[u8; 3]>,
    merge_gap_mm: f64,
    dot_dwell_ms: u16,
    dot_dab: bool,
    pause_on_color: bool,
    pause_on_color_set: bool,
    bed_mm: Option<[f64; 2]>,
    park_mm: Option<[f64; 2]>,
    gcode_progress: GcodeProgress,
    gcode_progress_set: bool,
    velocity_cm_s: Option<u8>,
    hpgl_force: Option<u8>,
    stats: bool,
}

impl Default for Cli {
    fn default() -> Self {
        Self {
            help: false,
            version: false,
            list_papers: false,
            list_profiles: false,
            profile: None,
            resolved_profile: None,
            inspect: false,
            pen_layers: false,
            paper: None,
            input: None,
            output: None,
            output_set: false,
            out_dir: None,
            font: None,
            fallback_fonts: Vec::new(),
            calibration: false,
            raw: false,
            hand_drawn_tables: false,
            format: OutputFormat::Json,
            format_set: false,
            width_mm: 148.0,
            width_set: false,
            height_mm: None,
            pen_mm: 0.35,
            layout: LayoutStyle::Homework,
            layout_set: false,
            font_size: 34.0,
            font_size_set: false,
            font_size_mm: None,
            line_spacing: None,
            line_spacing_mm: None,
            margin_mm: None,
            first_line_y_mm: None,
            ruled: false,
            grid: false,
            grid_cell_mm: None,
            first_line_indent: false,
            seed: 42,
            mode: Mode::Hybrid,
            compensation: Compensation::Off,
            page: None,
            all_pages: false,
            stroke_range: None,
            svg_grouping: SvgGrouping::Blocks,
            svg_grouping_set: false,
            dxf_guides: false,
            max_segment_mm: None,
            origin: GcodeOrigin::BottomLeft,
            origin_set: false,
            offset_mm: [0.0, 0.0],
            offset_set: false,
            angle_deg: 0.0,
            angle_set: false,
            two_point_align: None,
            servo_lift: false,
            lift_set: false,
            servo_dialect: ServoDialect::GrblM3,
            servo_dialect_set: false,
            pen_up: None,
            pen_down: None,
            z_feed: None,
            z_pressure_mm: None,
            taper_mm: None,
            servo_dwell_ms: None,
            servo_pin: None,
            draw_feed: None,
            travel_feed: None,
            accel: None,
            no_corner_slowdown: false,
            no_pen_carousel: false,
            ink_color: None,
            merge_gap_mm: 0.0,
            dot_dwell_ms: 0,
            dot_dab: false,
            pause_on_color: false,
            pause_on_color_set: false,
            bed_mm: None,
            park_mm: None,
            gcode_progress: GcodeProgress::Off,
            gcode_progress_set: false,
            velocity_cm_s: None,
            hpgl_force: None,
            stats: false,
        }
    }
}

fn usage() -> &'static str {
    "\
panache-plot — Panache 无头写字机离线排版 CLI（纯离线生成，不连接串口/USB 硬件）

用法:
  panache-plot [选项]

输入与输出:
  -h, --help                         显示本帮助并退出
  -V, --version                      显示版本并退出
  --list-papers                      列出支持的纸张预设（均支持 -landscape 横向）并退出
  --list-profiles                    列出内置写字机机型预设（配合 -f json 输出 JSON）并退出
  -i, --input <path|->               输入 Markdown/LaTeX/.docx/.pdf 文件（默认 -，读取 stdin）
  -o, --output <path|->              输出路径（默认 -，写入 stdout，无杂讯日志）
  --out-dir <dir>                    单次排版批量导出全部页面到目录（含 manifest.json；不可与 -o / --page 联用）
  --pen-layers                       配合 --out-dir（仅 gcode/hpgl/svg/dxf）按笔色拆分为独立单笔文件
  --inspect                          仅输出不含顶点的轻量 JSON 预检摘要（页数、笔色、行程、包围盒、耗时与靶标）
  --font <path>                      主字库路径（.ttf/.otf/.svg 单线字体；非标定模式必填）
  --fallback-font <path>             回退字库路径，可重复指定（如为 .svg 单线字挂载中文字库）
  --raw                              跳过 Markdown/LaTeX 预处理，按引擎内部标记或文档提取原文直传
  --calibration                      生成纯矢量四分区硬件标定样张（无需 --font）
  --stats                            将笔画数、预估耗时及标定靶标坐标输出至 stderr

版面与轨迹:
  -f, --format <fmt>                 json | gcode | frame-gcode | frame-pause-gcode | hpgl | frame-hpgl | svg | dxf | wsproj | html
                                     （dxf 为零依赖 1:1 mm AutoCAD DXF R12 AC1009；html 为离线 HTML5 交互回放与续写定位器）
  --profile <preset>                 内置机型预设（writerstudio-z | eleksdraw-servo | idraw-grbl | corexy-marlin | klipper-pen | axidraw-svg | hp7475a；显式参数始终优先）
  --paper <preset>                   标准纸张预设（如 a4、a5、a5-landscape、letter；显式宽高优先）
  --width-mm <f64>                   纸张物理宽度 mm（默认 148）
  --height-mm <f64>                  纸张物理高度 mm（可选，默认匹配标准竖版如 148→210 A5，否则 width×√2）
  --pen-mm <f64>                     笔尖直径 mm（默认 0.35）
  --ink-color <color>                默认墨色（#RRGGBB/#RGB 或 black/red/blue/green/orange/purple/brown/gray）
  --layout <standard|homework>       排版样式（默认 homework）
  --font-size <f32>                  基础字号 px（默认 34；与 --font-size-mm 互斥）
  --font-size-mm <f64>               物理字号 mm（1.5..=60；自适应高分辨率画布并保持精确纸张比例）
  --line-spacing <f32>               行距 px（可选，默认 round(font_size × 1.85)；与 --line-spacing-mm 互斥）
  --line-spacing-mm <f64>            物理行距 mm（2..=100；单用时按 ÷1.85 自动推导物理字号）
  --margin-mm <m|v,h|t,r,b,l>        物理页边距 mm（单项/纵横两项/上右下左四项，各 0..=200）
  --first-line-y-mm <f64>            第 1 条横线距纸顶 mm（2..=260；自动启用 --ruled，覆盖上边距为 首行−行距）
  --ruled                            启用横线信纸参考辅助线
  --grid                             启用方格稿纸等距排版与参考方格线（默认格距 8 mm，可用 --grid-cell-mm 修改）
  --grid-cell-mm <f64>               方格稿纸正方形格距 mm（2..=50，自动启用 --grid；锁定字号与行列距）
  --first-line-indent                段首空两格（缩进 2 个汉字格宽）
  --hand-drawn-tables                为表格边框启用手绘自然微抖动
  --seed <u64>                       确定性随机种子（默认 42）
  --mode <hybrid|centerline>         轨迹提取模式（默认 hybrid）
  --compensation <off|light|full|pressure>  笔宽补偿等级（默认 off；pressure 导出逐点笔宽 widths）
  --page <N>                         导出指定页码（1-based，单页格式默认 1）
  --all-pages                        导出全部页面（仅支持 json、wsproj 与 html，或配合 --out-dir）
  --stroke-range <START..[END]>      单页 1-based 闭区间笔画切片续写（如 451..、100..300 或 ..100；不可与 --all-pages / --out-dir 联用）

格式与机床选项:
  --svg-grouping <g>                 blocks | by-color | by-kind | axidraw | preview（默认 blocks）
  --dxf-guides                       在 DXF R12 的 0_GUIDE（ACI 8）层附加纸张外框与参考横线（仅 dxf；配合 --pen-layers 时每份单笔 .dxf 均附带）
  --max-segment-mm <f64>             JSON/DXF 等弧长细分步长 mm（0.1..=50，适配 SCARA/连杆臂）
  --origin <bottom-left|top-left>    G-code/HP-GL/DXF 坐标原点（默认 bottom-left）
  --offset-mm <dx,dy>                G-code/HP-GL/DXF 平移偏移 mm（默认 0,0）
  --angle-deg <deg>                  G-code/HP-GL/DXF 纸张旋转角度（-180..=180）
  --two-point-align <8个数>          两点斜纸刚体对齐：pax,pay,pbx,pby,max,may,mbx,mby
  --lift <z|servo>                   G-code 抬笔机构（默认 z）
  --pen-up <f64>                     抬笔高度 mm（z）或整数脉宽/角度（servo，默认 3 / 30）
  --pen-down <f64>                   落笔高度 mm（z）或整数脉宽/角度（servo，默认 0 / 90，支持反向连杆）
  --z-feed <f64>                     Z 轴升降进给 mm/min（仅 --lift z，默认 600）
  --z-pressure-mm <f64>              弹簧笔附加下压行程 mm（仅 --lift z，默认 0）
  --taper-mm <f64>                   起收笔压感渐入渐出长度 mm（仅 --lift z，默认 0）
  --servo-dialect <d>                grbl-m3 | laser-m3-m5 | marlin-m280 | klipper-set-servo | grblhal-m68（仅 --lift servo，默认 grbl-m3）
  --servo-dwell-ms <u16>             舵机抬落笔停顿 ms（仅 --lift servo，默认 120）
  --servo-pin <u8>                   Marlin M280 P<pin> / grblHAL M68 E<port> 编号（仅 --lift servo，默认 0）
  --park-mm <X,Y>                    G-code/HP-GL 停靠/换笔坐标 mm（如 0,200，默认 0,0）
  --gcode-progress <p>               off | comments | m73 | lcd（默认 off；comments 兼容全部固件并 1:1 对应 --stroke-range；m73/lcd 面向 Marlin/Klipper/OctoPrint，勿发给原版 8 位 GRBL 1.1）
  --draw-feed <f64>                  落笔绘制进给 mm/min（默认 1800）
  --travel-feed <f64>                抬笔空程进给 mm/min（可选）
  --accel <f64>                      预估耗时加速度 mm/s²（默认 500）
  --no-corner-slowdown               关闭尖角减速
  --merge-gap-mm <f64>               微间隙接笔阈值 mm（0..=1，默认 0 关闭）
  --dot-dwell-ms <u16>               短点额外驻留 ms（0..=2000，默认 0）
  --dot-dab                          开放极短点画展开为 7 顶点微旋滚珠润墨轨迹（五格式通用）
  --pause-on-color                   G-code 多色分组并插入 M0 换笔暂停
  --no-pause-on-color                关闭 G-code 换笔暂停（覆盖预设默认的 --pause-on-color，恢复单笔连续输出）
  --bed-mm <W,H>                     机床行程前检上限 mm（如 210,297）
  --velocity-cm-s <u8>               HP-GL 笔速 VS 参数（1..=120 cm/s）
  --hpgl-force <u8>                  HP-GL 笔压 FS 参数（1..=8）
  --no-pen-carousel                  HP-GL 关闭 8 槽笔轮自动换笔，仅输出 SP1;

管道示例:
  panache-plot --calibration --format gcode --stats -o cal.gcode
  echo '$E = mc^2$' | panache-plot --font EMS.svg --fallback-font 霞鹜文楷.ttf --format svg | vpype read - stat

安全提示: 上机前请务必抬笔空程核对原点、纸张对齐、行程与抬落笔方向/脉宽。
"
}

fn next_value<I: Iterator<Item = String>>(args: &mut I, flag: &str) -> Result<String, String> {
    args.next()
        .ok_or_else(|| format!("参数 {flag} 缺少取值，请运行 panache-plot --help 查看用法"))
}

fn parse_path_arg(value: String) -> Option<PathBuf> {
    if value == "-" {
        None
    } else {
        Some(PathBuf::from(value))
    }
}

fn parse_pair_f64(s: &str, flag: &str, example: &str) -> Result<[f64; 2], String> {
    let (a, b) = s.split_once(',').ok_or_else(|| {
        format!("{flag} 格式须为两个逗号分隔数字（例如 {example}），实际收到: {s}")
    })?;
    let x = a
        .trim()
        .parse::<f64>()
        .map_err(|_| format!("{flag} 第一项不是有效数字: {a}"))?;
    let y = b
        .trim()
        .parse::<f64>()
        .map_err(|_| format!("{flag} 第二项不是有效数字: {b}"))?;
    Ok([x, y])
}

fn parse_two_point_align(s: &str) -> Result<TwoPointAlign, String> {
    let parts: Vec<&str> = s.split(',').collect();
    if parts.len() != 8 {
        return Err(format!(
            "--two-point-align 须包含 8 个逗号分隔数字（pax,pay,pbx,pby,max,may,mbx,mby），实际收到 {} 项",
            parts.len()
        ));
    }
    let mut vals = [0.0_f64; 8];
    for (i, raw) in parts.iter().enumerate() {
        let v: f64 = raw
            .trim()
            .parse()
            .map_err(|_| format!("--two-point-align 第 {} 项不是有效数字: {raw}", i + 1))?;
        if !v.is_finite() {
            return Err(format!(
                "--two-point-align 第 {} 项须为有限数字: {raw}",
                i + 1
            ));
        }
        vals[i] = v;
    }
    Ok(TwoPointAlign {
        paper_a: [vals[0], vals[1]],
        paper_b: [vals[2], vals[3]],
        machine_a: [vals[4], vals[5]],
        machine_b: [vals[6], vals[7]],
    })
}

fn parse_args<I: IntoIterator<Item = String>>(iter: I) -> Result<Cli, String> {
    let mut args = iter.into_iter();
    let mut cli = Cli::default();
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "-h" | "--help" => {
                cli.help = true;
                return Ok(cli);
            }
            "-V" | "--version" => {
                cli.version = true;
                return Ok(cli);
            }
            "--list-papers" => {
                cli.list_papers = true;
                return Ok(cli);
            }
            "--list-profiles" => {
                cli.list_profiles = true;
            }
            "--profile" => {
                cli.profile = Some(next_value(&mut args, &flag)?);
            }
            s if s.starts_with("--profile=") => {
                cli.profile = Some(s["--profile=".len()..].to_owned());
            }
            "--inspect" => cli.inspect = true,
            "--pen-layers" => cli.pen_layers = true,
            "--paper" => cli.paper = Some(next_value(&mut args, &flag)?),
            "-i" | "--input" => cli.input = parse_path_arg(next_value(&mut args, &flag)?),
            "-o" | "--output" => {
                cli.output = parse_path_arg(next_value(&mut args, &flag)?);
                cli.output_set = true;
            }
            "--out-dir" => cli.out_dir = Some(PathBuf::from(next_value(&mut args, &flag)?)),
            "--font" => cli.font = Some(PathBuf::from(next_value(&mut args, &flag)?)),
            "--fallback-font" => {
                cli.fallback_fonts
                    .push(PathBuf::from(next_value(&mut args, &flag)?));
            }
            "--calibration" => cli.calibration = true,
            "--raw" => cli.raw = true,
            "--ruled" => cli.ruled = true,
            "--grid" => cli.grid = true,
            "--grid-cell-mm" => {
                let v = next_value(&mut args, &flag)?;
                cli.grid_cell_mm = Some(
                    v.parse()
                        .map_err(|_| format!("--grid-cell-mm 不是有效数字: {v}"))?,
                );
                cli.grid = true;
            }
            s if s.starts_with("--grid-cell-mm=") => {
                let v = &s["--grid-cell-mm=".len()..];
                cli.grid_cell_mm = Some(
                    v.parse()
                        .map_err(|_| format!("--grid-cell-mm 不是有效数字: {v}"))?,
                );
                cli.grid = true;
            }
            "--first-line-indent" => cli.first_line_indent = true,
            "--hand-drawn-tables" => cli.hand_drawn_tables = true,
            "--dxf-guides" => cli.dxf_guides = true,
            "--all-pages" => cli.all_pages = true,
            "--dot-dab" => cli.dot_dab = true,
            "--pause-on-color" => {
                cli.pause_on_color = true;
                cli.pause_on_color_set = true;
            }
            "--no-pause-on-color" => {
                cli.pause_on_color = false;
                cli.pause_on_color_set = true;
            }
            "--no-corner-slowdown" => cli.no_corner_slowdown = true,
            "--no-pen-carousel" => cli.no_pen_carousel = true,
            "--stats" => cli.stats = true,
            "-f" | "--format" => {
                let v = next_value(&mut args, &flag)?;
                cli.format = match v.as_str() {
                    "json" => OutputFormat::Json,
                    "gcode" => OutputFormat::Gcode,
                    "frame-gcode" => OutputFormat::FrameGcode,
                    "frame-pause-gcode" => OutputFormat::FramePauseGcode,
                    "hpgl" => OutputFormat::Hpgl,
                    "frame-hpgl" => OutputFormat::FrameHpgl,
                    "svg" => OutputFormat::Svg,
                    "dxf" => OutputFormat::Dxf,
                    "wsproj" => OutputFormat::Wsproj,
                    "html" => OutputFormat::Html,
                    _ => {
                        return Err(format!(
                            "不支持的输出格式: {v}（可选: json, gcode, frame-gcode, frame-pause-gcode, hpgl, frame-hpgl, svg, dxf, wsproj, html）"
                        ));
                    }
                };
                cli.format_set = true;
            }
            "--width-mm" => {
                let v = next_value(&mut args, &flag)?;
                cli.width_mm = v
                    .parse()
                    .map_err(|_| format!("--width-mm 不是有效数字: {v}"))?;
                cli.width_set = true;
            }
            "--height-mm" => {
                let v = next_value(&mut args, &flag)?;
                cli.height_mm = Some(
                    v.parse()
                        .map_err(|_| format!("--height-mm 不是有效数字: {v}"))?,
                );
            }
            "--pen-mm" => {
                let v = next_value(&mut args, &flag)?;
                cli.pen_mm = v
                    .parse()
                    .map_err(|_| format!("--pen-mm 不是有效数字: {v}"))?;
            }
            "--ink-color" => {
                let v = next_value(&mut args, &flag)?;
                cli.ink_color = Some(prep::parse_pen_color(&v).ok_or_else(|| {
                    format!(
                        "--ink-color 不是有效笔色: {v}（支持 #RRGGBB/#RGB 或 black/red/blue/green/orange/purple/brown/gray）"
                    )
                })?);
            }
            "--layout" => {
                let v = next_value(&mut args, &flag)?;
                cli.layout = match v.as_str() {
                    "standard" => LayoutStyle::Standard,
                    "homework" => LayoutStyle::Homework,
                    _ => return Err(format!("--layout 仅支持 standard 或 homework，收到: {v}")),
                };
                cli.layout_set = true;
            }
            "--font-size" => {
                let v = next_value(&mut args, &flag)?;
                cli.font_size = v
                    .parse()
                    .map_err(|_| format!("--font-size 不是有效数字: {v}"))?;
                cli.font_size_set = true;
            }
            "--font-size-mm" => {
                let v = next_value(&mut args, &flag)?;
                cli.font_size_mm = Some(
                    v.parse()
                        .map_err(|_| format!("--font-size-mm 不是有效数字: {v}"))?,
                );
            }
            "--line-spacing" => {
                let v = next_value(&mut args, &flag)?;
                cli.line_spacing = Some(
                    v.parse()
                        .map_err(|_| format!("--line-spacing 不是有效数字: {v}"))?,
                );
            }
            "--line-spacing-mm" => {
                let v = next_value(&mut args, &flag)?;
                cli.line_spacing_mm = Some(
                    v.parse()
                        .map_err(|_| format!("--line-spacing-mm 不是有效数字: {v}"))?,
                );
            }
            "--margin-mm" => {
                cli.margin_mm = Some(parse_margins_mm(&next_value(&mut args, &flag)?)?);
            }
            "--first-line-y-mm" => {
                let v = next_value(&mut args, &flag)?;
                cli.first_line_y_mm = Some(
                    v.parse()
                        .map_err(|_| format!("--first-line-y-mm 不是有效数字: {v}"))?,
                );
            }
            "--seed" => {
                let v = next_value(&mut args, &flag)?;
                cli.seed = v.parse().map_err(|_| format!("--seed 不是有效整数: {v}"))?;
            }
            "--mode" => {
                let v = next_value(&mut args, &flag)?;
                cli.mode = match v.as_str() {
                    "hybrid" => Mode::Hybrid,
                    "centerline" => Mode::Centerline,
                    _ => return Err(format!("--mode 仅支持 hybrid 或 centerline，收到: {v}")),
                };
            }
            "--compensation" => {
                let v = next_value(&mut args, &flag)?;
                cli.compensation = match v.as_str() {
                    "off" => Compensation::Off,
                    "light" => Compensation::Light,
                    "full" => Compensation::Full,
                    "pressure" => Compensation::Pressure,
                    _ => {
                        return Err(format!(
                            "--compensation 仅支持 off、light、full 或 pressure，收到: {v}"
                        ));
                    }
                };
            }
            "--page" => {
                let v = next_value(&mut args, &flag)?;
                let p: usize = v
                    .parse()
                    .map_err(|_| format!("--page 不是有效正整数: {v}"))?;
                if p == 0 {
                    return Err("--page 须从 1 开始".to_owned());
                }
                cli.page = Some(p);
            }
            "--stroke-range" => {
                cli.stroke_range = Some(StrokeRange::parse(&next_value(&mut args, &flag)?)?);
            }
            "--svg-grouping" => {
                let v = next_value(&mut args, &flag)?;
                cli.svg_grouping = match v.as_str() {
                    "blocks" => SvgGrouping::Blocks,
                    "by-color" => SvgGrouping::ByColor,
                    "by-kind" => SvgGrouping::ByKind,
                    "axidraw" => SvgGrouping::Axidraw,
                    "preview" => SvgGrouping::Preview,
                    _ => {
                        return Err(format!(
                            "--svg-grouping 仅支持 blocks、by-color、by-kind、axidraw 或 preview，收到: {v}"
                        ));
                    }
                };
                cli.svg_grouping_set = true;
            }
            "--max-segment-mm" => {
                let v = next_value(&mut args, &flag)?;
                cli.max_segment_mm = Some(
                    v.parse()
                        .map_err(|_| format!("--max-segment-mm 不是有效数字: {v}"))?,
                );
            }
            "--origin" => {
                let v = next_value(&mut args, &flag)?;
                cli.origin = match v.as_str() {
                    "bottom-left" => GcodeOrigin::BottomLeft,
                    "top-left" => GcodeOrigin::TopLeft,
                    _ => {
                        return Err(format!(
                            "--origin 仅支持 bottom-left 或 top-left，收到: {v}"
                        ));
                    }
                };
                cli.origin_set = true;
            }
            "--offset-mm" => {
                cli.offset_mm =
                    parse_pair_f64(&next_value(&mut args, &flag)?, "--offset-mm", "10,15")?;
                cli.offset_set = true;
            }
            "--angle-deg" => {
                let v = next_value(&mut args, &flag)?;
                cli.angle_deg = v
                    .parse()
                    .map_err(|_| format!("--angle-deg 不是有效数字: {v}"))?;
                cli.angle_set = true;
            }
            "--two-point-align" => {
                cli.two_point_align = Some(parse_two_point_align(&next_value(&mut args, &flag)?)?);
            }
            "--lift" => {
                let v = next_value(&mut args, &flag)?;
                cli.servo_lift = match v.as_str() {
                    "z" => false,
                    "servo" => true,
                    _ => return Err(format!("--lift 仅支持 z 或 servo，收到: {v}")),
                };
                cli.lift_set = true;
            }
            "--pen-up" => {
                let v = next_value(&mut args, &flag)?;
                cli.pen_up = Some(
                    v.parse()
                        .map_err(|_| format!("--pen-up 不是有效数字: {v}"))?,
                );
            }
            "--pen-down" => {
                let v = next_value(&mut args, &flag)?;
                cli.pen_down = Some(
                    v.parse()
                        .map_err(|_| format!("--pen-down 不是有效数字: {v}"))?,
                );
            }
            "--z-feed" => {
                let v = next_value(&mut args, &flag)?;
                cli.z_feed = Some(
                    v.parse()
                        .map_err(|_| format!("--z-feed 不是有效数字: {v}"))?,
                );
            }
            "--z-pressure-mm" => {
                let v = next_value(&mut args, &flag)?;
                cli.z_pressure_mm = Some(
                    v.parse()
                        .map_err(|_| format!("--z-pressure-mm 不是有效数字: {v}"))?,
                );
            }
            "--taper-mm" => {
                let v = next_value(&mut args, &flag)?;
                cli.taper_mm = Some(
                    v.parse()
                        .map_err(|_| format!("--taper-mm 不是有效数字: {v}"))?,
                );
            }
            "--servo-dialect" => {
                let v = next_value(&mut args, &flag)?;
                cli.servo_dialect = match v.as_str() {
                    "grbl-m3" => ServoDialect::GrblM3,
                    "laser-m3-m5" => ServoDialect::LaserM3M5,
                    "marlin-m280" => ServoDialect::MarlinM280,
                    "klipper-set-servo" => ServoDialect::KlipperSetServo,
                    "grblhal-m68" | "grblhal-m67" => ServoDialect::GrblHalM68,
                    _ => {
                        return Err(format!(
                            "--servo-dialect 仅支持 grbl-m3、laser-m3-m5、marlin-m280、klipper-set-servo 或 grblhal-m68，收到: {v}"
                        ));
                    }
                };
                cli.servo_dialect_set = true;
            }
            "--servo-dwell-ms" => {
                let v = next_value(&mut args, &flag)?;
                cli.servo_dwell_ms = Some(
                    v.parse()
                        .map_err(|_| format!("--servo-dwell-ms 不是有效整数: {v}"))?,
                );
            }
            "--servo-pin" => {
                let v = next_value(&mut args, &flag)?;
                cli.servo_pin = Some(
                    v.parse()
                        .map_err(|_| format!("--servo-pin 不是有效整数: {v}"))?,
                );
            }
            "--draw-feed" => {
                let v = next_value(&mut args, &flag)?;
                cli.draw_feed = Some(
                    v.parse()
                        .map_err(|_| format!("--draw-feed 不是有效数字: {v}"))?,
                );
            }
            "--travel-feed" => {
                let v = next_value(&mut args, &flag)?;
                cli.travel_feed = Some(
                    v.parse()
                        .map_err(|_| format!("--travel-feed 不是有效数字: {v}"))?,
                );
            }
            "--accel" => {
                let v = next_value(&mut args, &flag)?;
                cli.accel = Some(
                    v.parse()
                        .map_err(|_| format!("--accel 不是有效数字: {v}"))?,
                );
            }
            "--merge-gap-mm" => {
                let v = next_value(&mut args, &flag)?;
                cli.merge_gap_mm = v
                    .parse()
                    .map_err(|_| format!("--merge-gap-mm 不是有效数字: {v}"))?;
            }
            "--dot-dwell-ms" => {
                let v = next_value(&mut args, &flag)?;
                cli.dot_dwell_ms = v
                    .parse()
                    .map_err(|_| format!("--dot-dwell-ms 不是有效整数: {v}"))?;
            }
            "--bed-mm" => {
                cli.bed_mm = Some(parse_pair_f64(
                    &next_value(&mut args, &flag)?,
                    "--bed-mm",
                    "210,297",
                )?);
            }
            "--park-mm" => {
                cli.park_mm = Some(parse_pair_f64(
                    &next_value(&mut args, &flag)?,
                    "--park-mm",
                    "0,200",
                )?);
            }
            "--gcode-progress" => {
                let v = next_value(&mut args, &flag)?;
                cli.gcode_progress = parse_gcode_progress(&v)?;
                cli.gcode_progress_set = true;
            }
            s if s.starts_with("--gcode-progress=") => {
                let v = &s["--gcode-progress=".len()..];
                cli.gcode_progress = parse_gcode_progress(v)?;
                cli.gcode_progress_set = true;
            }
            "--velocity-cm-s" => {
                let v = next_value(&mut args, &flag)?;
                cli.velocity_cm_s = Some(
                    v.parse()
                        .map_err(|_| format!("--velocity-cm-s 不是有效整数: {v}"))?,
                );
            }
            "--hpgl-force" => {
                let v = next_value(&mut args, &flag)?;
                cli.hpgl_force = Some(
                    v.parse()
                        .map_err(|_| format!("--hpgl-force 不是有效整数: {v}"))?,
                );
            }
            other => {
                return Err(format!(
                    "未知参数: {other}（运行 panache-plot --help 查看用法）"
                ));
            }
        }
    }
    if cli.list_profiles {
        if cli.format_set && cli.format != OutputFormat::Json {
            return Err("--list-profiles 仅支持默认表格输出或 --format json".to_owned());
        }
        if let Some(raw) = &cli.profile {
            profiles::resolve_profile(raw).ok_or_else(|| {
                format!("未知机型预设: {raw}（运行 panache-plot --list-profiles 查看可选机型）")
            })?;
        }
        return Ok(cli);
    }
    if let Some(raw) = cli.profile.clone() {
        let profile = profiles::resolve_profile(&raw).ok_or_else(|| {
            format!("未知机型预设: {raw}（运行 panache-plot --list-profiles 查看可选机型）")
        })?;
        profiles::apply_profile(&mut cli, profile);
    }
    if let Some(paper) = cli.paper.clone() {
        let (_, w, h) = writerstudio::resolve_paper_preset(&paper).ok_or_else(|| {
            format!("未知纸张预设: {paper}（运行 panache-plot --list-papers 查看可选预设）")
        })?;
        if !cli.width_set {
            cli.width_mm = w;
        }
        if cli.height_mm.is_none() {
            cli.height_mm = Some(h);
        }
    }
    validate_cli(&cli)?;
    Ok(cli)
}

fn resolve_height_mm(cli: &Cli) -> f64 {
    if let Some(h) = cli.height_mm {
        return h;
    }
    const ISO_PORTRAIT: &[(f64, f64)] = &[
        (105.0, 148.0),
        (148.0, 210.0),
        (176.0, 250.0),
        (210.0, 297.0),
        (250.0, 353.0),
        (297.0, 420.0),
        (420.0, 594.0),
        (594.0, 841.0),
    ];
    for &(w, h) in ISO_PORTRAIT {
        if (cli.width_mm - w).abs() <= 0.15 {
            return h;
        }
    }
    (cli.width_mm * std::f64::consts::SQRT_2).round()
}

fn build_options(cli: &Cli) -> Options {
    let selected_page = if cli.all_pages
        || cli.out_dir.is_some()
        || (cli.inspect && cli.page.is_none() && cli.stroke_range.is_none())
    {
        None
    } else {
        Some(cli.page.unwrap_or(1))
    };
    Options {
        width_mm: cli.width_mm,
        pen_mm: cli.pen_mm,
        compensation: cli.compensation,
        mode: cli.mode,
        dot_dab: cli.dot_dab,
        page: selected_page,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct PhysicalLayout {
    canvas_w: u32,
    canvas_h: u32,
    font_size_px: f32,
    line_spacing_px: f32,
    margins_px: [f32; 4], // [top, right, bottom, left]
    ruled: bool,
}

fn parse_margins_mm(s: &str) -> Result<[f64; 4], String> {
    let parts: Vec<&str> = s.split(',').collect();
    let mut vals = Vec::with_capacity(parts.len());
    for (i, raw) in parts.iter().enumerate() {
        let v: f64 = raw
            .trim()
            .parse()
            .map_err(|_| format!("--margin-mm 第 {} 项不是有效数字: {raw}", i + 1))?;
        if !v.is_finite() || !(0.0..=200.0).contains(&v) {
            return Err("--margin-mm 各项须在 0 到 200 mm 之间".to_owned());
        }
        vals.push(v);
    }
    match *vals.as_slice() {
        [m] => Ok([m, m, m, m]),
        [v, h] => Ok([v, h, v, h]),
        [t, r, b, l] => Ok([t, r, b, l]),
        _ => Err(format!(
            "--margin-mm 须包含 1（四边同距）、2（上下,左右）或 4（上,右,下,左）个数字，实际收到 {} 项",
            vals.len()
        )),
    }
}

fn resolve_physical_layout(
    cli: &Cli,
    height_mm: f64,
    max_pixels: u64,
) -> Result<Option<PhysicalLayout>, String> {
    let grid_active = cli.grid || cli.grid_cell_mm.is_some();
    let active = grid_active
        || cli.font_size_mm.is_some()
        || cli.line_spacing_mm.is_some()
        || cli.margin_mm.is_some()
        || cli.first_line_y_mm.is_some();
    if !active {
        if cli.calibration && cli.first_line_indent {
            return Err("标定样张模式不接受 --first-line-indent".to_owned());
        }
        return Ok(None);
    }
    if cli.calibration {
        return Err(
            "标定样张模式不接受 --grid、--grid-cell-mm、--first-line-indent、--font-size-mm、--line-spacing-mm、--margin-mm 或 --first-line-y-mm"
                .to_owned(),
        );
    }
    if grid_active {
        if cli.font_size_set
            || cli.font_size_mm.is_some()
            || cli.line_spacing.is_some()
            || cli.line_spacing_mm.is_some()
        {
            return Err(
                "--grid / --grid-cell-mm 同时锁定正方形格距、字号与行列距，不能与 --font-size / --font-size-mm / --line-spacing / --line-spacing-mm 同时使用"
                    .to_owned(),
            );
        }
        if let Some(cell) = cli.grid_cell_mm
            && (!cell.is_finite() || !(2.0..=50.0).contains(&cell))
        {
            return Err("--grid-cell-mm 须在 2 到 50 mm 之间".to_owned());
        }
    }
    if cli.font_size_set && cli.font_size_mm.is_some() {
        return Err("--font-size 与 --font-size-mm 不能同时使用".to_owned());
    }
    if cli.line_spacing.is_some() && cli.line_spacing_mm.is_some() {
        return Err("--line-spacing 与 --line-spacing-mm 不能同时使用".to_owned());
    }
    if let Some(fs) = cli.font_size_mm
        && (!fs.is_finite() || !(1.5..=60.0).contains(&fs))
    {
        return Err("--font-size-mm 须在 1.5 到 60 mm 之间".to_owned());
    }
    if let Some(ls) = cli.line_spacing_mm
        && (!ls.is_finite() || !(2.0..=100.0).contains(&ls))
    {
        return Err("--line-spacing-mm 须在 2 到 100 mm 之间".to_owned());
    }
    if let Some(margins) = cli.margin_mm
        && margins
            .iter()
            .any(|m| !m.is_finite() || !(0.0..=200.0).contains(m))
    {
        return Err("--margin-mm 各项须在 0 到 200 mm 之间".to_owned());
    }
    if let Some(y1) = cli.first_line_y_mm
        && (!y1.is_finite() || !(2.0..=260.0).contains(&y1))
    {
        return Err("--first-line-y-mm 须在 2 到 260 mm 之间".to_owned());
    }

    let base_px_per_mm = 1000.0 / cli.width_mm;
    let (fs_mm, ls_mm) = if grid_active {
        let cell_mm = cli.grid_cell_mm.unwrap_or(8.0);
        (cell_mm, cell_mm)
    } else {
        let fs = if let Some(fs) = cli.font_size_mm {
            fs
        } else if cli.font_size_set {
            f64::from(cli.font_size) / base_px_per_mm
        } else if let Some(ls) = cli.line_spacing_mm {
            (ls / 1.85).clamp(1.5, ls)
        } else {
            f64::from(cli.font_size) / base_px_per_mm
        };
        let ls = if let Some(ls) = cli.line_spacing_mm {
            ls
        } else if let Some(ls_px) = cli.line_spacing {
            f64::from(ls_px) / base_px_per_mm
        } else {
            fs * 1.85
        };
        (fs, ls)
    };
    if ls_mm < fs_mm {
        return Err(format!(
            "物理行距（{ls_mm:.2} mm）不能小于物理字号（{fs_mm:.2} mm）"
        ));
    }
    let ruled = !grid_active && (cli.ruled || cli.first_line_y_mm.is_some());
    if (ruled || grid_active) && !(2.0..=100.0).contains(&ls_mm) {
        return Err(format!(
            "启用横线/方格参考时物理行距或格距须在 2 到 100 mm 之间（当前 {ls_mm:.2} mm）"
        ));
    }

    let mut margins_mm = cli
        .margin_mm
        .unwrap_or([72.0, 60.0, 60.0, 60.0].map(|p| p / base_px_per_mm));
    if let Some(y1) = cli.first_line_y_mm {
        if grid_active {
            if y1 > 200.0 {
                return Err(format!(
                    "方格稿纸模式下 --first-line-y-mm（{y1} mm）即第 1 条顶横线上边距，须不超过 200 mm"
                ));
            }
            margins_mm[0] = y1;
        } else {
            if y1 < ls_mm {
                return Err(format!(
                    "--first-line-y-mm（{y1} mm）不能小于有效行距（{ls_mm:.2} mm）"
                ));
            }
            let top_mm = (y1 - ls_mm).max(0.0);
            if top_mm > 200.0 {
                return Err(format!(
                    "推导得到的上边距（{top_mm:.2} mm）超出 200 mm 上限"
                ));
            }
            margins_mm[0] = top_mm;
        }
    }

    let [top_mm, right_mm, bottom_mm, left_mm] = margins_mm;
    if left_mm + right_mm + fs_mm > cli.width_mm {
        return Err(format!(
            "纸张宽度（{:.2} mm）不足以容纳左右边距与字号/格距（至少需要 {:.2} mm）",
            cli.width_mm,
            left_mm + right_mm + fs_mm
        ));
    }
    if top_mm + bottom_mm + ls_mm > height_mm {
        return Err(format!(
            "纸张高度（{height_mm:.2} mm）不足以容纳上下边距与行距/格距（至少需要 {:.2} mm）",
            top_mm + bottom_mm + ls_mm
        ));
    }
    if (ruled || grid_active) && top_mm + ls_mm >= height_mm - bottom_mm {
        return Err(
            "纸张可用高度不足以排下完整首行（至少需要 2 条横线），请减小上下边距、首行位置或格距/行距"
                .to_owned(),
        );
    }

    let height_ratio = height_mm / cli.width_mm;
    let max_w = ((4000.0 / height_ratio).floor() as u32)
        .min(((max_pixels as f64 / height_ratio).sqrt().floor()) as u32)
        .clamp(200, 4000);
    let min_w = ((40.0 * cli.width_mm / fs_mm.max(1.5)).ceil() as u32)
        .max(1000)
        .min(max_w);
    let scan_end = min_w.saturating_add(250).min(max_w);
    let mut best: Option<(u32, u32, f64)> = None;
    for w in min_w..=scan_end {
        let h = (f64::from(w) * height_ratio).round() as u32;
        if !(200..=4000).contains(&h) || u64::from(w) * u64::from(h) > max_pixels {
            continue;
        }
        let err = (f64::from(h) * (cli.width_mm / f64::from(w)) - height_mm).abs();
        if best.is_none_or(|(_, _, best_err)| err < best_err - 1e-12) {
            best = Some((w, h, err));
        }
    }
    let (canvas_w, canvas_h) = best.map_or_else(
        || {
            let h = ((f64::from(min_w) * height_ratio).round() as u32).clamp(200, 4000);
            (min_w, h)
        },
        |(w, h, _)| (w, h),
    );
    let px_per_mm = f64::from(canvas_w) / cli.width_mm;
    let (font_size_px, line_spacing_px) = if grid_active {
        let cell_px = (fs_mm * px_per_mm) as f32;
        (cell_px, cell_px)
    } else {
        ((fs_mm * px_per_mm) as f32, (ls_mm * px_per_mm) as f32)
    };
    let margins_px = margins_mm.map(|m| (m * px_per_mm) as f32);
    if line_spacing_px < font_size_px {
        return Err(format!(
            "换算为像素后物理行距（{ls_mm:.2} mm / {line_spacing_px} px）小于物理字号（{fs_mm:.2} mm / {font_size_px} px）"
        ));
    }
    if margins_px[3] + margins_px[1] + font_size_px > canvas_w as f32 {
        return Err(format!(
            "换算为像素后纸张宽度（{canvas_w} px）不足以容纳左右边距与字号，请减小左右边距或字号"
        ));
    }
    if margins_px[0] + margins_px[2] + line_spacing_px > canvas_h as f32 {
        return Err(format!(
            "换算为像素后纸张高度（{canvas_h} px）不足以容纳上下边距与行距，请减小上下边距或行距"
        ));
    }
    if (ruled || grid_active) && margins_px[0] + line_spacing_px >= canvas_h as f32 - margins_px[2]
    {
        return Err(
            "换算为像素后纸张可用高度不足以排下完整首行，请减小上下边距、首行位置或格距/行距"
                .to_owned(),
        );
    }
    Ok(Some(PhysicalLayout {
        canvas_w,
        canvas_h,
        font_size_px,
        line_spacing_px,
        margins_px,
        ruled,
    }))
}

fn validate_cli(cli: &Cli) -> Result<(), String> {
    if !cli.width_mm.is_finite() || !(10.0..=1000.0).contains(&cli.width_mm) {
        return Err("--width-mm 须在 10 到 1000 mm 之间".to_owned());
    }
    let height_mm = resolve_height_mm(cli);
    if !height_mm.is_finite() || !(10.0..=1000.0).contains(&height_mm) {
        return Err("--height-mm 须在 10 到 1000 mm 之间".to_owned());
    }
    let height_ratio = height_mm / cli.width_mm;
    if !(0.2..=4.0).contains(&height_ratio) {
        return Err(format!(
            "纸张高宽比（height_mm/width_mm={height_ratio:.2}）须在 0.2 到 4.0 之间"
        ));
    }
    if !cli.font_size.is_finite() || !(6.0..=400.0).contains(&cli.font_size) {
        return Err("--font-size 须在 6 到 400 px 之间".to_owned());
    }
    if let Some(ls) = cli.line_spacing
        && (!ls.is_finite() || !(6.0..=800.0).contains(&ls))
    {
        return Err("--line-spacing 须在 6 到 800 px 之间".to_owned());
    }
    let phys = resolve_physical_layout(cli, height_mm, Limits::default().max_pixels)?;
    if phys.is_none() {
        let effective_spacing = cli
            .line_spacing
            .unwrap_or_else(|| (cli.font_size * 1.85).round());
        if effective_spacing < cli.font_size {
            return Err("--line-spacing 不能小于 --font-size".to_owned());
        }
    }
    build_options(cli).validate().map_err(|e| e.message)?;
    build_gcode_config(cli)?.validate().map_err(|e| e.message)?;
    build_hpgl_config(cli).validate().map_err(|e| e.message)?;
    build_dxf_config(cli).validate().map_err(|e| e.message)?;
    if let Some(step) = cli.max_segment_mm
        && (!step.is_finite() || !(0.1..=50.0).contains(&step))
    {
        return Err("--max-segment-mm 须在 0.1 到 50 mm 之间".to_owned());
    }
    if cli.dxf_guides && cli.format != OutputFormat::Dxf {
        return Err("--dxf-guides 仅适用于 dxf 格式".to_owned());
    }
    if let Some(dir) = &cli.out_dir
        && dir.as_os_str().is_empty()
    {
        return Err("--out-dir 不能为空".to_owned());
    }
    if cli.inspect && cli.out_dir.is_some() {
        return Err("--inspect 与 --out-dir 不能同时使用".to_owned());
    }
    if cli.pen_layers {
        if cli.out_dir.is_none() {
            return Err("--pen-layers 必须配合 --out-dir <dir> 使用".to_owned());
        }
        if !matches!(
            cli.format,
            OutputFormat::Gcode | OutputFormat::Hpgl | OutputFormat::Svg | OutputFormat::Dxf
        ) {
            return Err("--pen-layers 仅支持 gcode、hpgl、svg 或 dxf 格式".to_owned());
        }
    }
    if cli.out_dir.is_some() && cli.output_set {
        return Err("--out-dir 与 -o/--output 不能同时使用".to_owned());
    }
    if cli.out_dir.is_some() && cli.page.is_some() {
        return Err("--out-dir 会导出全部页面，不能与 --page 同时使用".to_owned());
    }
    if cli.all_pages && cli.page.is_some() {
        return Err("--all-pages 与 --page 不能同时使用".to_owned());
    }
    if cli.stroke_range.is_some() {
        if cli.all_pages {
            return Err(
                "--stroke-range 仅用于单页断点续写，不能与 --all-pages 同时使用（请用 --page <N> 指定单页）"
                    .to_owned(),
            );
        }
        if cli.out_dir.is_some() {
            return Err("--stroke-range 仅用于单页断点续写，不能与 --out-dir 同时使用".to_owned());
        }
    }
    let single_page_format = matches!(
        cli.format,
        OutputFormat::Svg
            | OutputFormat::Dxf
            | OutputFormat::Gcode
            | OutputFormat::FrameGcode
            | OutputFormat::FramePauseGcode
            | OutputFormat::Hpgl
            | OutputFormat::FrameHpgl
    );
    if cli.all_pages && cli.out_dir.is_none() && !cli.inspect && single_page_format {
        return Err(
            "单页格式（svg / dxf / gcode / frame-gcode / frame-pause-gcode / hpgl / frame-hpgl）不支持 --all-pages，请改用 --page <N>、--out-dir <dir> 或切换为 json / wsproj / html"
                .to_owned(),
        );
    }
    let transform_format = matches!(
        cli.format,
        OutputFormat::Gcode
            | OutputFormat::FrameGcode
            | OutputFormat::FramePauseGcode
            | OutputFormat::Hpgl
            | OutputFormat::FrameHpgl
            | OutputFormat::Dxf
    );
    let motion_machine_format = matches!(
        cli.format,
        OutputFormat::Gcode
            | OutputFormat::FrameGcode
            | OutputFormat::FramePauseGcode
            | OutputFormat::Hpgl
            | OutputFormat::FrameHpgl
    );
    if !transform_format
        && (cli.origin_set || cli.offset_set || cli.angle_set || cli.two_point_align.is_some())
    {
        return Err(
            "--origin / --offset-mm / --angle-deg / --two-point-align 仅适用于 gcode / frame-gcode / frame-pause-gcode / hpgl / frame-hpgl / dxf 格式"
                .to_owned(),
        );
    }
    if cli.park_mm.is_some() && !motion_machine_format {
        return Err(
            "--park-mm 仅适用于 gcode / frame-gcode / frame-pause-gcode / hpgl / frame-hpgl 格式"
                .to_owned(),
        );
    }
    if cli.gcode_progress != GcodeProgress::Off
        && !matches!(
            cli.format,
            OutputFormat::Gcode | OutputFormat::FramePauseGcode
        )
    {
        return Err(
            "--gcode-progress 仅适用于 gcode 与 frame-pause-gcode 格式（不支持 frame-gcode 或非 G-code 格式）"
                .to_owned(),
        );
    }
    if cli.calibration {
        if cli.font.is_some() || !cli.fallback_fonts.is_empty() || cli.input.is_some() {
            return Err("标定样张模式不需要且不接受 --font / --fallback-font / --input".to_owned());
        }
        if cli.raw || cli.hand_drawn_tables || cli.dot_dab {
            return Err("标定样张模式不接受 --raw、--hand-drawn-tables 或 --dot-dab".to_owned());
        }
        if cli.all_pages || cli.page.is_some_and(|p| p != 1) {
            return Err("标定样张仅有一页，不能使用 --all-pages 或 --page > 1".to_owned());
        }
        CalibrationSpec {
            width_mm: cli.width_mm,
            height_mm,
            pen_mm: cli.pen_mm,
        }
        .validate()
        .map_err(|e| e.message)?;
    } else if cli.font.is_none() {
        return Err(
            "稿件模式必须通过 --font <path> 指定主字库（或传入 --calibration 生成标定页）"
                .to_owned(),
        );
    }
    Ok(())
}

fn is_document_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| matches!(ext.to_ascii_lowercase().as_str(), "docx" | "pdf"))
}

fn read_bounded(mut reader: impl Read, limit: u64, label: &str) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    reader
        .by_ref()
        .take(limit.saturating_add(1))
        .read_to_end(&mut buf)
        .map_err(|e| format!("读取{label}失败: {e}"))?;
    if buf.len() as u64 > limit {
        return Err(format!("{label}超出大小上限（{limit} 字节）"));
    }
    Ok(buf)
}

fn read_regular_file_bounded(path: &Path, limit: u64, label: &str) -> Result<Vec<u8>, String> {
    let file = File::open(path).map_err(|e| format!("打开{label}失败: {e}"))?;
    if let Ok(meta) = file.metadata()
        && meta.is_file()
        && meta.len() > limit
    {
        return Err(format!("{label}超出大小上限（{limit} 字节）"));
    }
    read_bounded(file, limit, label)
}

fn read_font_file(path: &Path) -> Result<Vec<u8>, String> {
    read_regular_file_bounded(
        path,
        MAX_FONT_BYTES,
        &format!("字体文件 {}", path.display()),
    )
}

fn read_text(path: Option<&Path>) -> Result<String, String> {
    let bytes = match path {
        Some(p) => {
            read_regular_file_bounded(p, MAX_INPUT_BYTES, &format!("输入文件 {}", p.display()))?
        }
        None => read_bounded(io::stdin(), MAX_INPUT_BYTES, "stdin")?,
    };
    String::from_utf8(bytes).map_err(|e| format!("输入内容不是有效的 UTF-8 文本: {e}"))
}

fn load_manuscript(
    cli: &Cli,
    limits: &Limits,
) -> Result<(String, Vec<prep::ColorSpan>), (u8, String)> {
    if let Some(path) = cli.input.as_deref()
        && is_document_path(path)
    {
        let label = format!("文档文件 {}", path.display());
        let bytes = read_regular_file_bounded(path, limits.max_file_bytes as u64, &label)
            .map_err(|e| (1, e))?;
        let fallback_name = if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
        {
            "document.pdf"
        } else {
            "document.docx"
        };
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(fallback_name);
        let mut extracted =
            document::extract_with_warnings(name, &bytes, limits).map_err(map_core_error)?;
        extracted.text.retain(|c| c != '\0');
        if extracted.text.trim().is_empty() {
            return Err((1, "文档没有可导出的正文内容".to_owned()));
        }
        for warn in extracted.warnings {
            let _ = writeln!(io::stderr(), "document_warning={warn}");
        }
        return Ok(if cli.raw {
            (extracted.text, Vec::new())
        } else {
            prep::prepare_with_colors(&extracted.text)
        });
    }
    let raw = read_text(cli.input.as_deref()).map_err(|e| (1, e))?;
    Ok(if cli.raw {
        (raw, Vec::new())
    } else {
        prep::prepare_with_colors(&raw)
    })
}

fn write_output_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if path.exists() && !path.is_file() {
        return fs::write(path, bytes)
            .map_err(|e| format!("写入输出文件 {} 失败: {e}", path.display()));
    }
    let parent = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let tmp = parent.join(format!(".panache-plot-{}-{nanos}.tmp", process::id()));
    let write_res = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .and_then(|mut f| {
            f.write_all(bytes)?;
            f.flush()
        });
    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp);
        return Err(format!("写入临时文件 {} 失败: {err}", tmp.display()));
    }
    if let Err(err) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("替换输出文件 {} 失败: {err}", path.display()));
    }
    Ok(())
}

fn write_batch_atomic(dir: &Path, items: &[(String, Vec<u8>)]) -> Result<(), String> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let mut staged: Vec<(PathBuf, PathBuf)> = Vec::with_capacity(items.len());
    for (idx, (name, bytes)) in items.iter().enumerate() {
        let target = dir.join(name);
        let tmp = dir.join(format!(".panache-plot-{}-{nanos}-{idx}.tmp", process::id()));
        let write_res = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .and_then(|mut f| {
                f.write_all(bytes)?;
                f.flush()
            });
        if let Err(err) = write_res {
            let _ = fs::remove_file(&tmp);
            for (prev_tmp, _) in staged {
                let _ = fs::remove_file(prev_tmp);
            }
            return Err(format!("写入临时文件 {} 失败: {err}", tmp.display()));
        }
        staged.push((tmp, target));
    }
    for (idx, (tmp, target)) in staged.iter().enumerate() {
        if let Err(err) = fs::rename(tmp, target) {
            for (rem_tmp, _) in &staged[idx..] {
                let _ = fs::remove_file(rem_tmp);
            }
            return Err(format!("替换输出文件 {} 失败: {err}", target.display()));
        }
    }
    Ok(())
}

fn fiducial_stats_suffix(
    spec: Option<CalibrationSpec>,
    format: OutputFormat,
    origin: GcodeOrigin,
) -> String {
    let Some(spec) = spec else {
        return String::new();
    };
    let (fa, fb) = if matches!(
        format,
        OutputFormat::Svg | OutputFormat::Json | OutputFormat::Html
    ) {
        spec.fiducials_top_left_mm()
    } else {
        match origin {
            GcodeOrigin::BottomLeft => spec.fiducials_bottom_left_mm(),
            GcodeOrigin::TopLeft => spec.fiducials_top_left_mm(),
        }
    };
    format!(
        " fiducial_a_mm={:.3},{:.3} fiducial_b_mm={:.3},{:.3}",
        fa[0], fa[1], fb[0], fb[1]
    )
}

fn parse_servo_u16(val: Option<f64>, default: u16, flag: &str) -> Result<u16, String> {
    let Some(v) = val else {
        return Ok(default);
    };
    if !v.is_finite() || v.fract() != 0.0 || !(0.0..=10_000.0).contains(&v) {
        return Err(format!(
            "舵机模式下 {flag} 须为 0 到 10000 之间的整数，实际收到: {v}"
        ));
    }
    Ok(v as u16)
}

fn parse_gcode_progress(v: &str) -> Result<GcodeProgress, String> {
    match v {
        "off" => Ok(GcodeProgress::Off),
        "comments" => Ok(GcodeProgress::Comments),
        "m73" => Ok(GcodeProgress::M73),
        "lcd" => Ok(GcodeProgress::Lcd),
        _ => Err(format!(
            "未知 --gcode-progress 模式: {v}（可选 off / comments / m73 / lcd）"
        )),
    }
}

fn build_gcode_config(cli: &Cli) -> Result<GcodeConfig, String> {
    let lift = if cli.servo_lift {
        if cli.z_feed.is_some() || cli.z_pressure_mm.is_some() || cli.taper_mm.is_some() {
            return Err("--z-feed / --z-pressure-mm / --taper-mm 仅适用于 --lift z".to_owned());
        }
        PenLift::Servo {
            pen_up_pwm: parse_servo_u16(cli.pen_up, 30, "--pen-up")?,
            pen_down_pwm: parse_servo_u16(cli.pen_down, 90, "--pen-down")?,
            dwell_ms: cli.servo_dwell_ms.unwrap_or(120),
            dialect: cli.servo_dialect,
            servo_pin: cli.servo_pin.unwrap_or(0),
        }
    } else {
        if cli.servo_dwell_ms.is_some() || cli.servo_pin.is_some() || cli.servo_dialect_set {
            return Err(
                "--servo-dialect / --servo-dwell-ms / --servo-pin 仅适用于 --lift servo".to_owned(),
            );
        }
        PenLift::ZAxis {
            pen_up_mm: cli.pen_up.unwrap_or(3.0),
            pen_down_mm: cli.pen_down.unwrap_or(0.0),
            z_feed_mm_min: cli.z_feed.unwrap_or(600.0),
            z_pressure_mm: cli.z_pressure_mm.unwrap_or(0.0),
            taper_mm: cli.taper_mm.unwrap_or(0.0),
        }
    };
    Ok(GcodeConfig {
        lift,
        origin: cli.origin,
        offset_mm: cli.offset_mm,
        angle_deg: cli.angle_deg,
        two_point_align: cli.two_point_align,
        mode: match cli.format {
            OutputFormat::FrameGcode | OutputFormat::FrameHpgl => GcodeMode::Frame,
            OutputFormat::FramePauseGcode => GcodeMode::FrameThenPause,
            _ => GcodeMode::Plot,
        },
        multi_pen: if cli.pause_on_color {
            MultiPenMode::PauseOnColor
        } else {
            MultiPenMode::SinglePen
        },
        draw_feed_mm_min: cli.draw_feed.unwrap_or(1800.0),
        travel_feed_mm_min: cli.travel_feed,
        accel_mm_s2: cli.accel.unwrap_or(500.0),
        corner_slowdown: !cli.no_corner_slowdown,
        bed_mm: cli.bed_mm,
        park_mm: cli.park_mm,
        dot_dwell_ms: cli.dot_dwell_ms,
        merge_gap_mm: cli.merge_gap_mm,
        progress: cli.gcode_progress,
    })
}

fn build_hpgl_config(cli: &Cli) -> HpglConfig {
    HpglConfig {
        origin: cli.origin,
        offset_mm: cli.offset_mm,
        angle_deg: cli.angle_deg,
        two_point_align: cli.two_point_align,
        velocity_cm_s: cli.velocity_cm_s,
        force: cli.hpgl_force,
        bed_mm: cli.bed_mm,
        park_mm: cli.park_mm,
        frame_only: cli.format == OutputFormat::FrameHpgl,
        merge_gap_mm: cli.merge_gap_mm,
        pen_carousel: !cli.no_pen_carousel,
    }
}

fn build_dxf_config(cli: &Cli) -> DxfConfig {
    DxfConfig {
        origin: cli.origin,
        offset_mm: cli.offset_mm,
        angle_deg: cli.angle_deg,
        two_point_align: cli.two_point_align,
        bed_mm: cli.bed_mm,
        max_segment_mm: cli.max_segment_mm,
        include_guides: cli.dxf_guides,
    }
}

fn map_core_error(err: handwriting_core::Error) -> (u8, String) {
    let code = if matches!(err.code, "invalid_parameter" | "page_limit") {
        2
    } else {
        1
    };
    (code, err.to_string())
}

fn apply_color_spans(
    request: &mut RenderRequest,
    options: &Options,
    color_spans: &[prep::ColorSpan],
    cancel: &Cancellation,
) -> Result<(), (u8, String)> {
    if color_spans.is_empty() {
        return Ok(());
    }
    let default_rgb = [
        request.params.fill[0],
        request.params.fill[1],
        request.params.fill[2],
    ];
    let orig_ink_layers = request.params.ink_layers;
    request.params.fine_edit = true;
    request.params.ink_layers = true;
    let max_inspect_page = options.page.unwrap_or(request.limits.max_pages);
    let (key, bounds) =
        handwriting_core::fine_edit::inspect_pages(request, max_inspect_page, cancel)
            .map_err(map_core_error)?;
    let node_ranges =
        handwriting_core::fine_edit::node_utf16_ranges(&request.text, &request.params);
    let mut glyphs = Vec::new();
    for g in bounds {
        if g.illustration.is_some() {
            continue;
        }
        let Some([gs, ge]) = g.source_utf16.or_else(|| {
            let ranges = node_ranges.as_ref()?;
            let start = g.id as usize;
            let end = start.saturating_add(g.node_count.max(1) as usize);
            let slice = ranges.get(start..end)?;
            Some([slice.first()?[0], slice.last()?[1]])
        }) else {
            continue;
        };
        if gs >= ge {
            continue;
        }
        // `extract_color_spans` emits inner spans before outer spans; reversing
        // ensures `max_by_key` breaks exact-span ties in favor of the inner color.
        let best = color_spans
            .iter()
            .rev()
            .filter(|s| gs < s.end_utf16 && s.start_utf16 < ge)
            .max_by_key(|s| {
                let overlap = ge.min(s.end_utf16) - gs.max(s.start_utf16);
                (overlap, std::cmp::Reverse(s.end_utf16 - s.start_utf16))
            });
        if let Some(span) = best
            && span.rgb != default_rgb
        {
            glyphs.push(handwriting_core::fine_edit::Adjustment {
                id: g.id,
                dx: 0,
                dy: 0,
                scale: 100,
                angle: 0,
                opacity: 100,
                opacity_ramp: None,
                color: Some(span.rgb),
                thickness: 0,
                softness: 0,
                warp: None,
            });
        }
    }
    if glyphs.len() > 10_000 {
        return Err((2, "单稿着色字元超过 10000 上限，请拆分章节导出".to_owned()));
    }
    if glyphs.is_empty() {
        request.params.fine_edit = false;
        request.params.ink_layers = orig_ink_layers;
    } else {
        request.params.fine_edits = Some(handwriting_core::fine_edit::Adjustments { key, glyphs });
    }
    Ok(())
}

fn is_color_grouped_execution(cli: &Cli) -> bool {
    (matches!(
        cli.format,
        OutputFormat::Gcode | OutputFormat::FrameGcode | OutputFormat::FramePauseGcode
    ) && cli.pause_on_color)
        || (matches!(cli.format, OutputFormat::Hpgl | OutputFormat::FrameHpgl)
            && !cli.no_pen_carousel)
        || (cli.format == OutputFormat::Html
            && (cli.pause_on_color
                || (cli.resolved_profile == Some("hp7475a") && !cli.no_pen_carousel)))
}

pub(crate) fn effective_html_gcode_cfg(cli: &Cli, gcode_cfg: &GcodeConfig) -> GcodeConfig {
    let color_grouped =
        cli.pause_on_color || (cli.resolved_profile == Some("hp7475a") && !cli.no_pen_carousel);
    if cli.format == OutputFormat::Html && color_grouped {
        GcodeConfig {
            multi_pen: MultiPenMode::PauseOnColor,
            ..*gcode_cfg
        }
    } else {
        *gcode_cfg
    }
}

fn stroke_range_stats_suffix(book: &writerstudio::Book) -> String {
    match book.pages().first().and_then(|p| p.stroke_range()) {
        Some(sr) => format!(
            " stroke_range={}..{}/{}",
            sr.start, sr.end, sr.total_strokes
        ),
        None => String::new(),
    }
}

fn build_inspect_payload(
    cli: &Cli,
    height_mm: f64,
    book: &writerstudio::Book,
    gcode_cfg: &GcodeConfig,
    cal_spec: Option<CalibrationSpec>,
) -> serde_json::Value {
    let round4 = |v: f64| (v * 10000.0).round() / 10000.0;
    let round1 = |v: f64| (v * 10.0).round() / 10.0;
    let machine_format = matches!(
        cli.format,
        OutputFormat::Gcode
            | OutputFormat::FrameGcode
            | OutputFormat::FramePauseGcode
            | OutputFormat::Hpgl
            | OutputFormat::FrameHpgl
            | OutputFormat::Html
    );
    let default_gcode = GcodeConfig::default();
    let eff_cfg = effective_html_gcode_cfg(cli, gcode_cfg);
    let est_cfg = if machine_format {
        &eff_cfg
    } else {
        &default_gcode
    };
    let pages = book.pages();
    let mut agg_pens: Vec<(String, usize)> = Vec::new();
    let mut total_strokes = 0usize;
    let mut total_native = 0usize;
    let mut total_centerline = 0usize;
    let mut total_extra = 0usize;
    let mut total_down = 0.0f64;
    let mut total_air = 0.0f64;
    let mut total_est = 0.0f64;
    let mut page_rows = Vec::with_capacity(pages.len());

    for (idx, p) in pages.iter().enumerate() {
        let [pen_down_mm, air_travel_mm] = if machine_format {
            p.effective_travel_mm(&eff_cfg)
        } else {
            [p.travel_mm(), p.air_travel_mm()]
        };
        let est_s = p.estimate_duration_seconds(est_cfg);
        let strokes = p.stroke_count();
        let native = p.native_strokes();
        let centerline = p.centerline_strokes();
        let extra = p.extra_strokes();
        total_strokes += strokes;
        total_native += native;
        total_centerline += centerline;
        total_extra += extra;
        total_down += pen_down_mm;
        total_air += air_travel_mm;
        total_est += est_s;
        let page_pens: Vec<serde_json::Value> = p
            .pens()
            .into_iter()
            .map(|(index, color, count)| {
                if let Some((_, agg)) = agg_pens.iter_mut().find(|(c, _)| c == &color) {
                    *agg += count;
                } else {
                    agg_pens.push((color.clone(), count));
                }
                serde_json::json!({
                    "index": index,
                    "color": color,
                    "strokes": count,
                })
            })
            .collect();
        let mut page_obj = serde_json::json!({
            "page": cli.page.unwrap_or(idx + 1),
            "width_mm": round4(p.width_mm),
            "height_mm": round4(p.height_mm),
            "preset_name": p.preset_name(),
            "strokes": strokes,
            "native_strokes": native,
            "centerline_strokes": centerline,
            "extra_strokes": extra,
            "pen_down_mm": round4(pen_down_mm),
            "air_travel_mm": round4(air_travel_mm),
            "ink_bbox_mm": p.ink_bbox_top_left_mm().unwrap_or([0.0; 4]),
            "estimated_seconds": round1(est_s),
            "pens": page_pens,
        });
        if let Some((first_y, spacing, count)) = p.ruling_guide_top_left_mm() {
            let mut ruling = serde_json::json!({
                "first_line_y_mm": round4(first_y),
                "line_spacing_mm": round4(spacing),
                "line_count": count,
            });
            let cols = p.grid_columns_top_left_mm();
            if count >= 2 && cols.len() >= 2 {
                ruling["style"] = serde_json::json!("grid");
                ruling["first_column_x_mm"] = serde_json::json!(round4(cols[0]));
                ruling["column_count"] = serde_json::json!(cols.len());
                ruling["cell_count"] = serde_json::json!((count - 1) * (cols.len() - 1));
            }
            page_obj["ruling_mm"] = ruling;
        }
        if let Some(sr) = p.stroke_range() {
            page_obj["stroke_range"] = serde_json::to_value(sr).expect("serializable");
        }
        page_rows.push(page_obj);
    }
    let pens_json: Vec<serde_json::Value> = agg_pens
        .into_iter()
        .enumerate()
        .map(|(i, (color, strokes))| {
            serde_json::json!({
                "index": i + 1,
                "color": color,
                "strokes": strokes,
            })
        })
        .collect();
    let mut payload = serde_json::json!({
        "format": "panache-plot-inspect",
        "version": 1,
        "width_mm": round4(cli.width_mm),
        "height_mm": round4(height_mm),
        "pen_mm": round4(cli.pen_mm),
        "page_count": pages.len(),
        "selected_page": cli.page.or_else(|| cli.stroke_range.map(|_| 1)),
        "pens": pens_json,
        "totals": {
            "strokes": total_strokes,
            "native_strokes": total_native,
            "centerline_strokes": total_centerline,
            "extra_strokes": total_extra,
            "pen_down_mm": round4(total_down),
            "air_travel_mm": round4(total_air),
            "estimated_seconds": round1(total_est),
        },
        "pages": page_rows,
    });
    if let Some(profile_id) = cli.resolved_profile {
        payload["profile"] = serde_json::json!(profile_id);
    }
    if pages.len() == 1
        && let Some(sr) = pages[0].stroke_range()
    {
        payload["stroke_range"] = serde_json::to_value(sr).expect("serializable");
    }
    if let Some(spec) = cal_spec {
        let [ta, tb] = [
            spec.fiducials_top_left_mm().0,
            spec.fiducials_top_left_mm().1,
        ];
        let [ba, bb] = [
            spec.fiducials_bottom_left_mm().0,
            spec.fiducials_bottom_left_mm().1,
        ];
        payload["fiducials_mm"] = serde_json::json!({
            "top_left": { "a": ta, "b": tb },
            "bottom_left": { "a": ba, "b": bb },
        });
    }
    payload
}

fn write_bytes_to_output(cli: &Cli, bytes: &[u8]) -> Result<(), (u8, String)> {
    match &cli.output {
        Some(path) => write_output_atomic(path, bytes).map_err(|e| (1, e)),
        None => {
            let stdout = io::stdout();
            let mut handle = stdout.lock();
            if let Err(err) = handle.write_all(bytes).and_then(|_| handle.flush()) {
                if err.kind() == io::ErrorKind::BrokenPipe {
                    return Ok(());
                }
                return Err((1, format!("写入 stdout 失败: {err}")));
            }
            Ok(())
        }
    }
}

fn run(cli: &Cli) -> Result<(), (u8, String)> {
    let cancel = Cancellation::default();
    let height_mm = resolve_height_mm(cli);
    let gcode_cfg = build_gcode_config(cli).map_err(|e| (2, e))?;
    let hpgl_cfg = build_hpgl_config(cli);
    let dxf_cfg = build_dxf_config(cli);
    let cal_spec = cli.calibration.then_some(CalibrationSpec {
        width_mm: cli.width_mm,
        height_mm,
        pen_mm: cli.pen_mm,
    });
    let mut book = if let Some(spec) = cal_spec {
        writerstudio::calibration_book(spec).map_err(|e| (2, e.to_string()))?
    } else {
        let limits = Limits::default();
        let (text, color_spans) = load_manuscript(cli, &limits)?;
        handwriting_core::validate_document(&text, &limits).map_err(map_core_error)?;
        let font_path = cli.font.as_deref().unwrap();
        let primary = read_font_file(font_path).map_err(|e| (1, e))?;
        let mut fallbacks = Vec::with_capacity(cli.fallback_fonts.len());
        for fb in &cli.fallback_fonts {
            fallbacks.push(read_font_file(fb).map_err(|e| (1, e))?);
        }
        let fonts = FontBook::new_with_math_fallbacks(&primary, &fallbacks, &text)
            .map_err(|e| (1, e.to_string()))?;
        let phys =
            resolve_physical_layout(cli, height_mm, limits.max_pixels).map_err(|e| (2, e))?;
        let (canvas_w, canvas_h, font_size, line_spacing, margins_px, ruled) = if let Some(p) = phys
        {
            (
                p.canvas_w,
                p.canvas_h,
                p.font_size_px,
                p.line_spacing_px,
                p.margins_px,
                p.ruled,
            )
        } else {
            let height_ratio = height_mm / cli.width_mm;
            let w = 1000u32;
            let h = ((f64::from(w) * height_ratio).round() as u32).clamp(200, 4000);
            let ls = cli
                .line_spacing
                .unwrap_or_else(|| (cli.font_size * 1.85).round());
            (w, h, cli.font_size, ls, [72.0, 60.0, 60.0, 60.0], cli.ruled)
        };
        let options = build_options(cli);
        let plotter_format = if cli.out_dir.is_some() || cli.inspect {
            writerstudio::PlotterFormat::Wsproj
        } else {
            match cli.format {
                OutputFormat::Wsproj => writerstudio::PlotterFormat::Wsproj,
                OutputFormat::Svg | OutputFormat::Dxf => writerstudio::PlotterFormat::Svg,
                OutputFormat::Json | OutputFormat::Html => writerstudio::PlotterFormat::Json,
                OutputFormat::Gcode | OutputFormat::FrameGcode | OutputFormat::FramePauseGcode => {
                    writerstudio::PlotterFormat::Gcode
                }
                OutputFormat::Hpgl | OutputFormat::FrameHpgl => writerstudio::PlotterFormat::Hpgl,
            }
        };
        let fill = cli
            .ink_color
            .map_or(Parameters::default().fill, |[r, g, b]| [r, g, b, 255]);
        let grid_active = cli.grid || cli.grid_cell_mm.is_some();
        let params = Parameters {
            width: Some(canvas_w),
            height: Some(canvas_h),
            top_margin: margins_px[0],
            right_margin: margins_px[1],
            bottom_margin: margins_px[2],
            left_margin: margins_px[3],
            line_spacing,
            font_size,
            layout_style: if grid_active && !cli.layout_set {
                LayoutStyle::Standard
            } else {
                cli.layout
            },
            paper_pattern: grid_active.then_some(handwriting_core::PaperPattern::Grid),
            underlined: if grid_active { false } else { ruled },
            monospaced: grid_active,
            grid_layout: grid_active,
            guided_rows: grid_active,
            first_line_indent: cli.first_line_indent,
            word_spacing: if grid_active {
                0.0
            } else {
                Parameters::default().word_spacing
            },
            hand_drawn_tables: cli.hand_drawn_tables,
            fill,
            strikethrough_probability: 0.0,
            seed: cli.seed,
            preview: false,
            writerstudio: Some(options),
            plotter_format,
            plotter_gcode: gcode_cfg,
            plotter_hpgl: hpgl_cfg,
            plotter_svg_grouping: cli.svg_grouping,
            plotter_max_segment_mm: cli.max_segment_mm,
            ..Parameters::default()
        };
        params
            .validate(canvas_w, canvas_h, &limits)
            .map_err(map_core_error)?;
        let mut request = RenderRequest {
            text,
            params,
            fonts,
            limits,
            background: None,
            extra_backgrounds: Vec::new(),
        };
        apply_color_spans(&mut request, &options, &color_spans, &cancel)?;
        writerstudio::generate(&request, options, &cancel, |_| Ok(())).map_err(map_core_error)?
    };

    if let Some(range) = cli.stroke_range {
        book.slice_page_strokes(0, range, is_color_grouped_execution(cli))
            .map_err(map_core_error)?;
    }

    if cli.inspect {
        let payload = build_inspect_payload(cli, height_mm, &book, &gcode_cfg, cal_spec);
        let mut out = serde_json::to_vec_pretty(&payload).map_err(|e| (1, e.to_string()))?;
        out.push(b'\n');
        write_bytes_to_output(cli, &out)?;
        if cli.stats {
            let pages = book.pages();
            let strokes: usize = pages.iter().map(|p| p.stroke_count()).sum();
            let native: usize = pages.iter().map(|p| p.native_strokes()).sum();
            let default_gcode = GcodeConfig::default();
            let eff_cfg = effective_html_gcode_cfg(cli, &gcode_cfg);
            let est_cfg = if matches!(
                cli.format,
                OutputFormat::Gcode
                    | OutputFormat::FrameGcode
                    | OutputFormat::FramePauseGcode
                    | OutputFormat::Hpgl
                    | OutputFormat::FrameHpgl
                    | OutputFormat::Html
            ) {
                &eff_cfg
            } else {
                &default_gcode
            };
            let est_s: f64 = pages
                .iter()
                .map(|p| p.estimate_duration_seconds(est_cfg))
                .sum();
            let sr_suffix = stroke_range_stats_suffix(&book);
            let suffix = fiducial_stats_suffix(cal_spec, cli.format, cli.origin);
            let _ = writeln!(
                io::stderr(),
                "pages={} strokes={} native={} bytes={} est_seconds={:.1}{sr_suffix}{suffix}",
                pages.len(),
                strokes,
                native,
                out.len(),
                est_s
            );
        }
        return Ok(());
    }

    if let Some(out_dir) = &cli.out_dir {
        let format_name = match cli.format {
            OutputFormat::Json => "json",
            OutputFormat::Gcode => "gcode",
            OutputFormat::FrameGcode => "frame-gcode",
            OutputFormat::FramePauseGcode => "frame-pause-gcode",
            OutputFormat::Hpgl => "hpgl",
            OutputFormat::FrameHpgl => "frame-hpgl",
            OutputFormat::Svg => "svg",
            OutputFormat::Dxf => "dxf",
            OutputFormat::Wsproj => "wsproj",
            OutputFormat::Html => "html",
        };
        let round4 = |v: f64| (v * 10000.0).round() / 10000.0;
        let round1 = |v: f64| (v * 10.0).round() / 10.0;
        let pages = book.pages();
        let default_gcode = GcodeConfig::default();
        let eff_cfg = effective_html_gcode_cfg(cli, &gcode_cfg);
        let est_cfg = if matches!(cli.format, OutputFormat::Json | OutputFormat::Wsproj) {
            &default_gcode
        } else {
            &eff_cfg
        };
        let mut staged_files: Vec<(String, Vec<u8>)> = Vec::new();
        let mut files = Vec::new();
        let mut total_bytes = 0usize;
        let mut total_est_s = 0.0f64;
        match cli.format {
            OutputFormat::Json | OutputFormat::Wsproj | OutputFormat::Html => {
                let mut buf = Vec::new();
                let filename = match cli.format {
                    OutputFormat::Json => {
                        book.write_plotter_json_with_max_segment(
                            cli.max_segment_mm,
                            &mut buf,
                            &cancel,
                        )
                        .map_err(|e| (1, e.to_string()))?;
                        "book.plotter.json"
                    }
                    OutputFormat::Wsproj => {
                        book.write(&mut buf, &cancel)
                            .map_err(|e| (1, e.to_string()))?;
                        "book.wsproj"
                    }
                    _ => {
                        html_preview::write_html_preview(
                            cli, &book, &gcode_cfg, cal_spec, &mut buf, &cancel,
                        )?;
                        "book.preview.html"
                    }
                };
                total_bytes += buf.len();
                let strokes: usize = pages.iter().map(|p| p.stroke_count()).sum();
                let native: usize = pages.iter().map(|p| p.native_strokes()).sum();
                let (pen_down_mm, air_travel_mm) = if cli.format == OutputFormat::Html {
                    pages.iter().fold((0.0, 0.0), |(d, a), p| {
                        let [pd, pa] = p.effective_travel_mm(&eff_cfg);
                        (d + pd, a + pa)
                    })
                } else {
                    (
                        pages.iter().map(|p| p.travel_mm()).sum(),
                        pages.iter().map(|p| p.air_travel_mm()).sum(),
                    )
                };
                let est_s: f64 = pages
                    .iter()
                    .map(|p| p.estimate_duration_seconds(est_cfg))
                    .sum();
                total_est_s += est_s;
                staged_files.push((filename.to_owned(), buf));
                files.push(serde_json::json!({
                    "file": filename,
                    "pages": pages.len(),
                    "strokes": strokes,
                    "native_strokes": native,
                    "pen_down_mm": round4(pen_down_mm),
                    "air_travel_mm": round4(air_travel_mm),
                    "estimated_seconds": round1(est_s),
                }));
            }
            OutputFormat::Svg
            | OutputFormat::Dxf
            | OutputFormat::Gcode
            | OutputFormat::FrameGcode
            | OutputFormat::FramePauseGcode
            | OutputFormat::Hpgl
            | OutputFormat::FrameHpgl => {
                let ext = match cli.format {
                    OutputFormat::Svg => "svg",
                    OutputFormat::Dxf => "dxf",
                    OutputFormat::Hpgl | OutputFormat::FrameHpgl => "hpgl",
                    _ => "gcode",
                };
                let layer_gcode_cfg = GcodeConfig {
                    multi_pen: MultiPenMode::SinglePen,
                    ..gcode_cfg
                };
                for (idx, p) in pages.iter().enumerate() {
                    if cli.pen_layers {
                        let layers = book
                            .split_page_by_pen(idx)
                            .map_err(|e| (1, e.to_string()))?;
                        let mut pen_files = Vec::with_capacity(layers.len());
                        for (pen_idx, hex_color, layer_book) in layers {
                            let lp = &layer_book.pages()[0];
                            let mut buf = Vec::new();
                            match cli.format {
                                OutputFormat::Svg => layer_book
                                    .write_svg_with_grouping(0, cli.svg_grouping, &mut buf, &cancel)
                                    .map_err(|e| (1, e.to_string()))?,
                                OutputFormat::Dxf => layer_book
                                    .write_dxf(0, &dxf_cfg, &mut buf, &cancel)
                                    .map_err(|e| (1, e.to_string()))?,
                                OutputFormat::Hpgl | OutputFormat::FrameHpgl => layer_book
                                    .write_hpgl(0, &hpgl_cfg, &mut buf, &cancel)
                                    .map_err(|e| (1, e.to_string()))?,
                                _ => layer_book
                                    .write_gcode(0, &layer_gcode_cfg, &mut buf, &cancel)
                                    .map_err(|e| (1, e.to_string()))?,
                            }
                            let [pen_down_mm, air_travel_mm] =
                                if matches!(cli.format, OutputFormat::Gcode | OutputFormat::Hpgl) {
                                    lp.effective_travel_mm(&layer_gcode_cfg)
                                } else {
                                    [lp.travel_mm(), lp.air_travel_mm()]
                                };
                            let layer_est_cfg =
                                if matches!(cli.format, OutputFormat::Svg | OutputFormat::Dxf) {
                                    &default_gcode
                                } else {
                                    &layer_gcode_cfg
                                };
                            let layer_est_s = lp.estimate_duration_seconds(layer_est_cfg);
                            total_est_s += layer_est_s;
                            let hex_bare = hex_color.trim_start_matches('#');
                            let filename =
                                format!("page-{:03}-pen{pen_idx}-{hex_bare}.{ext}", idx + 1);
                            total_bytes += buf.len();
                            staged_files.push((filename.clone(), buf));
                            pen_files.push(serde_json::json!({
                                "pen_index": pen_idx,
                                "color": hex_color,
                                "file": filename,
                                "strokes": lp.stroke_count(),
                                "native_strokes": lp.native_strokes(),
                                "pen_down_mm": round4(pen_down_mm),
                                "air_travel_mm": round4(air_travel_mm),
                                "estimated_seconds": round1(layer_est_s),
                            }));
                        }
                        files.push(serde_json::json!({
                            "page": idx + 1,
                            "pen_layers": true,
                            "strokes": p.stroke_count(),
                            "pen_files": pen_files,
                        }));
                    } else {
                        let mut buf = Vec::new();
                        match cli.format {
                            OutputFormat::Svg => book
                                .write_svg_with_grouping(idx, cli.svg_grouping, &mut buf, &cancel)
                                .map_err(|e| (1, e.to_string()))?,
                            OutputFormat::Dxf => book
                                .write_dxf(idx, &dxf_cfg, &mut buf, &cancel)
                                .map_err(|e| (1, e.to_string()))?,
                            OutputFormat::Hpgl | OutputFormat::FrameHpgl => book
                                .write_hpgl(idx, &hpgl_cfg, &mut buf, &cancel)
                                .map_err(|e| (1, e.to_string()))?,
                            _ => book
                                .write_gcode(idx, &gcode_cfg, &mut buf, &cancel)
                                .map_err(|e| (1, e.to_string()))?,
                        }
                        let [pen_down_mm, air_travel_mm] = if matches!(
                            cli.format,
                            OutputFormat::Gcode
                                | OutputFormat::FrameGcode
                                | OutputFormat::FramePauseGcode
                                | OutputFormat::Hpgl
                                | OutputFormat::FrameHpgl
                        ) {
                            p.effective_travel_mm(&gcode_cfg)
                        } else {
                            [p.travel_mm(), p.air_travel_mm()]
                        };
                        let page_est_s = p.estimate_duration_seconds(est_cfg);
                        total_est_s += page_est_s;
                        let filename = format!("page-{:03}.{ext}", idx + 1);
                        total_bytes += buf.len();
                        staged_files.push((filename.clone(), buf));
                        files.push(serde_json::json!({
                            "page": idx + 1,
                            "file": filename,
                            "strokes": p.stroke_count(),
                            "native_strokes": p.native_strokes(),
                            "pen_down_mm": round4(pen_down_mm),
                            "air_travel_mm": round4(air_travel_mm),
                            "estimated_seconds": round1(page_est_s),
                        }));
                    }
                }
            }
        }
        let mut manifest = serde_json::json!({
            "format": format_name,
            "width_mm": round4(cli.width_mm),
            "height_mm": round4(height_mm),
            "pen_mm": round4(cli.pen_mm),
            "pages": pages.len(),
            "pen_layers": cli.pen_layers,
            "files": files,
        });
        if let Some(profile_id) = cli.resolved_profile {
            manifest["profile"] = serde_json::json!(profile_id);
        }
        let manifest_bytes =
            serde_json::to_vec_pretty(&manifest).map_err(|e| (1, e.to_string()))?;
        staged_files.push(("manifest.json".to_owned(), manifest_bytes));
        fs::create_dir_all(out_dir)
            .map_err(|e| (1, format!("创建输出目录 {} 失败: {e}", out_dir.display())))?;
        write_batch_atomic(out_dir, &staged_files).map_err(|e| (1, e))?;
        if cli.stats {
            let strokes: usize = pages.iter().map(|p| p.stroke_count()).sum();
            let native: usize = pages.iter().map(|p| p.native_strokes()).sum();
            let suffix = fiducial_stats_suffix(cal_spec, cli.format, cli.origin);
            let _ = writeln!(
                io::stderr(),
                "pages={} strokes={} native={} bytes={} est_seconds={:.1} out_dir={}{suffix}",
                pages.len(),
                strokes,
                native,
                total_bytes,
                total_est_s,
                out_dir.display()
            );
        }
        return Ok(());
    }

    let mut out = Vec::new();
    match cli.format {
        OutputFormat::Wsproj => book
            .write(&mut out, &cancel)
            .map_err(|e| (1, e.to_string()))?,
        OutputFormat::Svg => book
            .write_svg_with_grouping(0, cli.svg_grouping, &mut out, &cancel)
            .map_err(|e| (1, e.to_string()))?,
        OutputFormat::Dxf => book
            .write_dxf(0, &dxf_cfg, &mut out, &cancel)
            .map_err(|e| (1, e.to_string()))?,
        OutputFormat::Json => book
            .write_plotter_json_with_max_segment(cli.max_segment_mm, &mut out, &cancel)
            .map_err(|e| (1, e.to_string()))?,
        OutputFormat::Html => {
            html_preview::write_html_preview(cli, &book, &gcode_cfg, cal_spec, &mut out, &cancel)?
        }
        OutputFormat::Gcode | OutputFormat::FrameGcode | OutputFormat::FramePauseGcode => book
            .write_gcode(0, &gcode_cfg, &mut out, &cancel)
            .map_err(|e| (1, e.to_string()))?,
        OutputFormat::Hpgl | OutputFormat::FrameHpgl => book
            .write_hpgl(0, &hpgl_cfg, &mut out, &cancel)
            .map_err(|e| (1, e.to_string()))?,
    }

    write_bytes_to_output(cli, &out)?;

    if cli.stats {
        let pages = book.pages();
        let strokes: usize = pages.iter().map(|p| p.stroke_count()).sum();
        let native: usize = pages.iter().map(|p| p.native_strokes()).sum();
        let eff_cfg = effective_html_gcode_cfg(cli, &gcode_cfg);
        let est_s: f64 = pages
            .iter()
            .map(|p| p.estimate_duration_seconds(&eff_cfg))
            .sum();
        let sr_suffix = stroke_range_stats_suffix(&book);
        let suffix = fiducial_stats_suffix(cal_spec, cli.format, cli.origin);
        let _ = writeln!(
            io::stderr(),
            "pages={} strokes={} native={} bytes={} est_seconds={:.1}{sr_suffix}{suffix}",
            pages.len(),
            strokes,
            native,
            out.len(),
            est_s
        );
    }
    Ok(())
}

fn main() -> ExitCode {
    let cli = match parse_args(env::args().skip(1)) {
        Ok(c) => c,
        Err(msg) => {
            let _ = writeln!(io::stderr(), "{msg}");
            return ExitCode::from(2);
        }
    };
    if cli.help {
        print!("{}", usage());
        return ExitCode::SUCCESS;
    }
    if cli.version {
        println!("panache-plot {}", handwriting_core::app_version());
        return ExitCode::SUCCESS;
    }
    if cli.list_papers {
        for &(name, w, h) in writerstudio::paper_presets() {
            println!("{name}\t{w}x{h} mm\t({name}-landscape: {h}x{w} mm)");
        }
        return ExitCode::SUCCESS;
    }
    if cli.list_profiles {
        let bytes = if cli.format_set && cli.format == OutputFormat::Json {
            let mut buf = match serde_json::to_vec_pretty(&profiles::profiles_json()) {
                Ok(b) => b,
                Err(err) => {
                    let _ = writeln!(io::stderr(), "{err}");
                    return ExitCode::from(1);
                }
            };
            buf.push(b'\n');
            buf
        } else {
            profiles::format_profiles_table().into_bytes()
        };
        let stdout = io::stdout();
        let mut handle = stdout.lock();
        if let Err(err) = handle.write_all(&bytes).and_then(|_| handle.flush())
            && err.kind() != io::ErrorKind::BrokenPipe
        {
            let _ = writeln!(io::stderr(), "写入 stdout 失败: {err}");
            return ExitCode::from(1);
        }
        return ExitCode::SUCCESS;
    }
    match run(&cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err((code, msg)) => {
            let _ = writeln!(io::stderr(), "{msg}");
            ExitCode::from(code)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_margins_mm_supports_one_two_and_four_values() {
        assert_eq!(parse_margins_mm("12").unwrap(), [12.0, 12.0, 12.0, 12.0]);
        assert_eq!(parse_margins_mm("10,14").unwrap(), [10.0, 14.0, 10.0, 14.0]);
        assert_eq!(
            parse_margins_mm("8, 12, 16, 20").unwrap(),
            [8.0, 12.0, 16.0, 20.0]
        );
        assert!(parse_margins_mm("1,2,3").is_err());
        assert!(parse_margins_mm("NaN").is_err());
        assert!(parse_margins_mm("-1").is_err());
        assert!(parse_margins_mm("201").is_err());
    }

    #[test]
    fn resolve_physical_layout_preserves_legacy_and_selects_exact_aspect() {
        let base = Cli::default();
        assert!(
            resolve_physical_layout(&base, 210.0, Limits::default().max_pixels)
                .unwrap()
                .is_none()
        );

        // A4 (210x297, 5.0 mm) picks exact ratio 1680x2376 (8.0 px/mm, >= 40 px glyph, 0.0000 mm error).
        let a4 = Cli {
            width_mm: 210.0,
            height_mm: Some(297.0),
            font_size_mm: Some(5.0),
            ..Cli::default()
        };
        let l_a4 = resolve_physical_layout(&a4, 297.0, Limits::default().max_pixels)
            .unwrap()
            .unwrap();
        assert_eq!((l_a4.canvas_w, l_a4.canvas_h), (1680, 2376));
        assert!((l_a4.font_size_px - 40.0).abs() < 1e-4);

        // A5 (148x210, 4.6 mm) picks exact ratio 1332x1890 (9.0 px/mm, >= 40 px glyph, 0.0000 mm error).
        let a5 = Cli {
            width_mm: 148.0,
            height_mm: Some(210.0),
            font_size_mm: Some(4.6),
            line_spacing_mm: Some(8.0),
            margin_mm: Some([0.0, 14.0, 16.0, 14.0]),
            first_line_y_mm: Some(24.0),
            ..Cli::default()
        };
        let l_a5 = resolve_physical_layout(&a5, 210.0, Limits::default().max_pixels)
            .unwrap()
            .unwrap();
        assert_eq!((l_a5.canvas_w, l_a5.canvas_h), (1332, 1890));
        assert!(l_a5.ruled);
        assert!((l_a5.margins_px[0] - 144.0).abs() < 1e-3); // (24 - 8) * 9 = 144 px

        // A3 (297x420) small font 3.5 mm upscales up to max_w (<= 4000 px height bound).
        let a3 = Cli {
            width_mm: 297.0,
            height_mm: Some(420.0),
            font_size_mm: Some(3.5),
            ..Cli::default()
        };
        let l_a3 = resolve_physical_layout(&a3, 420.0, Limits::default().max_pixels)
            .unwrap()
            .unwrap();
        assert!(l_a3.canvas_w >= 2800 && l_a3.canvas_h <= 4000);
        assert!(
            u64::from(l_a3.canvas_w) * u64::from(l_a3.canvas_h) <= Limits::default().max_pixels
        );

        // Mutual exclusion & calibration & invalid bounds return errors.
        let bad_fs = Cli {
            font_size_mm: Some(4.6),
            font_size_set: true,
            ..Cli::default()
        };
        assert!(resolve_physical_layout(&bad_fs, 210.0, Limits::default().max_pixels).is_err());

        let bad_ls = Cli {
            line_spacing_mm: Some(8.0),
            line_spacing: Some(60.0),
            ..Cli::default()
        };
        assert!(resolve_physical_layout(&bad_ls, 210.0, Limits::default().max_pixels).is_err());

        let bad_cal = Cli {
            line_spacing_mm: Some(8.0),
            calibration: true,
            ..Cli::default()
        };
        assert!(resolve_physical_layout(&bad_cal, 210.0, Limits::default().max_pixels).is_err());

        let bad_y1 = Cli {
            line_spacing_mm: Some(8.0),
            first_line_y_mm: Some(6.0),
            ..Cli::default()
        };
        assert!(resolve_physical_layout(&bad_y1, 210.0, Limits::default().max_pixels).is_err());

        // Strict inequality rejects sub-micrometer inversions without 1e-6 slack.
        let tiny_ls = Cli {
            font_size_mm: Some(8.0),
            line_spacing_mm: Some(8.0 - 5e-7),
            ..Cli::default()
        };
        assert!(resolve_physical_layout(&tiny_ls, 210.0, Limits::default().max_pixels).is_err());

        let tiny_y1 = Cli {
            line_spacing_mm: Some(8.0),
            first_line_y_mm: Some(8.0 - 5e-7),
            ..Cli::default()
        };
        assert!(resolve_physical_layout(&tiny_y1, 210.0, Limits::default().max_pixels).is_err());

        // Tight horizontal and vertical/ruled boundaries where exact equality or f32 rounding fails.
        let tight_h = Cli {
            width_mm: 148.0,
            height_mm: Some(210.0),
            font_size_mm: Some(5.0),
            margin_mm: Some([0.0, 71.5, 0.0, 71.500_01]),
            ..Cli::default()
        };
        assert!(resolve_physical_layout(&tight_h, 210.0, Limits::default().max_pixels).is_err());

        let tight_v_ruled = Cli {
            width_mm: 148.0,
            height_mm: Some(210.0),
            font_size_mm: Some(5.0),
            line_spacing_mm: Some(8.0),
            margin_mm: Some([100.0, 14.0, 102.0, 14.0]),
            ruled: true,
            ..Cli::default()
        };
        assert!(
            resolve_physical_layout(&tight_v_ruled, 210.0, Limits::default().max_pixels).is_err()
        );

        let tight_f32_round = Cli {
            width_mm: 148.0,
            height_mm: Some(210.0),
            font_size_mm: Some(4.6),
            line_spacing_mm: Some(8.0),
            margin_mm: Some([100.0, 14.0, 101.999_999_9, 14.0]),
            ruled: true,
            ..Cli::default()
        };
        assert!(
            resolve_physical_layout(&tight_f32_round, 210.0, Limits::default().max_pixels).is_err()
        );

        let tight_f32_w = Cli {
            width_mm: 148.0,
            height_mm: Some(210.0),
            font_size_mm: Some(5.0),
            margin_mm: Some([10.0, 71.5, 10.0, 71.499_99]),
            ..Cli::default()
        };
        let res_w = resolve_physical_layout(&tight_f32_w, 210.0, Limits::default().max_pixels);
        if let Ok(Some(l)) = res_w {
            assert!(l.margins_px[3] + l.margins_px[1] + l.font_size_px <= l.canvas_w as f32);
        }
    }
}
