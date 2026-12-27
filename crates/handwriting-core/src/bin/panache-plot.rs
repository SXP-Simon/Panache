//! Headless UNIX command-line frontend for Panache's offline pen-plotter engine.
//!
//! Reads Markdown/LaTeX from stdin (or `--input`) and writes deterministic
//! `panache-plotter` v1 JSON, offline GRBL/Marlin G-code, HP-GL, 1:1 mm SVG,
//! or WriterStudio `.wsproj` directly to stdout (or `--output`) without
//! starting a GUI, HTTP daemon, or touching serial/USB hardware.

use handwriting_core::{
    Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
    writerstudio::{
        self, CalibrationSpec, Compensation, GcodeConfig, GcodeMode, HpglConfig, Mode,
        MultiPenMode, Options, PenLift, ServoDialect, SvgGrouping,
    },
};
use std::{
    env,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

const MAX_INPUT_BYTES: u64 = 4 * 1024 * 1024;
const MAX_FONT_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OutputFormat {
    Json,
    Gcode,
    FrameGcode,
    Hpgl,
    Svg,
    Wsproj,
}

#[derive(Debug)]
struct Cli {
    help: bool,
    input: Option<PathBuf>,
    output: Option<PathBuf>,
    font: Option<PathBuf>,
    fallback_fonts: Vec<PathBuf>,
    calibration: bool,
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
            font: None,
            fallback_fonts: Vec::new(),
            calibration: false,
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
  -i, --input <path|->               输入 Markdown/LaTeX 文件（默认 -，读取 stdin）
  -o, --output <path|->              输出路径（默认 -，写入 stdout，无杂讯日志）
  --font <path>                      主字库路径（.ttf/.otf/.svg 单线字体；非标定模式必填）
  --fallback-font <path>             回退字库路径，可重复指定（如为 .svg 单线字挂载中文字库）
  --calibration                      生成纯矢量四分区硬件标定样张（无需 --font）
  --stats                            将笔画数与预估耗时等摘要输出至 stderr

版面与轨迹:
  -f, --format <fmt>                 json | gcode | frame-gcode | hpgl | svg | wsproj（默认 json）
  --width-mm <f64>                   纸张物理宽度 mm（默认 148）
  --height-mm <f64>                  纸张物理高度 mm（可选，默认按 width × √2）
  --pen-mm <f64>                     笔尖直径 mm（默认 0.35）
  --layout <standard|homework>       排版样式（默认 homework）
  --font-size <f32>                  基础字号 px（默认 34）
  --line-spacing <f32>               行距 px（可选，默认 round(font_size × 1.85)）
  --ruled                            启用横线信纸参考辅助线
  --seed <u64>                       确定性随机种子（默认 42）
  --mode <hybrid|centerline>         轨迹提取模式（默认 hybrid）
  --compensation <off|light|full>    笔宽补偿等级（默认 off）
  --page <N>                         导出指定页码（1-based，单页格式默认 1）
  --all-pages                        导出全部页面（仅支持 json 与 wsproj）

格式与机床选项:
  --svg-grouping <g>                 blocks | by-color | by-kind（默认 blocks）
  --max-segment-mm <f64>             JSON 等弧长细分步长 mm（0.1..=50，适配 SCARA/连杆臂）
  --lift <z|servo>                   G-code 抬笔机构（默认 z）
  --servo-dialect <d>                grbl-m3 | laser-m3-m5 | marlin-m280（默认 grbl-m3）
  --merge-gap-mm <f64>               微间隙接笔阈值 mm（0..=1，默认 0 关闭）
  --dot-dwell-ms <u16>               短点额外驻留 ms（0..=2000，默认 0）
  --pause-on-color                   G-code 多色分组并插入 M0 换笔暂停
  --bed-mm <W,H>                     机床行程前检上限 mm（如 210,297）
  --velocity-cm-s <u8>               HP-GL 笔速 VS 参数（1..=120 cm/s）

管道示例:
  panache-plot --calibration --format gcode -o cal.gcode
  echo 'E = mc^2' | panache-plot --font EMS.svg --fallback-font 霞鹜文楷.ttf --format svg | vpype read - stat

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

fn parse_pair_mm(s: &str) -> Result<[f64; 2], String> {
    let (w, h) = s
        .split_once(',')
        .ok_or_else(|| format!("--bed-mm 格式须为 W,H（例如 210,297），实际收到: {s}"))?;
    let bw = w
        .trim()
        .parse::<f64>()
        .map_err(|_| format!("--bed-mm 宽度不是有效数字: {w}"))?;
    let bh = h
        .trim()
        .parse::<f64>()
        .map_err(|_| format!("--bed-mm 高度不是有效数字: {h}"))?;
    Ok([bw, bh])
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
            "-o" | "--output" => cli.output = parse_path_arg(next_value(&mut args, &flag)?),
            "--font" => cli.font = Some(PathBuf::from(next_value(&mut args, &flag)?)),
            "--fallback-font" => {
                cli.fallback_fonts
                    .push(PathBuf::from(next_value(&mut args, &flag)?));
            }
            "--calibration" => cli.calibration = true,
            "--ruled" => cli.ruled = true,
            "--all-pages" => cli.all_pages = true,
            "--pause-on-color" => cli.pause_on_color = true,
            "--stats" => cli.stats = true,
            "-f" | "--format" => {
                let v = next_value(&mut args, &flag)?;
                cli.format = match v.as_str() {
                    "json" => OutputFormat::Json,
                    "gcode" => OutputFormat::Gcode,
                    "frame-gcode" => OutputFormat::FrameGcode,
                    "hpgl" => OutputFormat::Hpgl,
                    "svg" => OutputFormat::Svg,
                    "wsproj" => OutputFormat::Wsproj,
                    _ => {
                        return Err(format!(
                            "不支持的输出格式: {v}（可选: json, gcode, frame-gcode, hpgl, svg, wsproj）"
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
            "--bed-mm" => cli.bed_mm = Some(parse_pair_mm(&next_value(&mut args, &flag)?)?),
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

fn validate_cli(cli: &Cli) -> Result<(), String> {
    if !cli.width_mm.is_finite() || !(10.0..=1000.0).contains(&cli.width_mm) {
        return Err("--width-mm 须在 10 到 1000 mm 之间".to_owned());
    }
    if let Some(h) = cli.height_mm
        && (!h.is_finite() || !(10.0..=1000.0).contains(&h))
    {
        return Err("--height-mm 须在 10 到 1000 mm 之间".to_owned());
    }
    if !cli.font_size.is_finite() || !(6.0..=400.0).contains(&cli.font_size) {
        return Err("--font-size 须在 6 到 400 px 之间".to_owned());
    }
    if let Some(ls) = cli.line_spacing
        && (!ls.is_finite() || !(6.0..=800.0).contains(&ls))
    {
        return Err("--line-spacing 须在 6 到 800 px 之间".to_owned());
    }
    if cli.all_pages && cli.page.is_some() {
        return Err("--all-pages 与 --page 不能同时使用".to_owned());
    }
    let single_page_format = matches!(
        cli.format,
        OutputFormat::Svg | OutputFormat::Gcode | OutputFormat::FrameGcode | OutputFormat::Hpgl
    );
    if cli.all_pages && single_page_format {
        return Err(
            "单页格式（svg / gcode / frame-gcode / hpgl）不支持 --all-pages，请改用 --page <N> 或切换为 json / wsproj"
                .to_owned(),
        );
    }
    if cli.calibration {
        if cli.all_pages || cli.page.is_some_and(|p| p != 1) {
            return Err("标定样张仅有一页，不能使用 --all-pages 或 --page > 1".to_owned());
        }
    } else if cli.font.is_none() {
        return Err(
            "稿件模式必须通过 --font <path> 指定主字库（或传入 --calibration 生成标定页）"
                .to_owned(),
        );
    }
    Ok(())
}

fn read_bounded(mut reader: impl Read, limit: u64, label: &str) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    reader
        .by_ref()
        .take(limit + 1)
        .read_to_end(&mut buf)
        .map_err(|e| format!("读取{label}失败: {e}"))?;
    if buf.len() as u64 > limit {
        return Err(format!("{label}超出大小上限（{limit} 字节）"));
    }
    Ok(buf)
}

fn read_font_file(path: &Path) -> Result<Vec<u8>, String> {
    let file =
        File::open(path).map_err(|e| format!("打开字体文件 {} 失败: {e}", path.display()))?;
    read_bounded(
        file,
        MAX_FONT_BYTES,
        &format!("字体文件 {}", path.display()),
    )
}

fn read_text(path: Option<&Path>) -> Result<String, String> {
    let bytes = match path {
        Some(p) => {
            let file =
                File::open(p).map_err(|e| format!("打开输入文件 {} 失败: {e}", p.display()))?;
            read_bounded(file, MAX_INPUT_BYTES, &format!("输入文件 {}", p.display()))?
        }
        None => read_bounded(io::stdin(), MAX_INPUT_BYTES, "stdin")?,
    };
    String::from_utf8(bytes).map_err(|e| format!("输入内容不是有效的 UTF-8 文本: {e}"))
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
        mode: if cli.format == OutputFormat::FrameGcode {
            GcodeMode::Frame
        } else {
            GcodeMode::Plot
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
        velocity_cm_s: cli.velocity_cm_s,
        bed_mm: cli.bed_mm,
        merge_gap_mm: cli.merge_gap_mm,
        ..HpglConfig::default()
    }
}

fn run(cli: &Cli) -> Result<(), (u8, String)> {
    let cancel = Cancellation::default();
    let book = if cli.calibration {
        let height_mm = cli
            .height_mm
            .unwrap_or_else(|| (cli.width_mm * std::f64::consts::SQRT_2).round());
        writerstudio::calibration_book(CalibrationSpec {
            width_mm: cli.width_mm,
            height_mm,
            pen_mm: cli.pen_mm,
        })
        .map_err(|e| (2, e.to_string()))?
    } else {
        let text = read_text(cli.input.as_deref()).map_err(|e| (1, e))?;
        let font_path = cli.font.as_deref().unwrap();
        let primary = read_font_file(font_path).map_err(|e| (1, e))?;
        let mut fallbacks = Vec::with_capacity(cli.fallback_fonts.len());
        for fb in &cli.fallback_fonts {
            fallbacks.push(read_font_file(fb).map_err(|e| (1, e))?);
        }
        let fonts = FontBook::new(&primary, &fallbacks).map_err(|e| (1, e.to_string()))?;
        let height_ratio = cli
            .height_mm
            .map_or(std::f64::consts::SQRT_2, |h| h / cli.width_mm);
        let canvas_w = 1000u32;
        let canvas_h = ((f64::from(canvas_w) * height_ratio).round() as u32).clamp(200, 4000);
        let line_spacing = cli
            .line_spacing
            .unwrap_or_else(|| (cli.font_size * 1.85).round());
        let selected_page = if cli.all_pages {
            None
        } else {
            Some(cli.page.unwrap_or(1))
        };
        let options = Options {
            width_mm: cli.width_mm,
            pen_mm: cli.pen_mm,
            compensation: cli.compensation,
            mode: cli.mode,
            page: selected_page,
        };
        let request = RenderRequest {
            text,
            params: Parameters {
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
                strikethrough_probability: 0.0,
                seed: cli.seed,
                preview: false,
                writerstudio: Some(options),
                ..Parameters::default()
            },
            fonts,
            limits: Limits::default(),
            background: None,
            extra_backgrounds: Vec::new(),
        };
        writerstudio::generate(&request, options, &cancel, |_| Ok(()))
            .map_err(|e| (1, e.to_string()))?
    };

    let mut out = Vec::new();
    let gcode_cfg = build_gcode_config(cli);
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
        OutputFormat::Gcode | OutputFormat::FrameGcode => book
            .write_gcode(0, &gcode_cfg, &mut out, &cancel)
            .map_err(|e| (1, e.to_string()))?,
        OutputFormat::Hpgl => book
            .write_hpgl(0, &build_hpgl_config(cli), &mut out, &cancel)
            .map_err(|e| (1, e.to_string()))?,
    }

    match &cli.output {
        Some(path) => fs::write(path, &out)
            .map_err(|e| (1, format!("写入输出文件 {} 失败: {e}", path.display())))?,
        None => {
            let stdout = io::stdout();
            let mut handle = stdout.lock();
            handle
                .write_all(&out)
                .and_then(|_| handle.flush())
                .map_err(|e| (1, format!("写入 stdout 失败: {e}")))?;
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
        let _ = writeln!(
            io::stderr(),
            "pages={} strokes={} native={} bytes={} est_seconds={:.1}",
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
