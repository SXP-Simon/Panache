use crate::{
    Cancellation, Engine, PlotterFormat, State, WriterStudio, delivery, reply, storage::Artifact,
};
use anyhow::{Context, Result, bail, ensure};
use handwriting_core::writerstudio::{Options, Project};
use rmcp::model::CallToolResult;
use serde_json::json;

pub(super) fn export(
    state: &State,
    engine: &mut Engine,
    cancel: &Cancellation,
    input: WriterStudio,
    progress: impl Fn(usize),
) -> Result<CallToolResult> {
    ensure!(input.section != Some(0), "节号从 1 开始。");
    if matches!(
        input.format,
        PlotterFormat::Svg | PlotterFormat::Gcode | PlotterFormat::Hpgl
    ) && input.all_pages
    {
        bail!("SVG、G-code 与 HP-GL 每次导出一页，请省略 all_pages 或改用 wsproj / json。");
    }
    if input.gcode.is_some() && input.format != PlotterFormat::Gcode {
        bail!("gcode 参数仅在 format=\"gcode\" 时可用。");
    }
    if input.hpgl.is_some() && input.format != PlotterFormat::Hpgl {
        bail!("hpgl 参数仅在 format=\"hpgl\" 时可用。");
    }
    if input.svg_grouping != handwriting_core::writerstudio::SvgGrouping::Blocks
        && input.format != PlotterFormat::Svg
    {
        bail!("svg_grouping 参数仅在 format=\"svg\" 时可用。");
    }
    if input.max_segment_mm.is_some() && input.format != PlotterFormat::Json {
        bail!("max_segment_mm 参数仅在 format=\"json\" 时可用。");
    }
    if let Some(step) = input.max_segment_mm {
        ensure!(
            step.is_finite() && (0.1..=50.0).contains(&step),
            "max_segment_mm 须在 0.1 到 50 mm 之间。"
        );
    }
    if !input.calibration && input.calibration_height_mm.is_some() {
        bail!("calibration_height_mm 仅在 calibration=true 时可用。");
    }
    if input.calibration {
        if input.all_pages {
            bail!("硬件标定样张仅包含第 1 页，请省略 all_pages。");
        }
        if input.page.is_some_and(|p| p != 1) {
            bail!("硬件标定样张仅包含第 1 页。");
        }
        if input.dot_dab {
            bail!("硬件标定样张不接受 dot_dab，请保持标定几何原样。");
        }
    }
    let gcode = input.gcode.unwrap_or_default();
    gcode.validate()?;
    let hpgl = input.hpgl.unwrap_or_default();
    hpgl.validate()?;
    let (section, page) = match (input.all_pages, input.page) {
        (true, Some(_)) => bail!("all_pages=true 时请省略 page。"),
        (true, None) => (input.section, None),
        (false, page) => (Some(input.section.unwrap_or(1)), Some(page.unwrap_or(1))),
    };
    let options = Options {
        width_mm: input.width_mm,
        pen_mm: input.pen_mm,
        compensation: input.compensation,
        mode: input.mode,
        dot_dab: input.dot_dab,
        page,
    };
    options.validate()?;
    let draft = state.drafts.snapshot(&input.draft_id, input.revision)?;
    let mut sources = Vec::new();
    let book = if input.calibration {
        let height_mm = if let Some(h) = input.calibration_height_mm {
            h
        } else {
            let (pw, ph) = if let Some(paper) = &draft.paper {
                (paper.width, paper.height)
            } else {
                let params = crate::controls::parameters(&draft, 1, &draft.controls)?;
                (params.width.unwrap_or(2481), params.height.unwrap_or(3507))
            };
            (input.width_mm * f64::from(ph.max(1)) / f64::from(pw.max(1)) * 10_000.0).round()
                / 10_000.0
        };
        let book = handwriting_core::writerstudio::calibration_book(
            handwriting_core::writerstudio::CalibrationSpec {
                width_mm: input.width_mm,
                height_mm,
                pen_mm: input.pen_mm,
            },
        )?;
        sources.push(json!({"calibration": true}));
        progress(1);
        book
    } else {
        let sections = state.drafts.sections(draft.id, draft.revision, section)?;
        engine.plotter_book(&draft, sections, options, cancel, |section, page| {
            sources.push(json!({"section": section, "page": page}));
            progress(sources.len());
        })?
    };
    let pages = book.pages();
    let first = pages.first().context("没有可导出的页面")?;
    cancel.check()?;
    let (artifact, format_name) = match input.format {
        PlotterFormat::Wsproj => (Artifact::WriterStudio, "wsproj"),
        PlotterFormat::Svg => (Artifact::WriterStudioSvg, "svg"),
        PlotterFormat::Json => (Artifact::PlotterJson, "json"),
        PlotterFormat::Gcode => (Artifact::PlotterGcode, "gcode"),
        PlotterFormat::Hpgl => (Artifact::PlotterHpgl, "hpgl"),
    };
    let file = state.storage.export(
        &state.drafts,
        draft.id,
        draft.revision,
        artifact,
        None,
        |out| {
            match input.format {
                PlotterFormat::Wsproj => book.write(out, cancel)?,
                PlotterFormat::Svg => {
                    book.write_svg_with_grouping(0, input.svg_grouping, out, cancel)?
                }
                PlotterFormat::Json => {
                    book.write_plotter_json_with_max_segment(input.max_segment_mm, out, cancel)?
                }
                PlotterFormat::Gcode => book.write_gcode(0, &gcode, out, cancel)?,
                PlotterFormat::Hpgl => book.write_hpgl(0, &hpgl, out, cancel)?,
            }
            Ok((pages.len(), None))
        },
    )?;
    let native = pages.iter().map(Project::native_strokes).sum::<usize>();
    let notice = if input.calibration {
        "离线四分区纯矢量硬件标定样张（含对角基准 A/B 与 5/10 mm 正交尺、0.15..0.50 mm 笔宽重叠尺、4.0..0.05 mm 抬笔/短点驻留阶梯、11 点逆时针圆/折角/三笔「口」回差检测块），不渲染稿件正文，未连接设备。上机前请先抬笔空程核对原点、行程与抬落笔高度。"
    } else {
        match input.format {
            PlotterFormat::Wsproj => {
                "离线静态笔路，笔顺和粗细为近似效果。未连接设备。打开前在 WriterStudio 选择「使用上次使用的参数」，逐页核对旧起点标记、轴向、纸张尺寸、行程、标点和交点。"
            }
            PlotterFormat::Svg => {
                "1:1 物理毫米单线 SVG（不含底纸、字体或设备命令）。未连接设备。可在 WriterStudio 通过「插入 → SVG 矢量图」放入现有页面而不覆盖原工程，也可用于其他写字机工具；导入后请核对尺寸、起点与笔宽。"
            }
            PlotterFormat::Json => {
                "开放 panache-plotter v1 轨迹 JSON（左上原点毫米坐标、预计算横线参考、分块包围盒及 0..1 墨迹压感采样，不含底纸与设备命令）。未连接设备。上机前请在自制脚本或上位机中核对坐标变换、行程、笔宽与抬落笔高度。"
            }
            PlotterFormat::Gcode => {
                "离线确定性 GRBL/grblHAL/Marlin/Klipper G-code（单页，Z 轴抬笔或舵机/模拟输出控制，支持自定义停靠点 park_mm、短点驻留 dot_dwell_ms、微间隙接笔 merge_gap_mm 与可选续写进度标记 progress；拒绝 frame 模式，m73/lcd 勿发给原版 8 位 GRBL 1.1，不含串口操作）。未连接设备。正式落笔前请先抬笔空程核对原点、可达行程、进给速度及抬落笔方向/脉宽。"
            }
            PlotterFormat::Hpgl => {
                "离线确定性 HP-GL（单页，40 整数绘图单位/mm，支持笔速 VS、笔压 force FS1..FS8、自定义停靠点 park_mm、无落笔旋转框定 frame_only、SP1..SP8 笔轮映射、微间隙接笔 merge_gap_mm 与床尺寸预检，不含串口操作）。未连接设备。上机前请在 Inkcut/Chiplotle 或绘图仪面板核对原点、笔槽颜色、笔速/笔压与有效画幅。"
            }
        }
    };
    let est_seconds = pages
        .iter()
        .map(|p| p.estimate_duration_seconds(&gcode))
        .sum::<f64>();
    let receipt_page = if input.calibration { Some(1) } else { page };
    let info = json!({
        "draft_id": draft.id, "revision": draft.revision, "section": section, "page": receipt_page,
        "calibration": input.calibration,
        "path": file.path, "export_id": file.id, "format": format_name,
        "pages": file.pages, "source_pages": sources,
        "width_mm": first.width_mm, "height_mm": first.height_mm,
        "ink_bbox_mm": first.ink_bbox_top_left_mm().unwrap_or([0.0, 0.0, 0.0, 0.0]),
        "estimated_seconds": (est_seconds * 10.0).round() / 10.0,
        "strokes": pages.iter().map(Project::stroke_count).sum::<usize>(),
        "pen_down_mm": pages.iter().map(Project::travel_mm).sum::<f64>(),
        "air_travel_mm": pages.iter().map(Project::air_travel_mm).sum::<f64>(),
        "native_strokes": native, "extra_strokes": pages.iter().map(Project::extra_strokes).sum::<usize>(),
        "requested_mode": options.mode,
        "mode": if native == 0 { "estimated_centerlines" } else { "hybrid" },
        "pen_mm": options.pen_mm, "compensation": options.compensation,
        "notice": notice
    });
    let mut result = reply(info.to_string(), info);
    if input.include_file {
        delivery::include_file(&mut result, file.file, &file.path, artifact);
    }
    Ok(result)
}
