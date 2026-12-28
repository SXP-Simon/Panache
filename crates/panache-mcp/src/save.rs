use crate::drafts::{NewDraft, SourceFormat};
use crate::{
    Panache, Paper, PaperScene, Save, State, Style, experience::topic, markdown, paper, reply,
};
use anyhow::{Result, ensure};
use handwriting_core::{
    Limits,
    text::{Node, TableKind},
};
use rmcp::model::CallToolResult;
use serde_json::{Value, json};

pub(super) async fn run(server: &Panache, input: Save) -> Result<CallToolResult> {
    let style = validate(&input, &server.0.fonts)?;
    let state = server.0.clone();
    let permit = state.prepare_slot.clone().acquire_owned().await?;
    let saved = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        prepare_and_save(&state, &input, style, false)
    })
    .await??;
    Ok(saved_reply(saved))
}

fn validate(input: &Save, bundled: &[String]) -> Result<Option<Style>> {
    ensure!(
        !input.markdown.trim().is_empty() && !input.markdown.contains('\0'),
        "Supply nonempty section source without NUL characters"
    );
    validate_options(input, bundled)
}

fn validate_options(input: &Save, bundled: &[String]) -> Result<Option<Style>> {
    ensure!(
        input.paper_path.is_some()
            || (input.paper_mode.is_none()
                && input.paper_guides.is_none()
                && input.paper_scene.is_none()),
        "paper_mode, paper_guides and paper_scene require paper_path at creation"
    );
    if input.draft_id.is_none() {
        ensure!(
            input.expected_revision.unwrap_or(0) == 0 && input.section.unwrap_or(1) == 1,
            "A new draft starts at section 1"
        );
        ensure!(
            input
                .title
                .as_ref()
                .is_none_or(|v| v.chars().count() <= 150),
            "Title too long"
        );
        let style = input
            .style
            .as_ref()
            .map(|s| s.resolve(bundled))
            .unwrap_or_else(|| crate::inputs::CreationStyle::default().resolve(bundled));
        style.ink_rgba()?;
        ensure!(style.writing_rhythm <= 100, "writing_rhythm must be 0..100");
        ensure!(
            style.optical_spacing <= 100,
            "optical_spacing must be 0..100"
        );
        if let Some(scale) = style.latin_font_scale {
            ensure!(
                (50..=150).contains(&scale),
                "latin_font_scale must be 50..150"
            );
        }
        for (name, value) in [
            ("ink_thickness", style.ink_thickness),
            ("han_thickness", style.han_thickness),
            ("latin_thickness", style.latin_thickness),
            ("digit_thickness", style.digit_thickness),
        ] {
            let Some(thickness) = value else { continue };
            ensure!(
                (-2.0..=2.0).contains(&thickness) && (thickness * 10.).fract() == 0.,
                "{name} must be -2..2 paper-space px in steps of 0.1"
            );
        }
        ensure!(
            (16..=72).contains(&style.font_size),
            "font_size must be 16..72"
        );
        Ok(Some(style))
    } else {
        ensure!(
            input.tex_packages.is_none(),
            "tex_packages is set only on creation; this draft uses its saved package selection"
        );
        ensure!(
            input.title.is_none()
                && input.style.is_none()
                && input.paper_path.is_none()
                && input.expected_revision.is_some(),
            "An update needs expected_revision and uses the saved title, style and paper"
        );
        Ok(None)
    }
}

pub(super) fn import(state: &State, input: &Save) -> Result<Value> {
    let style = validate_options(input, &state.fonts)?;
    prepare_and_save(state, input, style, true)
}

