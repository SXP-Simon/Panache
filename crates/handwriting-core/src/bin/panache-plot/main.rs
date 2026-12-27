//! Headless UNIX command-line frontend for Panache's offline pen-plotter engine.
//!
//! Reads Markdown/LaTeX from stdin (or `--input`) and writes deterministic
//! `panache-plotter` v1 JSON, offline GRBL/Marlin G-code, HP-GL, 1:1 mm SVG,
//! or WriterStudio `.wsproj` directly to stdout (or `--output`) without
//! starting a GUI, HTTP daemon, or touching serial/USB hardware.

mod prep;

use handwriting_core::{
    Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest, document,
    writerstudio::{
        self, CalibrationSpec, Compensation, GcodeConfig, GcodeMode, GcodeOrigin, HpglConfig, Mode,
        MultiPenMode, Options, PenLift, ServoDialect, SvgGrouping, TwoPointAlign,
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
    Svg,
    Wsproj,
}

#[derive(Debug)]
struct Cli {
    help: bool,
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
    width_mm: f64,
    height_mm: Option<f64>,
    pen_mm: f64,
    layout: LayoutStyle,
    font_size: f32,
    line_spacing: Option<f32>,
    ruled: bool,
    seed: u64,
    mode: Mode,
    compensation: Compensation,
    page: Option<usize>,
    all_pages: bool,
    svg_grouping: SvgGrouping,
    max_segment_mm: Option<f64>,
    origin: GcodeOrigin,
    origin_set: bool,
    offset_mm: [f64; 2],
    offset_set: bool,
    angle_deg: f64,
    angle_set: bool,
    two_point_align: Option<TwoPointAlign>,
    servo_lift: bool,
    servo_dialect: ServoDialect,
    merge_gap_mm: f64,
    dot_dwell_ms: u16,
    pause_on_color: bool,
    bed_mm: Option<[f64; 2]>,
    velocity_cm_s: Option<u8>,
    stats: bool,
}

impl Default for Cli {
    fn default() -> Self {
        Self {
            help: false,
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
            width_mm: 148.0,
            height_mm: None,
            pen_mm: 0.35,
            layout: LayoutStyle::Homework,
            font_size: 34.0,
            line_spacing: None,
            ruled: false,
            seed: 42,
            mode: Mode::Hybrid,
            compensation: Compensation::Off,
            page: None,
            all_pages: false,
            svg_grouping: SvgGrouping::Blocks,
            max_segment_mm: None,
            origin: GcodeOrigin::BottomLeft,
            origin_set: false,
            offset_mm: [0.0, 0.0],
            offset_set: false,
            angle_deg: 0.0,
            angle_set: false,
            two_point_align: None,
            servo_lift: false,
            servo_dialect: ServoDialect::GrblM3,
            merge_gap_mm: 0.0,
            dot_dwell_ms: 0,
            pause_on_color: false,
            bed_mm: None,
            velocity_cm_s: None,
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
  -i, --input <path|->               输入 Markdown/LaTeX/.docx/.pdf 文件（默认 -，读取 stdin）
  -o, --output <path|->              输出路径（默认 -，写入 stdout，无杂讯日志）
  --out-dir <dir>                    单次排版批量导出全部页面到目录（含 manifest.json；不可与 -o / --page 联用）
  --font <path>                      主字库路径（.ttf/.otf/.svg 单线字体；非标定模式必填）
  --fallback-font <path>             回退字库路径，可重复指定（如为 .svg 单线字挂载中文字库）
  --raw                              跳过 Markdown/LaTeX 预处理，按引擎内部标记或文档提取原文直传
  --calibration                      生成纯矢量四分区硬件标定样张（无需 --font）
  --stats                            将笔画数、预估耗时及标定靶标坐标输出至 stderr

版面与轨迹:
  -f, --format <fmt>                 json | gcode | frame-gcode | frame-pause-gcode | hpgl | svg | wsproj
  --width-mm <f64>                   纸张物理宽度 mm（默认 148）
  --height-mm <f64>                  纸张物理高度 mm（可选，默认匹配标准竖版如 148→210 A5，否则 width×√2）
  --pen-mm <f64>                     笔尖直径 mm（默认 0.35）
  --layout <standard|homework>       排版样式（默认 homework）
  --font-size <f32>                  基础字号 px（默认 34）
  --line-spacing <f32>               行距 px（可选，默认 round(font_size × 1.85)）
  --ruled                            启用横线信纸参考辅助线
  --hand-drawn-tables                为表格边框启用手绘自然微抖动
  --seed <u64>                       确定性随机种子（默认 42）
  --mode <hybrid|centerline>         轨迹提取模式（默认 hybrid）
  --compensation <off|light|full>    笔宽补偿等级（默认 off）
  --page <N>                         导出指定页码（1-based，单页格式默认 1）
  --all-pages                        导出全部页面（仅支持 json 与 wsproj，或配合 --out-dir）

格式与机床选项:
  --svg-grouping <g>                 blocks | by-color | by-kind（默认 blocks）
  --max-segment-mm <f64>             JSON 等弧长细分步长 mm（0.1..=50，适配 SCARA/连杆臂）
  --origin <bottom-left|top-left>    G-code/HP-GL 坐标原点（默认 bottom-left）
  --offset-mm <dx,dy>                G-code/HP-GL 平移偏移 mm（默认 0,0）
  --angle-deg <deg>                  G-code/HP-GL 纸张旋转角度（-180..=180）
  --two-point-align <8个数>          两点斜纸刚体对齐：pax,pay,pbx,pby,max,may,mbx,mby
  --lift <z|servo>                   G-code 抬笔机构（默认 z）
  --servo-dialect <d>                grbl-m3 | laser-m3-m5 | marlin-m280（默认 grbl-m3）
  --merge-gap-mm <f64>               微间隙接笔阈值 mm（0..=1，默认 0 关闭）
  --dot-dwell-ms <u16>               短点额外驻留 ms（0..=2000，默认 0）
  --pause-on-color                   G-code 多色分组并插入 M0 换笔暂停
  --bed-mm <W,H>                     机床行程前检上限 mm（如 210,297）
  --velocity-cm-s <u8>               HP-GL 笔速 VS 参数（1..=120 cm/s）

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
            "--hand-drawn-tables" => cli.hand_drawn_tables = true,
            "--all-pages" => cli.all_pages = true,
            "--pause-on-color" => cli.pause_on_color = true,
            "--stats" => cli.stats = true,
            "-f" | "--format" => {
                let v = next_value(&mut args, &flag)?;
                cli.format = match v.as_str() {
                    "json" => OutputFormat::Json,
                    "gcode" => OutputFormat::Gcode,
                    "frame-gcode" => OutputFormat::FrameGcode,
                    "frame-pause-gcode" => OutputFormat::FramePauseGcode,
                    "hpgl" => OutputFormat::Hpgl,
                    "svg" => OutputFormat::Svg,
                    "wsproj" => OutputFormat::Wsproj,
                    _ => {
                        return Err(format!(
                            "不支持的输出格式: {v}（可选: json, gcode, frame-gcode, frame-pause-gcode, hpgl, svg, wsproj）"
                        ));
                    }
                };
            }
            "--width-mm" => {
                let v = next_value(&mut args, &flag)?;
                cli.width_mm = v
                    .parse()
                    .map_err(|_| format!("--width-mm 不是有效数字: {v}"))?;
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
            "--layout" => {
                let v = next_value(&mut args, &flag)?;
                cli.layout = match v.as_str() {
                    "standard" => LayoutStyle::Standard,
                    "homework" => LayoutStyle::Homework,
                    _ => return Err(format!("--layout 仅支持 standard 或 homework，收到: {v}")),
                };
            }
            "--font-size" => {
                let v = next_value(&mut args, &flag)?;
                cli.font_size = v
                    .parse()
                    .map_err(|_| format!("--font-size 不是有效数字: {v}"))?;
            }
            "--line-spacing" => {
                let v = next_value(&mut args, &flag)?;
                cli.line_spacing = Some(
                    v.parse()
                        .map_err(|_| format!("--line-spacing 不是有效数字: {v}"))?,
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
                    _ => {
                        return Err(format!(
                            "--compensation 仅支持 off、light 或 full，收到: {v}"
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
            "--svg-grouping" => {
                let v = next_value(&mut args, &flag)?;
                cli.svg_grouping = match v.as_str() {
                    "blocks" => SvgGrouping::Blocks,
                    "by-color" => SvgGrouping::ByColor,
                    "by-kind" => SvgGrouping::ByKind,
                    _ => {
                        return Err(format!(
                            "--svg-grouping 仅支持 blocks、by-color 或 by-kind，收到: {v}"
                        ));
                    }
                };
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
            }
            "--servo-dialect" => {
                let v = next_value(&mut args, &flag)?;
                cli.servo_dialect = match v.as_str() {
                    "grbl-m3" => ServoDialect::GrblM3,
                    "laser-m3-m5" => ServoDialect::LaserM3M5,
                    "marlin-m280" => ServoDialect::MarlinM280,
                    _ => {
                        return Err(format!(
                            "--servo-dialect 仅支持 grbl-m3、laser-m3-m5 或 marlin-m280，收到: {v}"
                        ));
                    }
                };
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
            "--velocity-cm-s" => {
                let v = next_value(&mut args, &flag)?;
                cli.velocity_cm_s = Some(
                    v.parse()
                        .map_err(|_| format!("--velocity-cm-s 不是有效整数: {v}"))?,
                );
            }
            other => {
                return Err(format!(
                    "未知参数: {other}（运行 panache-plot --help 查看用法）"
                ));
            }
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
    let selected_page = if cli.all_pages || cli.out_dir.is_some() {
        None
    } else {
        Some(cli.page.unwrap_or(1))
    };
    Options {
        width_mm: cli.width_mm,
        pen_mm: cli.pen_mm,
        compensation: cli.compensation,
        mode: cli.mode,
        page: selected_page,
    }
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
    let effective_spacing = cli
        .line_spacing
        .unwrap_or_else(|| (cli.font_size * 1.85).round());
    if effective_spacing < cli.font_size {
        return Err("--line-spacing 不能小于 --font-size".to_owned());
    }
    build_options(cli).validate().map_err(|e| e.message)?;
    build_gcode_config(cli).validate().map_err(|e| e.message)?;
    build_hpgl_config(cli).validate().map_err(|e| e.message)?;
    if let Some(step) = cli.max_segment_mm
        && (!step.is_finite() || !(0.1..=50.0).contains(&step))
    {
        return Err("--max-segment-mm 须在 0.1 到 50 mm 之间".to_owned());
    }
    if let Some(dir) = &cli.out_dir
        && dir.as_os_str().is_empty()
    {
        return Err("--out-dir 不能为空".to_owned());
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
    let single_page_format = matches!(
        cli.format,
        OutputFormat::Svg
            | OutputFormat::Gcode
            | OutputFormat::FrameGcode
            | OutputFormat::FramePauseGcode
            | OutputFormat::Hpgl
    );
    if cli.all_pages && cli.out_dir.is_none() && single_page_format {
        return Err(
            "单页格式（svg / gcode / frame-gcode / frame-pause-gcode / hpgl）不支持 --all-pages，请改用 --page <N>、--out-dir <dir> 或切换为 json / wsproj"
                .to_owned(),
        );
    }
    let machine_format = matches!(
        cli.format,
        OutputFormat::Gcode
            | OutputFormat::FrameGcode
            | OutputFormat::FramePauseGcode
            | OutputFormat::Hpgl
    );
    if !machine_format
        && (cli.origin_set || cli.offset_set || cli.angle_set || cli.two_point_align.is_some())
    {
        return Err(
            "--origin / --offset-mm / --angle-deg / --two-point-align 仅适用于 gcode / frame-gcode / frame-pause-gcode / hpgl 格式"
                .to_owned(),
        );
    }
    if cli.calibration {
        if cli.font.is_some() || !cli.fallback_fonts.is_empty() || cli.input.is_some() {
            return Err("标定样张模式不需要且不接受 --font / --fallback-font / --input".to_owned());
        }
        if cli.raw || cli.hand_drawn_tables {
            return Err("标定样张模式不接受 --raw 或 --hand-drawn-tables".to_owned());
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

fn load_manuscript_text(cli: &Cli, limits: &Limits) -> Result<String, (u8, String)> {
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
            extracted.text
        } else {
            prep::prepare(&extracted.text)
        });
    }
    let raw = read_text(cli.input.as_deref()).map_err(|e| (1, e))?;
    Ok(if cli.raw { raw } else { prep::prepare(&raw) })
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
    let (fa, fb) = if matches!(format, OutputFormat::Svg | OutputFormat::Json) {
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

fn build_gcode_config(cli: &Cli) -> GcodeConfig {
    let lift = if cli.servo_lift {
        PenLift::Servo {
            pen_up_pwm: 30,
            pen_down_pwm: 90,
            dwell_ms: 120,
            dialect: cli.servo_dialect,
            servo_pin: 0,
        }
    } else {
        PenLift::default()
    };
    GcodeConfig {
        lift,
        origin: cli.origin,
        offset_mm: cli.offset_mm,
        angle_deg: cli.angle_deg,
        two_point_align: cli.two_point_align,
        mode: match cli.format {
            OutputFormat::FrameGcode => GcodeMode::Frame,
            OutputFormat::FramePauseGcode => GcodeMode::FrameThenPause,
            _ => GcodeMode::Plot,
        },
        multi_pen: if cli.pause_on_color {
            MultiPenMode::PauseOnColor
        } else {
            MultiPenMode::SinglePen
        },
        bed_mm: cli.bed_mm,
        dot_dwell_ms: cli.dot_dwell_ms,
        merge_gap_mm: cli.merge_gap_mm,
        ..GcodeConfig::default()
    }
}

fn build_hpgl_config(cli: &Cli) -> HpglConfig {
    HpglConfig {
        origin: cli.origin,
        offset_mm: cli.offset_mm,
        angle_deg: cli.angle_deg,
        two_point_align: cli.two_point_align,
        velocity_cm_s: cli.velocity_cm_s,
        bed_mm: cli.bed_mm,
        merge_gap_mm: cli.merge_gap_mm,
        ..HpglConfig::default()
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

fn run(cli: &Cli) -> Result<(), (u8, String)> {
    let cancel = Cancellation::default();
    let height_mm = resolve_height_mm(cli);
    let gcode_cfg = build_gcode_config(cli);
    let hpgl_cfg = build_hpgl_config(cli);
    let cal_spec = cli.calibration.then_some(CalibrationSpec {
        width_mm: cli.width_mm,
        height_mm,
        pen_mm: cli.pen_mm,
    });
    let book = if let Some(spec) = cal_spec {
        writerstudio::calibration_book(spec).map_err(|e| (2, e.to_string()))?
    } else {
        let limits = Limits::default();
        let text = load_manuscript_text(cli, &limits)?;
        handwriting_core::validate_document(&text, &limits).map_err(map_core_error)?;
        let font_path = cli.font.as_deref().unwrap();
        let primary = read_font_file(font_path).map_err(|e| (1, e))?;
        let mut fallbacks = Vec::with_capacity(cli.fallback_fonts.len());
        for fb in &cli.fallback_fonts {
            fallbacks.push(read_font_file(fb).map_err(|e| (1, e))?);
        }
        let fonts = FontBook::new_with_math_fallbacks(&primary, &fallbacks, &text)
            .map_err(|e| (1, e.to_string()))?;
        let height_ratio = height_mm / cli.width_mm;
        let canvas_w = 1000u32;
        let canvas_h = ((f64::from(canvas_w) * height_ratio).round() as u32).clamp(200, 4000);
        let line_spacing = cli
            .line_spacing
            .unwrap_or_else(|| (cli.font_size * 1.85).round());
        let options = build_options(cli);
        let plotter_format = if cli.out_dir.is_some() {
            writerstudio::PlotterFormat::Wsproj
        } else {
            match cli.format {
                OutputFormat::Wsproj => writerstudio::PlotterFormat::Wsproj,
                OutputFormat::Svg => writerstudio::PlotterFormat::Svg,
                OutputFormat::Json => writerstudio::PlotterFormat::Json,
                OutputFormat::Gcode | OutputFormat::FrameGcode | OutputFormat::FramePauseGcode => {
                    writerstudio::PlotterFormat::Gcode
                }
                OutputFormat::Hpgl => writerstudio::PlotterFormat::Hpgl,
            }
        };
        let params = Parameters {
            width: Some(canvas_w),
            height: Some(canvas_h),
            left_margin: 60.0,
            right_margin: 60.0,
            top_margin: 72.0,
            bottom_margin: 60.0,
            line_spacing,
            font_size: cli.font_size,
            layout_style: cli.layout,
            underlined: cli.ruled,
            hand_drawn_tables: cli.hand_drawn_tables,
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
        let request = RenderRequest {
            text,
            params,
            fonts,
            limits,
            background: None,
            extra_backgrounds: Vec::new(),
        };
        writerstudio::generate(&request, options, &cancel, |_| Ok(())).map_err(map_core_error)?
    };

    if let Some(out_dir) = &cli.out_dir {
        let format_name = match cli.format {
            OutputFormat::Json => "json",
            OutputFormat::Gcode => "gcode",
            OutputFormat::FrameGcode => "frame-gcode",
            OutputFormat::FramePauseGcode => "frame-pause-gcode",
            OutputFormat::Hpgl => "hpgl",
            OutputFormat::Svg => "svg",
            OutputFormat::Wsproj => "wsproj",
        };
        let round4 = |v: f64| (v * 10000.0).round() / 10000.0;
        let round1 = |v: f64| (v * 10.0).round() / 10.0;
        let pages = book.pages();
        let default_gcode = GcodeConfig::default();
        let est_cfg = if matches!(cli.format, OutputFormat::Json | OutputFormat::Wsproj) {
            &default_gcode
        } else {
            &gcode_cfg
        };
        let mut staged_files: Vec<(String, Vec<u8>)> = Vec::new();
        let mut files = Vec::new();
        let mut total_bytes = 0usize;
        match cli.format {
            OutputFormat::Json | OutputFormat::Wsproj => {
                let mut buf = Vec::new();
                let filename = if cli.format == OutputFormat::Json {
                    book.write_plotter_json_with_max_segment(cli.max_segment_mm, &mut buf, &cancel)
                        .map_err(|e| (1, e.to_string()))?;
                    "book.plotter.json"
                } else {
                    book.write(&mut buf, &cancel)
                        .map_err(|e| (1, e.to_string()))?;
                    "book.wsproj"
                };
                total_bytes += buf.len();
                let strokes: usize = pages.iter().map(|p| p.stroke_count()).sum();
                let native: usize = pages.iter().map(|p| p.native_strokes()).sum();
                let pen_down_mm: f64 = pages.iter().map(|p| p.travel_mm()).sum();
                let air_travel_mm: f64 = pages.iter().map(|p| p.air_travel_mm()).sum();
                let est_s: f64 = pages
                    .iter()
                    .map(|p| p.estimate_duration_seconds(est_cfg))
                    .sum();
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
            | OutputFormat::Gcode
            | OutputFormat::FrameGcode
            | OutputFormat::FramePauseGcode
            | OutputFormat::Hpgl => {
                let ext = match cli.format {
                    OutputFormat::Svg => "svg",
                    OutputFormat::Hpgl => "hpgl",
                    _ => "gcode",
                };
                for (idx, p) in pages.iter().enumerate() {
                    let mut buf = Vec::new();
                    match cli.format {
                        OutputFormat::Svg => book
                            .write_svg_with_grouping(idx, cli.svg_grouping, &mut buf, &cancel)
                            .map_err(|e| (1, e.to_string()))?,
                        OutputFormat::Hpgl => book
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
                    ) {
                        p.effective_travel_mm(&gcode_cfg)
                    } else {
                        [p.travel_mm(), p.air_travel_mm()]
                    };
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
                        "estimated_seconds": round1(p.estimate_duration_seconds(est_cfg)),
                    }));
                }
            }
        }
        let manifest = serde_json::json!({
            "format": format_name,
            "width_mm": round4(cli.width_mm),
            "height_mm": round4(height_mm),
            "pen_mm": round4(cli.pen_mm),
            "pages": pages.len(),
            "files": files,
        });
        let manifest_bytes =
            serde_json::to_vec_pretty(&manifest).map_err(|e| (1, e.to_string()))?;
        staged_files.push(("manifest.json".to_owned(), manifest_bytes));
        fs::create_dir_all(out_dir)
            .map_err(|e| (1, format!("创建输出目录 {} 失败: {e}", out_dir.display())))?;
        write_batch_atomic(out_dir, &staged_files).map_err(|e| (1, e))?;
        if cli.stats {
            let strokes: usize = pages.iter().map(|p| p.stroke_count()).sum();
            let native: usize = pages.iter().map(|p| p.native_strokes()).sum();
            let est_s: f64 = pages
                .iter()
                .map(|p| p.estimate_duration_seconds(est_cfg))
                .sum();
            let suffix = fiducial_stats_suffix(cal_spec, cli.format, cli.origin);
            let _ = writeln!(
                io::stderr(),
                "pages={} strokes={} native={} bytes={} est_seconds={:.1} out_dir={}{suffix}",
                pages.len(),
                strokes,
                native,
                total_bytes,
                est_s,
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
        OutputFormat::Json => book
            .write_plotter_json_with_max_segment(cli.max_segment_mm, &mut out, &cancel)
            .map_err(|e| (1, e.to_string()))?,
        OutputFormat::Gcode | OutputFormat::FrameGcode | OutputFormat::FramePauseGcode => book
            .write_gcode(0, &gcode_cfg, &mut out, &cancel)
            .map_err(|e| (1, e.to_string()))?,
        OutputFormat::Hpgl => book
            .write_hpgl(0, &hpgl_cfg, &mut out, &cancel)
            .map_err(|e| (1, e.to_string()))?,
    }

    match &cli.output {
        Some(path) => write_output_atomic(path, &out).map_err(|e| (1, e))?,
        None => {
            let stdout = io::stdout();
            let mut handle = stdout.lock();
            if let Err(err) = handle.write_all(&out).and_then(|_| handle.flush()) {
                if err.kind() == io::ErrorKind::BrokenPipe {
                    return Ok(());
                }
                return Err((1, format!("写入 stdout 失败: {err}")));
            }
        }
    }

    if cli.stats {
        let pages = book.pages();
        let strokes: usize = pages.iter().map(|p| p.stroke_count()).sum();
        let native: usize = pages.iter().map(|p| p.native_strokes()).sum();
        let est_s: f64 = pages
            .iter()
            .map(|p| p.estimate_duration_seconds(&gcode_cfg))
            .sum();
        let suffix = fiducial_stats_suffix(cal_spec, cli.format, cli.origin);
        let _ = writeln!(
            io::stderr(),
            "pages={} strokes={} native={} bytes={} est_seconds={:.1}{suffix}",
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
    match run(&cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err((code, msg)) => {
            let _ = writeln!(io::stderr(), "{msg}");
            ExitCode::from(code)
        }
    }
}
