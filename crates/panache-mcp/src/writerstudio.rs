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
    if input.format == PlotterFormat::Svg && input.all_pages {
        bail!("SVG 每次导出一页，请省略 all_pages 或改用 wsproj。");
    }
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
        page,
    };
    options.validate()?;
    let draft = state.drafts.snapshot(&input.draft_id, input.revision)?;
    let sections = state.drafts.sections(draft.id, draft.revision, section)?;
    let mut sources = Vec::new();
    let book = engine.plotter_book(&draft, sections, options, cancel, |section, page| {
        sources.push(json!({"section": section, "page": page}));
        progress(sources.len());
    })?;
    let pages = book.pages();
    let first = pages.first().context("没有可导出的页面")?;
    cancel.check()?;
    let (artifact, format_name) = match input.format {
        PlotterFormat::Wsproj => (Artifact::WriterStudio, "wsproj"),
        PlotterFormat::Svg => (Artifact::WriterStudioSvg, "svg"),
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
                PlotterFormat::Svg => book.write_svg(0, out, cancel)?,
            }
            Ok((pages.len(), None))
        },
    )?;
    let native = pages.iter().map(Project::native_strokes).sum::<usize>();
    let notice = match input.format {
        PlotterFormat::Wsproj => {
            "离线静态笔路，笔顺和粗细为近似效果。未连接设备。打开前在 WriterStudio 选择「使用上次使用的参数」，逐页核对旧起点标记、轴向、纸张尺寸、行程、标点和交点。"
        }
        PlotterFormat::Svg => {
            "1:1 物理毫米单线 SVG（不含底纸、字体或设备命令）。未连接设备。可在 WriterStudio 通过「插入 → SVG 矢量图」放入现有页面而不覆盖原工程，也可用于其他写字机工具；导入后请核对尺寸、起点与笔宽。"
        }
    };
    let info = json!({
        "draft_id": draft.id, "revision": draft.revision, "section": section, "page": page,
        "path": file.path, "export_id": file.id, "format": format_name,
        "pages": file.pages, "source_pages": sources,
        "width_mm": first.width_mm, "height_mm": first.height_mm,
        "strokes": pages.iter().map(Project::stroke_count).sum::<usize>(),
        "pen_down_mm": pages.iter().map(Project::travel_mm).sum::<f64>(),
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