fn prepare_and_save(
    state: &State,
    input: &Save,
    mut style: Option<Style>,
    imported_document: bool,
) -> Result<Value> {
    let previous = input
        .draft_id
        .as_deref()
        .map(|id| state.drafts.snapshot(id, None))
        .transpose()?;
    let format = if imported_document {
        SourceFormat::Engine
    } else if let (Some(draft), Some(section)) = (&previous, input.section) {
        state
            .drafts
            .source_format(draft.id, section, draft.revision)?
    } else {
        SourceFormat::Markdown
    };
    let limits = Limits::default();
    if format == SourceFormat::Markdown {
        ensure!(
            input.markdown.chars().count() <= limits.max_text_chars,
            "Section too long"
        );
    }
    let preparation = if let Some(draft) = &previous {
        ensure!(
            Some(draft.revision) == input.expected_revision,
            "Draft is at revision {}. Review it before updating.",
            draft.revision
        );
        let packages = state.drafts.tex_packages(draft.id)?;
        markdown::PreparedDraft {
            text: match format {
                SourceFormat::Markdown => {
                    markdown::prepare(&state.worker, &input.markdown, &packages)?
                }
                SourceFormat::Engine => String::new(),
            },
            packages,
            warnings: Vec::new(),
            warning_count: 0,
        }
    } else {
        // Imported sections already use engine notation. Initialize the same
        // TeX package snapshot for future edits without reparsing the document.
        let markdown = if imported_document {
            ""
        } else {
            &input.markdown
        };
        markdown::prepare_new(&state.worker, markdown, input.tex_packages.as_deref())?
    };
    let prepared = if format == SourceFormat::Engine {
        &input.markdown
    } else {
        &preparation.text
    };
    ensure!(
        !prepared.trim().is_empty(),
        "Markdown produced no printable text"
    );
    // Engine-native sections already contain validated inline image notation.
    // Keep the same independent text and image limits on creation and edits.
    handwriting_core::validate_document(prepared, &limits)?;
    let paper = match (&input.paper_path, &style) {
        (Some(path), Some(style)) => {
            ensure!(
                matches!(style.paper, Paper::Plain),
                "Choose either paper_path or a paper preset"
            );
            let ink_only = style.transparent_background && input.paper_scene.is_none();
            let mut paper = paper::ImportedPaper::read(
                path,
                style.font_size,
                input.paper_mode.unwrap_or_default(),
                input.paper_guides.as_deref(),
                input
                    .paper_scene
                    .or(ink_only.then_some(PaperScene::Artwork)),
            )?;
            if ink_only {
                paper.layout.scene_source = paper::SceneSource::TransparentOutput;
            }
            Some(paper)
        }
        _ => None,
    };
    let font = match &mut style {
        Some(style) => {
            if let Some(paper) = &paper {
                let layout = &paper.layout;
                if style.homework && layout.scene == PaperScene::CleanNotes {
                    style.relaxed_handwriting =
                        input.style.as_ref().map(|s| s.clean_notes_variation());
                }
                if layout.guided_rows
                    && !layout.guided
                    && input.style.as_ref().is_none_or(|s| s.font_size.is_none())
                {
                    // Use the existing ruled-paper size allowance even when the nominal
                    // default fits but its visible strokes and the two clearances do not.
                    style.font_size = style.font_size.min(layout.ruled_font_size() as u8);
                }
            }
            let font = state.import_catalog_font(&style.font, 1)?;
            if let Some((handle, _)) = &font {
                style.font.clone_from(handle);
            }
            font
        }
        None => None,
    };
    // Use the saved style on continuation; an unmarked legacy draft keeps its usual reply.
    let search = if let Some(style) = &style {
        experience_search(
            style,
            paper.as_ref().map(|p| &p.layout),
            prepared,
            &input.markdown,
        )
    } else {
        let previous = previous.as_ref().expect("existing draft");
        experience_search(
            &previous.style,
            previous.paper.as_ref(),
            prepared,
            &input.markdown,
        )
    };
    let bytes = paper.as_ref().map_or(0, |p| p.bytes.len())
        + font.as_ref().map_or(0, |(_, data)| data.len())
        + if format == SourceFormat::Engine {
            prepared.len() * 2
        } else {
            0
        };
    let _budget = (bytes > 0)
        .then(|| state.storage.import(bytes))
        .transpose()?;
    let snapshot = if style.is_some() {
        preparation.snapshot()?
    } else {
        None
    };
    let creation = style.as_ref().map(|style| NewDraft {
        style,
        paper: paper.as_ref(),
        font: font.as_ref().map(|(_, bytes)| bytes.as_slice()),
        tex_packages: snapshot.as_deref(),
    });
    let mut saved = state
        .drafts
        .save_with_format(input, prepared, creation, format)?;
    saved["tex_package_ids"] = json!(markdown::package_ids(&preparation.packages));
    if preparation.warning_count > 0 {
        saved["tex_package_warnings"] = json!(preparation.warnings);
        saved["tex_package_warning_count"] = json!(preparation.warning_count);
    }
    if let Some(paper) = paper
        && paper.layout.scene == PaperScene::Photographed
        && let Some(focus) = paper.focus
    {
        let id = saved["draft_id"].as_str().expect("new draft ID");
        let report = focus.report(id, 1, 1, 1, false);
        state.paper_focus.remember(id, focus);
        saved["photo_ink_preview_arguments"] = json!({"draft_id":id,"revision":1,"section":1,"page":1,
            "view":if state.preserve_reviews {"image"} else {"review"}});
        saved["paper_focus_check"] = report;
    }
    if let Some(search) = search {
        saved["experience_search"] = search;
    }
    if formula_needs_preview(&input.markdown, prepared) {
        saved["formula_review"] = json!({
            "tool":"preview_handwriting",
            "arguments":{"draft_id":saved["draft_id"], "revision":saved["revision"],
                "section":saved["section"], "view":"image", "export_blur_px":0},
            "guidance":"若本次修改涉及公式或需照抄的命令，交付前按实际页码和 region 查看候选版原尺寸裁图。先读出分子、分数线、分母及符号，再对照题意。另核对必须原样保留的命令及相邻内容。有错先修订，再看同处。"
        });
    }
    Ok(saved)
}

// A bare year/month is parsed as a fraction; don't use that node as evidence of math.
fn calendar_month(numerator: &[Node], denominator: &[Node]) -> bool {
    fn digits(nodes: &[Node]) -> Option<u32> {
        nodes.iter().try_fold(0, |number, node| match node {
            Node::Char(c) => Some(number * 10 + c.to_digit(10)?),
            _ => None,
        })
    }
    numerator.len() == 4
        && (1..=2).contains(&denominator.len())
        && digits(numerator).is_some_and(|year| (1900..=2100).contains(&year))
        && digits(denominator).is_some_and(|month| (1..=12).contains(&month))
}

fn formula_needs_preview(markdown: &str, prepared: &str) -> bool {
    markdown.match_indices('$').take(2).count() == 2
        || [
            r"\frac",
            r"\dfrac",
            r"\tfrac",
            r"\sqrt",
            r"\cancel",
            r"\bcancel",
            r"\xcancel",
            r"\(",
            r"\[",
        ]
        .iter()
        .any(|marker| markdown.contains(marker))
        || (prepared.contains(['/', '√', '⟦'])
            || prepared.contains("^{")
            || prepared.contains("_{"))
            && handwriting_core::text::parse(prepared)
                .iter()
                .any(|node| match node {
                    Node::Fraction(n, d) => !calendar_month(n, d),
                    Node::Table(table) => table.kind != TableKind::Grid,
                    Node::Radical(..)
                    | Node::Arrow(_)
                    | Node::Diagram(_)
                    | Node::Boxed { .. }
                    | Node::Stack { .. }
                    | Node::HorizontalBrace { .. }
                    | Node::EvalBar { .. }
                    | Node::Binomial(..)
                    | Node::Cancel { .. }
                    | Node::Prescript { .. }
                    | Node::Scripts { .. }
                    | Node::Accent(..) => true,
                    _ => false,
                })
}

/// Compact hints from the actual paper and prepared section. The host adds task intent.
fn experience_search(
    style: &Style,
    paper: Option<&paper::PaperLayout>,
    prepared: &str,
    markdown: &str,
) -> Option<Value> {
    (style.homework && paper.is_none_or(|p| p.scene == PaperScene::Photographed)).then(|| json!({
        "tool":"search_homework_experience",
        "arguments":{"tags":experience_topics(style, paper, prepared, markdown)},
        "guidance":"用 query 传入用户的作业原话检索已验证经验，再核对适用范围。也可单用下列主题标签，或在 query 上加标签缩小范围。未命中时查看 available_tags，有贴合本题的已有词可补入重试，否则照常完成。若接下来要修订已有内容，先看修前版的具体位置，改后复核同处。"
    }))
}

pub(super) fn experience_topics(
    style: &Style,
    paper: Option<&paper::PaperLayout>,
    prepared: &str,
    markdown: &str,
) -> Vec<&'static str> {
    let mut tags = vec![topic::HOMEWORK];
    if let Some(paper) = paper {
        tags.push(topic::IMPORTED_PAPER);
        if paper.scene == PaperScene::Photographed && paper.photo_size.is_some() {
            tags.push(topic::PHOTOGRAPHED_PAPER);
        }
    }
    if matches!(style.paper, Paper::Ruled) || paper.is_some_and(|p| p.ruled) {
        tags.push(topic::RULED_PAPER);
    }
    if matches!(style.paper, Paper::Grid) {
        tags.push(topic::GRID_PAPER);
    }
    if prepared.contains('⟦') {
        tags.push(topic::TABLE);
    }
    if prepared.contains("\\begin{circuitikz}[flowchart]") {
        tags.push(topic::FLOWCHART);
    }
    if prepared.contains("](data:image/") {
        tags.push(topic::ILLUSTRATION);
    }
    if prepared.contains('=')
        || prepared.contains(")/(")
        || prepared.contains(r"\frac{")
        || formula_needs_preview(markdown, prepared)
    {
        tags.push(topic::FORMULA);
    }
    tags
}

pub(super) fn saved_reply(mut saved: Value) -> CallToolResult {
    let mut message = format!(
        "已保存稿件 `{}` 的第 {} 节，当前版本 **{}**。",
        saved["draft_id"].as_str().unwrap_or_default(),
        saved["section"],
        saved["revision"]
    );
    if let Some(ids) = saved["tex_package_ids"].as_array() {
        message.push_str(&format!(
            "\n本稿固定使用 {} 个 TeX 扩展包，续写时沿用同一套定义。",
            ids.len()
        ));
    }
    if let Some(count) = saved["tex_package_warning_count"].as_u64() {
        message.push_str(&format!(
            "\n有 {count} 项 TeX 包规则冲突，按所选顺序使用后定义的规则。{}",
            saved["tex_package_warnings"]
        ));
    }
    if saved["paper"]["scene"] == "clean_notes" {
        if saved["paper"]["alignment"] == "unverified" {
            message.push_str(
                "\n已按电子笔记排版。未测得可靠横线；若文字需要贴线，先用 view=image 核对位置。",
            );
        } else {
            message
                .push_str("\n按电子笔记生成。若需要查看成图，可用 view=image；版面合适即可交付。");
        }
    } else if saved["paper"]["scene"] == "artwork" {
        message.push_str("\n按创作用途排版。查看配色、笔画和留白时用 view=image。");
    }
    if saved["paper"]["alignment"] == "unverified" && saved["paper"]["scene"] == "photographed" {
        let hint = "未识别到可靠横线。无横线纸和画作均可继续使用。若落字位置不明确，先问用户想写在哪一侧、是否方便圈出区域，或哪些图案要留白。已有指定区域或用户已委托选位时，先核对成图。只有落字确实偏离目标且能量出书写基线时，才用 tune_handwriting 的 paper_guides 定位并复查。";
        saved["placement_guidance"] = json!(hint);
        message.push('\n');
        message.push_str(hint);
    }
    if let Some(focus) = saved.get("paper_focus_check") {
        message.push_str(&format!("\n底纸边缘原尺寸检查 {focus}。核对新增笔迹与原有印迹的反差时，调用 preview_handwriting {}，按 local_paper_ink_check 查看页首、过渡行与下方正文。", saved["photo_ink_preview_arguments"]));
    }
    if saved["paper"]["ruled"] == true && saved.get("photo_ink_preview_arguments").is_some() {
        let hint = "横线纸交付前按最终版本逐页复查。先看整页，再按 ruled_row_check 的行号看原尺寸裁图。检查正文是否逐行写在上下横线之间，首笔是否跟随本行左端，分项缩进是否一致。用当地格高比较上下字号，图前图后都要看。横线或端点缺少测量依据时，回看原纸。";
        saved["ruled_layout_guidance"] = json!(hint);
        message.push('\n');
        message.push_str(hint);
    }
    if let Some(search) = saved.get("experience_search") {
        message.push_str(&format!(
            "\n{} search_homework_experience {}",
            search["guidance"].as_str().unwrap(),
            search["arguments"]
        ));
    }
    if let Some(check) = saved.get("formula_review") {
        message.push_str(&format!(
            "\n{} preview_handwriting {}",
            check["guidance"].as_str().unwrap(),
            check["arguments"]
        ));
    }
    reply(message, saved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn formula_preview_is_scoped_to_math_and_literal_commands() {
        assert!(formula_needs_preview(r"`\frac{9}{4}`", r"\frac{9}{4}"));
        assert!(formula_needs_preview("$x^2$", "x²"));
        assert!(formula_needs_preview("18/6", "18/6"));
        assert!(formula_needs_preview("", "⟦ box: x ⟧"));
        assert!(formula_needs_preview("", "⟦ matrix: 1  2 ; 3  4 ⟧"));
        assert!(formula_needs_preview("", "x^{2}"));
        assert!(!formula_needs_preview("", "⟦ arrow: unknown ⟧"));
        assert!(!formula_needs_preview("输入 / 输出", "输入 / 输出"));
        assert!(!formula_needs_preview("目录", "目录"));
    }

    #[test]
    fn formula_topics_cover_markdown_and_prepared_notation_but_not_plain_slashes() {
        let style = Style::default();
        for (markdown, prepared) in [
            ("$x^2$", "x²"),
            (r"\sqrt{12}", "√12"),
            (r"\dfrac{3}{4}", "¾"),
            (r"\tfrac{1}{2}", "½"),
            ("", "18/6"),
            ("", "√12"),
            ("", r"\frac{1}{2}"),
        ] {
            assert!(
                experience_topics(&style, None, prepared, markdown).contains(&"formula"),
                "{markdown:?} / {prepared:?}"
            );
        }
        assert_eq!(
            experience_topics(&style, None, "输入 / 输出", "输入 / 输出"),
            ["homework"]
        );
    }

    #[test]
    fn calendar_slashes_do_not_prompt_formula_review_or_hide_real_math() {
        let style = Style::default();
        for (markdown, prepared, expected) in [
            ("日期：2026/11/30", "日期：2026/11/30", false),
            ("2026/11 作业", "2026/11 作业", false),
            ("2026/01", "2026/01", false),
            ("2026/13", "2026/13", true),
            ("18/6", "18/6", true),
            ("2026/11 作业：3/4", "2026/11 作业：3/4", true),
            ("$x^2$", "x²", true),
            (r"\sqrt{12}", "√12", true),
            (r"\dfrac{3}{4}", "¾", true),
        ] {
            assert_eq!(
                formula_needs_preview(markdown, prepared),
                expected,
                "{markdown}"
            );
            assert_eq!(
                experience_topics(&style, None, prepared, markdown).contains(&topic::FORMULA),
                expected,
                "{markdown}"
            );
        }
    }

    #[test]
    fn ordinary_homework_suggests_task_tags_and_legacy_styles_keep_their_reply() -> Result<()> {
        let plain: Style = serde_json::from_value(json!({}))?;
        assert!(experience_search(&plain, None, "x=2", "").is_none());
        let homework: Style = serde_json::from_value(json!({"homework":true,"paper":"ruled"}))?;
        let query = experience_search(&homework, None, "⟦ table ⟧\nx=2", "").unwrap();
        let fraction = experience_search(&homework, None, "5/8", r"$$\frac{5}{8}$$").unwrap();
        assert_eq!(
            fraction["arguments"]["tags"],
            json!(["homework", "ruled-paper", "formula"])
        );
        assert_eq!(query["tool"], "search_homework_experience");
        assert_eq!(
            query["arguments"]["tags"],
            json!(["homework", "ruled-paper", "table", "formula"])
        );
        Ok(())
    }

    #[test]
    fn writing_rhythm_bounds_apply_to_creation_and_tuning() -> Result<()> {
        use crate::controls;
        let archived: Style = serde_json::from_value(json!({}))?;
        assert_eq!(archived.writing_rhythm, 0);
        for level in [0, 80, 100, 101] {
            let input: Save = serde_json::from_value(
                json!({"markdown":"手写","style":{"writing_rhythm":level}}),
            )?;
            let saved = validate(&input, &[]);
            let patch = serde_json::from_value(json!({"writing_rhythm":level}))?;
            let tuned = controls::merge(&controls::Changes::new(), &patch, &[]);
            if level > 100 {
                assert!(saved.is_err() && tuned.is_err());
            } else {
                assert_eq!(saved?.unwrap().writing_rhythm, level);
                assert_eq!(tuned?["writing_rhythm"], level);
            }
        }
        Ok(())
    }

    #[test]
    fn optical_spacing_bounds_apply_to_creation_and_tuning() -> Result<()> {
        use crate::controls;
        let archived: Style = serde_json::from_value(json!({}))?;
        assert_eq!(archived.optical_spacing, 0);
        for level in [0, 80, 100, 101] {
            let input: Save = serde_json::from_value(
                json!({"markdown":"手写","style":{"optical_spacing":level}}),
            )?;
            let saved = validate(&input, &[]);
            let patch = serde_json::from_value(json!({"optical_spacing":level}))?;
            let tuned = controls::merge(&controls::Changes::new(), &patch, &[]);
            if level > 100 {
                assert!(saved.is_err() && tuned.is_err());
            } else {
                assert_eq!(saved?.unwrap().optical_spacing, level);
                assert_eq!(tuned?["optical_spacing"], level);
            }
        }
        Ok(())
    }

    #[test]
    fn illustration_pen_default_is_pinned_when_homework_is_created() -> Result<()> {
        for (args, enabled) in [
            (json!({}), false),
            (json!({"homework":true}), true),
            (
                json!({"homework":true,"illustration_uses_pen":false}),
                false,
            ),
            (json!({"illustration_uses_pen":true}), true),
        ] {
            let style: crate::CreationStyle = serde_json::from_value(args)?;
            assert_eq!(
                style.resolve(&[]).illustration_uses_pen.unwrap_or(false),
                enabled
            );
        }
        let archived: Style = serde_json::from_value(json!({"homework":true}))?;
        assert!(!archived.illustration_uses_pen.unwrap_or(false));
        Ok(())
    }

    #[test]
    fn homework_variation_is_saved_on_creation_and_respects_overrides() -> Result<()> {
        use crate::{controls, drafts::Drafts};
        let root = tempfile::tempdir()?;
        let drafts = Drafts::open(root.path())?;
        for (args, legacy, size, angle) in [
            (json!({"homework":true}), false, 1.5, 0.07),
            (
                json!({"homework":true,"relaxed_handwriting":false}),
                false,
                1.,
                0.05,
            ),
            (json!({"homework":true}), true, 1., 0.05),
            (json!({}), false, 1., 0.05),
        ] {
            let input: Save = serde_json::from_value(json!({"markdown":"作业","style":args}))?;
            let style = if legacy {
                // Archived styles predate the creation-time variation choice.
                serde_json::from_value(args)?
            } else {
                validate(&input, &[])?.unwrap()
            };
            let saved = drafts.save(&input, "作业", Some(NewDraft::style_only(&style)))?;
            let draft = drafts.snapshot(saved["draft_id"].as_str().unwrap(), Some(1))?;
            let params = controls::parameters(&draft, 1, &draft.controls)?;
            assert_eq!(
                (params.font_size_sigma, params.perturb_theta_sigma),
                (size, angle)
            );
            let patch = serde_json::from_value(json!({"perturb_theta_sigma":0.0}))?;
            let tuned = controls::parameters(&draft, 1, &patch)?;
            assert_eq!(
                (tuned.font_size_sigma, tuned.perturb_theta_sigma),
                (size, 0.)
            );
        }
        Ok(())
    }

    #[test]
    fn homework_font_is_a_creation_default_on_any_paper() {
        let bundled = vec!["李国夫手写体.ttf".to_owned(), "霞鹜文楷.ttf".to_owned()];
        let font = |args: Value, fonts: &[String]| {
            let mut args = args;
            args["markdown"] = json!("试写");
            validate(&serde_json::from_value(args).unwrap(), fonts)
                .unwrap()
                .unwrap()
                .font
        };
        let homework = json!({"paper_path":"example.png","style":{"homework":true}});
        assert_eq!(font(homework.clone(), &bundled), bundled[0]);
        assert_eq!(font(homework.clone(), &bundled[1..]), bundled[1]);
        for assignment in [
            json!({"style":{"homework":true}}),
            json!({"style":{"homework":true,"paper":"ruled"}}),
            json!({"paper_path":"example.png","paper_mode":"flatten","style":{"homework":true}}),
        ] {
            assert_eq!(font(assignment, &bundled), bundled[0]);
        }
        for plain in [
            json!({}),
            json!({"paper_path":"example.png"}),
            json!({"paper_path":"example.png","style":{"homework":false}}),
        ] {
            assert_eq!(font(plain, &bundled), bundled[1]);
        }
        let mut explicit = homework;
        explicit["style"]["font"] = json!("霞鹜文楷.ttf");
        assert_eq!(font(explicit.clone(), &bundled), bundled[1]);
        explicit["style"]["font"] = json!("custom-font");
        assert_eq!(font(explicit.clone(), &bundled), "custom-font");
        explicit["markdown"] = json!("试写");
        explicit["style"]["font"] = Value::Null;
        assert!(serde_json::from_value::<Save>(explicit).is_err());
        assert!(
            serde_json::from_value::<Save>(json!({"markdown":"a","style":{"oops":true}})).is_err()
        );
        let svg_first = vec!["aaa-ems.svg".to_owned(), "custom-fallback.ttf".to_owned()];
        assert_eq!(font(json!({}), &svg_first), "custom-fallback.ttf");
    }

    #[test]
    fn engine_lists_valid_svg_fonts_and_skips_plain_svg() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("valid.svg"),
            br#"<svg xmlns="http://www.w3.org/2000/svg"><font id="M"><font-face units-per-em="1000"/><glyph unicode="A" d="M 0 0 L 10 10"/></font></svg>"#,
        )
        .unwrap();
        std::fs::write(
            dir.path().join("plain.svg"),
            br#"<svg xmlns="http://www.w3.org/2000/svg"><rect width="4" height="4"/></svg>"#,
        )
        .unwrap();
        let engine = crate::engine::Engine::new(
            handwriting_core::local_fonts::FontDirectory::Plain(dir.path().to_owned()),
        )
        .unwrap();
        assert!(engine.font_files.contains_key("valid.svg"));
        assert!(!engine.font_files.contains_key("plain.svg"));
    }
}
