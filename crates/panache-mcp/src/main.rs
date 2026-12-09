mod controls;
mod delivery;
mod drafts;
mod engine;
mod experience;
mod inputs;
mod markdown;
mod paper;
mod placement;
mod preview;
mod replace_text;
mod review;
mod rsi;
mod save;
mod storage;
mod tuning;

use anyhow::{Context, Result, ensure};
use drafts::Drafts;
use engine::Engine;
use handwriting_core::{
    Cancellation, Limits,
    local_fonts::{FontSearch, LocalFonts},
};
use inputs::*;
use rmcp::{
    RoleServer, ServerHandler, ServiceExt,
    handler::server::{router::tool::ToolRouter, tool::ToolCallContext, wrapper::Parameters},
    model::{CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock},
    service::RequestContext,
    tool, tool_handler, tool_router,
};
use serde_json::json;
use std::{
    env, fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use tokio::sync::Semaphore;

struct State {
    drafts: Drafts,
    preserve_reviews: bool,
    rsi_enabled: bool,
    tools: ToolRouter<Panache>,
    engine: Mutex<Engine>,
    paper_focus: paper::focus::Cache,
    fonts: Vec<String>,
    local_fonts: LocalFonts,
    storage: storage::Storage,
    worker: Arc<str>,
    render_slot: Arc<Semaphore>,
    prepare_slot: Arc<Semaphore>,
}
#[derive(Clone)]
struct Panache(Arc<State>);

impl State {
    fn import_catalog_font(&self, id: &str, revision: u32) -> Result<Option<(String, Vec<u8>)>> {
        if self.fonts.iter().any(|f| f == id) {
            return Ok(None);
        }
        let (entry, bytes) = self.local_fonts.read(id)?;
        Ok(Some((
            format!("upload:{revision}:{}", entry.filename),
            bytes,
        )))
    }
}

fn reply(message: String, metadata: serde_json::Value) -> CallToolResult {
    let mut result = CallToolResult::success(vec![ContentBlock::text(message)]);
    result.structured_content = Some(metadata);
    result
}

fn add_receipt_summary(record: &mut serde_json::Value) -> String {
    let position = format!(
        "第 {} 版 · 第 {} 节第 {} 页",
        record["revision"], record["section"], record["page"]
    );
    let conclusion = match record["review_id"].as_str() {
        None => format!("{position}没有已存的整页检查单。是否曾在纸上看过，档案无法判断。"),
        Some(id) => match record["filed_at_revision"].as_u64() {
            Some(filed) if Some(filed) == record["revision"].as_u64() => {
                format!(
                    "{position}已存整页检查单，检查单号 {id}。首次入档时稿件仍为第 {filed} 版。"
                )
            }
            Some(filed) => format!(
                "{position}有一张事后补验的检查单，检查单号 {id}。首次入档时稿件已到第 {filed} 版，这张单无法证明改稿前已经验过。"
            ),
            None => format!(
                "能否确认改稿前已验过？无法确认。{position}有旧单，检查单号 {id}。旧单未记录首次入档时的稿件版本，可能是事后补验。"
            ),
        },
    };
    record["receipt_summary"] = json!(conclusion);
    conclusion
}

fn page_receipt(
    draft: &drafts::Snapshot<'_>,
    section: u32,
    page: u32,
    anchor: Option<(u32, u32)>,
    repaginated_last: bool,
) -> Result<CallToolResult> {
    let mut record = draft.page_observation(section, page, repaginated_last)?;
    record["latest_draft_revision"] = json!(draft.latest_revision);
    if let Some((anchor_section, added_revision)) = anchor {
        record["before_text_match"] =
            json!({"section": anchor_section, "introduced_revision": added_revision});
    }
    let mut conclusion = add_receipt_summary(&mut record);
    let mut guidance = "";
    if repaginated_last {
        record["page_resolution"] = json!({
            "source": "repaginated_current_environment",
            "historical_last_page_confirmed": false,
        });
        conclusion =
            format!("末页页码根据当前环境重新分页得出；档案不能证明这是当时的末页。\n{conclusion}");
        record["receipt_summary"] = json!(conclusion);
        guidance =
            "\n若知道原页码，请对同一版同一节用数字 page 查单；知道原单号可直接用 review_id 查单。";
        if record["other_recorded_reviews"]["entries"]
            .as_array()
            .is_some_and(|entries| !entries.is_empty())
        {
            guidance = "\n下列 other_recorded_reviews 是同一版同一节其他页的部分存档，不代表当时的末页。可用 read_section(view=review, draft_id, review_id) 查原单；知道原页码时也可按数字 page 查单。";
        }
    }
    let text = format!(
        "{conclusion}\n当前稿件第 {} 版。{guidance}\n{record}",
        draft.latest_revision
    );
    Ok(reply(text, record))
}

impl Panache {
    async fn read_review(
        &self,
        input: Read,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult> {
        ensure!(
            input.cursor.is_none() && input.feedback_origin.is_none(),
            "cursor and feedback_origin require view=trajectory"
        );
        ensure!(
            input.offset.is_none() && input.limit.is_none(),
            "view=review does not use offset or limit"
        );
        if let Some(page) = input.page {
            ensure!(input.review_id.is_none(), "Use page or review_id, not both");
            ensure!(
                input.before_text.is_none() || input.revision.is_none(),
                "Use before_text or revision, not both"
            );
            let anchor = input
                .before_text
                .as_deref()
                .map(|t| self.0.drafts.text_introduction(&input.draft_id, t))
                .transpose()?;
            let revision = anchor.map(|(_, added)| added - 1).or(input.revision);
            return match page {
                ReviewPage::Number(n) => {
                    let draft = self.0.drafts.snapshot(&input.draft_id, revision)?;
                    let section = if anchor.is_some() {
                        draft.review_section(input.section)?
                    } else {
                        input.section.unwrap_or(1)
                    };
                    page_receipt(&draft, section, n, anchor, false)
                }
                ReviewPage::Last(_) => {
                    self.render(ctx, move |state, engine, cancel| {
                        let draft = state.drafts.snapshot(&input.draft_id, revision)?;
                        let section = draft.review_section(input.section)?;
                        let source = state
                            .drafts
                            .sections(draft.id, draft.revision, Some(section))?
                            .pop()
                            .context("Empty section")?;
                        let last = engine.page_count(&draft, source, cancel)?;
                        page_receipt(&draft, section, last, anchor, true)
                    })
                    .await
                }
            };
        }
        ensure!(
            input.section.is_none() && input.before_text.is_none(),
            "Supply page with section or before_text, or review_id alone"
        );
        let draft = self.0.drafts.snapshot(&input.draft_id, input.revision)?;
        let mut data = draft.observation(
            input
                .review_id
                .as_deref()
                .context("Supply review_id or page")?,
        )?;
        let summary = add_receipt_summary(&mut data);
        let mut content_note = None;
        if input.revision.is_some() && data["revision"].as_u64() != Some(u64::from(draft.revision))
        {
            content_note = Some(ContentBlock::text(format!(
                "此单属于第 {} 版。若要确认所查第 {} 版是否留有整页检查单，请用 read_section(view=review, revision={}, section={}, page={}) 查该版。",
                data["revision"], draft.revision, draft.revision, data["section"], data["page"]
            )));
        }
        let mut result = reply(data.to_string(), data);
        result.content.push(ContentBlock::text(summary));
        result.content.extend(content_note);
        Ok(result)
    }
}

fn tool_result(out: Result<CallToolResult>) -> CallToolResult {
    out.unwrap_or_else(|error| {
        CallToolResult::error(vec![ContentBlock::text(format!("{error:#}"))])
    })
}

struct CancelOnDrop(Cancellation);
impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        self.0.cancel();
    }
}

impl Panache {
    async fn storage_task(
        &self,
        run: impl FnOnce(&storage::Storage, &Drafts) -> Result<serde_json::Value> + Send + 'static,
    ) -> CallToolResult {
        let state = self.0.clone();
        tool_result(
            async {
                let value = tokio::task::spawn_blocking(move || run(&state.storage, &state.drafts))
                    .await??;
                Ok(reply(value.to_string(), value))
            }
            .await,
        )
    }
    async fn render<T: Send + 'static>(
        &self,
        ctx: RequestContext<RoleServer>,
        work: impl FnOnce(&State, &mut Engine, &Cancellation) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let permit = tokio::select! {
            slot=self.0.render_slot.clone().acquire_owned()=>slot?,
            _=ctx.ct.cancelled()=>anyhow::bail!("Cancelled"),
        };
        let state = self.0.clone();
        let guard = CancelOnDrop(Cancellation::default());
        let token = guard.0.clone();
        let worker = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            let mut engine = state
                .engine
                .lock()
                .map_err(|_| anyhow::anyhow!("Render worker unavailable"))?;
            let result = work(&state, &mut engine, &token);
            engine.release_fonts();
            result
        });
        tokio::select! {
            result=worker=>result?,
            _=ctx.ct.cancelled()=>anyhow::bail!("Cancelled"),
        }
    }
}

const RSI_TOOLS: [&str; 6] = [
    "start_rsi_task",
    "read_rsi_task",
    "advance_rsi_task",
    "read_rsi_policy",
    "publish_rsi_policy",
    "validate_rsi_policy",
];
const RSI_ARGUMENTS: [&str; 2] = ["rsi_decision_id", "rsi_task_id"];
const RSI_DISABLED: &str =
    "实验 RSI 未启用；如确实需要，请在启动 Panache MCP 时设置 PANACHE_MCP_RSI=1。";

impl Panache {
    fn visible_tools(rsi_enabled: bool) -> ToolRouter<Self> {
        let mut router = Self::tool_router();
        if !rsi_enabled {
            for name in RSI_TOOLS {
                router.remove_route(name);
            }
            for route in router.map.values_mut() {
                let Some(properties) = route
                    .attr
                    .input_schema
                    .get("properties")
                    .and_then(serde_json::Value::as_object)
                else {
                    continue;
                };
                if RSI_ARGUMENTS
                    .iter()
                    .any(|name| properties.contains_key(*name))
                    && let Some(properties) = Arc::make_mut(&mut route.attr.input_schema)
                        .get_mut("properties")
                        .and_then(serde_json::Value::as_object_mut)
                {
                    for name in RSI_ARGUMENTS {
                        properties.remove(name);
                    }
                }
            }
        }
        router
    }
}

#[tool_handler(router = self.0.tools)]
impl ServerHandler for Panache {
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, rmcp::ErrorData> {
        if !self.0.rsi_enabled
            && (RSI_TOOLS.contains(&request.name.as_ref())
                || request
                    .arguments
                    .as_ref()
                    .is_some_and(|args| RSI_ARGUMENTS.iter().any(|name| args.contains_key(*name))))
        {
            return Ok(CallToolResult::error(vec![ContentBlock::text(RSI_DISABLED)]).into());
        }
        self.0
            .tools
            .call(ToolCallContext::new(self, request, context))
            .await
    }

    fn get_info(&self) -> rmcp::model::ServerConfig {
        use rmcp::model::{Implementation, ServerCapabilities, ServerConfig};
        let mode = if self.0.preserve_reviews {
            "This connection preserves stored reviews and feedback. You can still edit drafts. Inspect with preview_handwriting(view=image), look up checks with read_section(view=review), and deliver with export_handwriting. "
        } else {
            ""
        };
        let instructions = concat!(
            "If a required area is outside the frame or blur, occlusion or perspective prevents locating it, ask for a clearer photo or permission to fill only visible areas and wait before saving. If partial work was requested, proceed. For a form or artwork with ambiguous placement, ask which field to fill or leave clear. To write on a chat photo, transfer the original to the computer running Panache before passing its paper_path. If transfer is unavailable, ask for a file Panache can read. ",
            "For new text or a problem the user wants to see on page one, call save_section(style.homework=true for an assignment), then preview the returned draft. For a request about existing work, locate it with list_drafts and read_section. ",
            "If the intended result is unclear, offer only relevant choices such as a printable page, writing on their own sheet or ink to paste elsewhere. Ask one short question for missing information. Skip this choice for a clear request. ",
            "If the layout is undecided, show one page with view=image, invite a change such as larger writing or lighter ink, and export the version the user chose. ",
            "Before using unfamiliar notation, check list_tex_packages. Pass [] to disable TeX extensions. Use style.math_writing_style=loose for math scratch work or neat for a clean copy. For casual lettering use describe_controls(group=variation); for occasional crossed-out mistakes use group=strike."
        );
        let rsi = if self.0.rsi_enabled {
            " For a requested iterative policy experiment, use start_rsi_task after saving the initial draft."
        } else {
            ""
        };
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new(
                "panache-mcp",
                handwriting_core::app_version(),
            ))
            .with_instructions(format!("{mode}{instructions}{rsi}"))
    }
}

#[tool_router]
impl Panache {
    #[tool(
        annotations(open_world_hint = false),
        description = "Start a bounded handwriting experiment at a saved revision. The host supplies the decision provider and interprets the pinned policy. Use only when iterative experimentation is requested."
    )]
    async fn start_rsi_task(&self, Parameters(input): Parameters<rsi::Start>) -> CallToolResult {
        self.storage_task(move |_, drafts| drafts.start_rsi(input))
            .await
    }

    #[tool(
        annotations(read_only_hint = true, open_world_hint = false),
        description = "Resume a task with its pinned policy, candidate revisions, preview receipts, decisions, selected revision and published deliveries. When the task has a selection, pass its export_arguments to export_handwriting."
    )]
    async fn read_rsi_task(&self, Parameters(input): Parameters<rsi::TaskQuery>) -> CallToolResult {
        self.storage_task(move |_, drafts| drafts.read_rsi(input))
            .await
    }

    #[tool(
        annotations(open_world_hint = false),
        description = "Record one host decision at expected_step. For request_evidence, call preview_handwriting with rsi_task_id. For revise, pass the returned decision_id to the chosen edit tool as rsi_decision_id. For select, pass the resulting export_arguments to export_handwriting to bind delivery to the selected revision. Stop with any remaining uncertainty."
    )]
    async fn advance_rsi_task(
        &self,
        Parameters(input): Parameters<rsi::Advance>,
    ) -> CallToolResult {
        self.storage_task(move |_, drafts| drafts.advance_rsi(input))
            .await
    }

    #[tool(
        annotations(read_only_hint = true, open_world_hint = false),
        description = "List policy versions with validation counts and latest observed outcomes, or read one immutable rule set with its source tasks and validation reports. Set include_evidence_guide=true for versioned acceptance checks and existing tool arguments."
    )]
    async fn read_rsi_policy(
        &self,
        Parameters(input): Parameters<rsi::PolicyQuery>,
    ) -> CallToolResult {
        self.storage_task(move |_, drafts| drafts.read_rsi_policy(input))
            .await
    }

    #[tool(
        annotations(open_world_hint = false),
        description = "Publish a new immutable policy from completed source tasks. Specify how to execute edits, review evidence, select candidates and choose experiments."
    )]
    async fn publish_rsi_policy(
        &self,
        Parameters(input): Parameters<rsi::Publish>,
    ) -> CallToolResult {
        self.storage_task(move |_, drafts| drafts.publish_rsi_policy(input))
            .await
    }

    #[tool(
        annotations(open_world_hint = false),
        description = "Record a host conclusion and observed metrics for closed tasks on distinct held-out cases. Compare to the parent using isolated drafts with identical starting content, style, and paper."
    )]
    async fn validate_rsi_policy(
        &self,
        Parameters(input): Parameters<rsi::Validate>,
    ) -> CallToolResult {
        self.storage_task(move |_, drafts| drafts.validate_rsi_policy(input))
            .await
    }

    #[tool(
        annotations(read_only_hint = true, open_world_hint = false),
        description = "Find active, independently validated homework rules. Pass query with the actual wording of the current assignment, especially Chinese, for BM25 over conditions, actions and reasons. Optional tags narrow the match. Tags alone preserve topic search. Use [] or an unmatched query to discover vocabulary from active rules. Check the scope and refresh search just before applying a rule."
    )]
    async fn search_homework_experience(
        &self,
        Parameters(input): Parameters<experience::Search>,
    ) -> CallToolResult {
        self.storage_task(move |_, drafts| drafts.search_experience(input))
            .await
    }

    #[tool(
        annotations(open_world_hint = false),
        description = "Record zero or more individually actionable lessons after ordinary homework delivery. Cite the published export and native full-page review IDs, including a delivered-revision review for each rule. New rules enter pending validation."
    )]
    async fn record_homework_experience(
        &self,
        Parameters(input): Parameters<experience::Record>,
    ) -> CallToolResult {
        self.storage_task(move |_, drafts| drafts.record_experience(input))
            .await
    }

    #[tool(
        annotations(read_only_hint = true, open_world_hint = false),
        description = "Audit one known rule by ID, including pending, rejected or retired status, original evidence and independent validations. Applications are host reports of published exports, not evidence of effectiveness. Use search_homework_experience for current task instructions."
    )]
    async fn read_homework_experience(
        &self,
        Parameters(input): Parameters<experience::Read>,
    ) -> CallToolResult {
        self.storage_task(move |_, drafts| drafts.read_experience(input))
            .await
    }

    #[tool(
        annotations(open_world_hint = false),
        description = "Record a host-observed positive benefit or boundary/no-harm check on an independently delivered draft with native review evidence. Both roles must pass on distinct drafts. A failed check permanently rejects the rule."
    )]
    async fn validate_homework_experience(
        &self,
        Parameters(input): Parameters<experience::Validate>,
    ) -> CallToolResult {
        self.storage_task(move |_, drafts| drafts.validate_experience(input))
            .await
    }

    #[tool(
        annotations(open_world_hint = false),
        description = "Permanently withdraw one rule by ID with a reason. Ordinary search stops returning the rule immediately."
    )]
    async fn retire_homework_experience(
        &self,
        Parameters(input): Parameters<experience::Retire>,
    ) -> CallToolResult {
        self.storage_task(move |_, drafts| drafts.retire_experience(input))
            .await
    }

    #[tool(
        annotations(read_only_hint = true, open_world_hint = false),
        description = "Discover handwriting control groups with {}. Select a group for fields, units, ranges and choices, or add draft_id and optional revision for effective values. Groups include layout (spacing and geometry), variation (casual handwriting), strike (crossed-out mistakes), ink and typography (math strokes and Latin fonts)."
    )]
    fn describe_controls(&self, Parameters(input): Parameters<Describe>) -> CallToolResult {
        tool_result((|| {
            let catalog = controls::catalog();
            ensure!(
                input.revision.is_none() || input.draft_id.is_some(),
                "revision requires draft_id"
            );
            ensure!(
                input.draft_id.is_none() || input.group.is_some(),
                "Select a group to inspect values"
            );
            let mut data = match input.group {
                Some(group) => {
                    json!({"group":group,"controls":catalog.get(&group).context("Unknown group; omit group for index")?})
                }
                None => json!({"groups":catalog.keys().collect::<Vec<_>>()}),
            };
            if let Some(id) = input.draft_id {
                let draft = self.0.drafts.snapshot(&id, input.revision)?;
                let params = controls::parameters(&draft, 1, &draft.controls)?;
                let values = serde_json::to_value(&params)?;
                let mut effective = serde_json::Map::new();
                for k in data["controls"].as_object().unwrap().keys() {
                    let val = match k.as_str() {
                        "font" => json!(draft.font_name()),
                        "paper" => draft
                            .controls
                            .get(k)
                            .cloned()
                            .unwrap_or(json!(draft.style.paper)),
                        "ink_alpha" => json!(params.fill[3]),
                        "ink" => json!(
                            draft
                                .controls
                                .get(k)
                                .and_then(|v| v.as_str())
                                .unwrap_or(&draft.style.ink)
                        ),
                        "width" if draft.paper.is_some() => {
                            json!(draft.paper.as_ref().map(|p| p.width))
                        }
                        "height" if draft.paper.is_some() => {
                            json!(draft.paper.as_ref().map(|p| p.height))
                        }
                        _ => values[k].clone(),
                    };
                    effective.insert(k.clone(), val);
                }
                data["values"] = json!(effective);
                data["revision"] = json!(draft.revision);
            }
            Ok(reply(data.to_string(), data))
        })())
    }

    #[tool(
        description = "Revise whole-draft handwriting controls, font or paper guide calibration. Use adjust_glyphs for a selection on one page. Font, size and guide changes can reflow text; inspect the new layout before using glyph IDs. An obsolete expected_revision rejects the edit. Before editing ordinary homework, keep the original review_id: call preview_handwriting(view=review) on the full page if this connection allows filing checks."
    )]
    async fn tune_handwriting(&self, Parameters(input): Parameters<Tune>) -> CallToolResult {
        let state = self.0.clone();
        tool_result(
            async {
                let permit = state.prepare_slot.clone().acquire_owned().await?;
                tokio::task::spawn_blocking(move || {
                    let _permit = permit;
                    tuning::apply(&state, input)
                })
                .await?
            }
            .await,
        )
    }

    #[tool(
        annotations(read_only_hint = true, open_world_hint = false),
        description = "Search bundled, personal and system fonts. Compare candidate typefaces on a saved draft with sample to get labeled images and tune_handwriting arguments. Samples include the paper and do not edit the draft."
    )]
    async fn list_fonts(
        &self,
        Parameters(input): Parameters<FontList>,
        ctx: RequestContext<RoleServer>,
    ) -> CallToolResult {
        if let Some(sample) = input.sample {
            return tool_result(
                self.render(ctx, move |state, engine, cancel| {
                    ensure!(
                        input.query.is_empty()
                            && input.source.is_none()
                            && input.offset == 0
                            && input.limit.is_none()
                            && !input.refresh,
                        "Use catalog search fields separately from sample"
                    );
                    engine::font_samples::compare(state, engine, sample, cancel)
                })
                .await,
            );
        }
        let include_sample_guidance = input.include_sample_guidance.unwrap_or(true);
        let query = FontSearch {
            query: input.query,
            source: input.source,
            offset: input.offset,
            limit: input.limit,
            refresh: input.refresh,
        };
        let state = self.0.clone();
        let result = async {
            let page = tokio::task::spawn_blocking(move || state.local_fonts.search(&query)).await??;
            let names: Vec<_> = page.fonts.iter().map(|font| &font.id).collect();
            let guidance = concat!(
                "Select only the main font for a new draft. Its letters and digits are the default, including for homework and lab reports. ",
                "For a hurried pen style, try 李国夫手写体.ttf if listed. Use a short line from the task with Chinese, an English term and a number or unit. ",
                "Save the actual paper, settings and task text first. Call list_fonts(sample={draft_id,fonts:[candidate_id]}) for labeled images of the same page, optionally adding crop:[x,y,width,height] around a mixed line. Compare stroke weight, slant, relative size and digit legibility. ",
                "If the style is undecided, show the sample, recommend a font based on what is visible, and ask if it fits before laying out the full page. ",
                "Keep an approved font, or apply the chosen candidate's tune_arguments once. Render diagram labels with that same draft font. For a less regular hand inspect describe_controls(group=variation) and preview a small change. If the user wants occasional corrections, inspect group=strike. Only consider separate settings for letters or digits when the user specifically requests them or expresses dissatisfaction with their appearance; then inspect describe_controls(group=typography)."
            );
            let mut data = json!({
                "entries": page.fonts, "total": page.total,
                "next_offset": page.next_offset, "user_dir": page.user_dir
            });
            let message = if include_sample_guidance {
                format!("{data}\n\n{guidance}")
            } else {
                data.to_string()
            };
            data["fonts"] = json!(names);
            if include_sample_guidance {
                data["sample_guidance"] = json!(guidance);
            }
            Ok(reply(message, data))
        }.await;
        tool_result(result)
    }

    #[tool(
        description = "Create a handwriting draft from Markdown, append a section or replace a section at expected_revision. On creation use paper_path for a local stationery image and paper_scene to select its workflow. Returns the draft ID and revision without rendering. Use replace_section_text for a local change in a plain section; read exact source before editing markup. Before replacing a section in ordinary homework, keep the original review_id: call preview_handwriting(view=review) on the full page if this connection allows filing checks."
    )]
    async fn save_section(&self, Parameters(input): Parameters<Save>) -> CallToolResult {
        tool_result(save::run(self, input).await)
    }

    #[tool(
        annotations(read_only_hint = true, open_world_hint = false),
        description = "Discover TeX package IDs, default flags and syntax examples before saving unfamiliar notation. Search by topic, ID or command. Omit the query to list built-ins. Enable include_custom only when asked for configured custom packages. Accepts no file paths and changes no settings."
    )]
    async fn list_tex_packages(
        &self,
        Parameters(input): Parameters<markdown::ListTexPackages>,
    ) -> CallToolResult {
        let result = async {
            let state = self.0.clone();
            let permit = state.prepare_slot.clone().acquire_owned().await?;
            let catalog = tokio::task::spawn_blocking(move || {
                let _permit = permit;
                markdown::list_packages(&state.worker, &input)
            })
            .await??;
            Ok(reply(catalog.to_string(), catalog))
        }
        .await;
        tool_result(result)
    }

    #[tool(
        description = "Replace one whole line in a plain section at expected_revision without resending source or embedded images. For formulas, code, headings or other markup use save_section with exact source. Retry only when the result requests retry_plain=true. Before editing ordinary homework, keep the original review_id: call preview_handwriting(view=review) on the full page if this connection allows filing checks."
    )]
    async fn replace_section_text(
        &self,
        Parameters(input): Parameters<ReplaceText>,
    ) -> CallToolResult {
        tool_result(replace_text::run(self, input).await)
    }

    #[tool(
        annotations(read_only_hint = true, open_world_hint = false),
        description = "Find or resume existing drafts across sessions. Returns up to 20 summaries, newest creations first, with a cursor for the next page."
    )]
    fn list_drafts(&self, Parameters(input): Parameters<List>) -> CallToolResult {
        tool_result(self.0.drafts.list(&input).map(|result| {
            let mut lines = vec!["## 本地稿件".to_owned()];
            for row in result["drafts"].as_array().into_iter().flatten() {
                lines.push(format!(
                    "- {} · `{}` · 版本 {} · {} 节",
                    row["title"].as_str().unwrap_or_default(),
                    row["draft_id"].as_str().unwrap_or_default(),
                    row["revision"],
                    row["sections"]
                ));
            }
            if input.offset.unwrap_or(0) == 0 && input.before_draft_id.is_none() && result["drafts"].as_array().is_some_and(Vec::is_empty) {
                lines.push("尚无已存稿件。用户已提供新作业正文时，直接用 save_section(markdown, style.homework=true) 建稿，再用返回的编号预览第一页；只在用户要求写在特定底纸上时才需要那张纸。".to_owned());
            }
            if let Some(id) = result["next_before_draft_id"].as_str() {
                lines.push(format!("下一页：`before_draft_id=\"{id}\"`"));
            }
            reply(lines.join("\n"), result)
        }))
    }

    #[tool(
        annotations(read_only_hint = true, open_world_hint = false),
        description = "Read saved checks and feedback by review_id or page without filing a check. Use page=\"last\" to repaginate with the current environment; use review_id to pin a historical check. Use trajectory for edits, annotations and evidence across versions. Text views include excerpt, summary and exact Markdown source."
    )]
    async fn read_section(
        &self,
        Parameters(input): Parameters<Read>,
        ctx: RequestContext<RoleServer>,
    ) -> CallToolResult {
        if input.view == Some(ReadView::Review) {
            return tool_result(self.read_review(input, ctx).await);
        }
        tool_result((|| {
            ensure!(
                input.feedback_origin.is_none() || input.view == Some(ReadView::Trajectory),
                "feedback_origin requires view=trajectory"
            );
            ensure!(
                input.page.is_none() && input.before_text.is_none(),
                "page and before_text require view=review"
            );
            if input.view == Some(ReadView::Trajectory) {
                ensure!(input.review_id.is_none(), "review_id requires view=review");
                let result = self.0.drafts.trajectory(&input)?;
                return Ok(reply(result.to_string(), result));
            }
            ensure!(input.cursor.is_none(), "cursor requires view=trajectory");
            let draft = self.0.drafts.snapshot(&input.draft_id, input.revision)?;
            ensure!(input.review_id.is_none(), "review_id requires view=review");
            let mut result = self.0.drafts.review(
                &input.draft_id,
                draft.revision,
                input.section.unwrap_or(1),
                input.offset.unwrap_or(0),
                input.limit.unwrap_or(1000),
                input.view.unwrap_or_default(),
            )?;
            result["style"] = serde_json::to_value(&draft.style)?;
            if !draft.controls.is_empty() {
                result["controls"] = json!(draft.controls);
            }
            if let Some(layout) = &draft.paper {
                result["paper"] = layout.summary();
            }
            if input.view == Some(ReadView::Summary) {
                result["tex_package_ids"] = json!(markdown::package_ids(
                    &self.0.drafts.tex_packages(draft.id)?
                ));
                return Ok(reply(result.to_string(), result));
            }
            let message = format!(
                "稿件 `{}` · 版本 {} · 第 {} 节 · 从第 {} 个字符起（共 {} 个）\n\n{}",
                input.draft_id,
                draft.revision,
                result["section"],
                result["offset"],
                result["total_chars"],
                result["markdown"].as_str().unwrap_or_default()
            );
            Ok(reply(message, result))
        })())
    }

    #[tool(
        annotations(open_world_hint = false),
        description = "Inspect a page: image shows the finished page without filing a check; paper shows the saved background; layout returns glyph IDs and geometry; review returns appearance evidence. An eligible full-page review files a check; crops and comparisons do not file a check. To adjust only new ink on a photo, use full-page view=review and pass returned describe_arguments unchanged to describe_controls (group=ink). If the PNG finish can soften both paper and ink, compare the finish in image view and use the same version and settings for ZIP."
    )]
    async fn preview_handwriting(
        &self,
        Parameters(input): Parameters<Preview>,
        ctx: RequestContext<RoleServer>,
    ) -> CallToolResult {
        tool_result(self.rsi_preview(input, ctx).await)
    }

    #[tool(
        description = "Attach a user's exact quote or your own model observation to a review_id. Does not advance the draft revision. Use read_section(view=review,review_id=...) to retrieve it."
    )]
    fn annotate_review(&self, Parameters(input): Parameters<ReviewFeedback>) -> CallToolResult {
        if self.0.preserve_reviews {
            return tool_result(Err(anyhow::anyhow!(
                "此连接保留原有检查记录，无法添加评语。可用 read_section(view=review) 查阅原单。"
            )));
        }
        tool_result(
            self.0
                .drafts
                .annotate(&input)
                .map(|data| reply(data.to_string(), data)),
        )
    }

    #[tool(
        description = "Revise selected glyphs or one whole drawing on a page using its layout IDs and revision. Use tune_handwriting for whole-draft changes. A revision conflict rejects the edit; read the latest layout and locate the glyphs again after edits. Before editing ordinary homework, keep the original review_id: call preview_handwriting(view=review) on the full page if this connection allows filing checks."
    )]
    async fn adjust_glyphs(
        &self,
        Parameters(input): Parameters<Nudge>,
        ctx: RequestContext<RoleServer>,
    ) -> CallToolResult {
        tool_result(
            self.render(ctx, move |state, engine, cancel| {
                let draft = state
                    .drafts
                    .snapshot(&input.draft_id, Some(input.expected_revision))?;
                let section = state
                    .drafts
                    .sections(draft.id, draft.revision, Some(input.section))?
                    .pop()
                    .context("Unknown section")?;
                ensure!(
                    input.note.as_ref().is_none_or(|s| s.chars().count() <= 320),
                    "Note exceeds 320 characters"
                );
                let (next, placement, count) = engine.adjust(&draft, section, &input, cancel)?;
                let mut message = format!("Saved revision {next}.");
                let mut data = json!({"draft_id":draft.id,"revision":next,"count":count});
                if let Some(report) = placement {
                    message.push(' ');
                    message.push_str(&report.summary());
                    data["placement"] = json!(report);
                }
                Ok(reply(message, data))
            })
            .await,
        )
    }

    #[tool(
        annotations(read_only_hint = true, open_world_hint = false),
        description = "Inspect MCP home file sizes, available volume space, limits and protected payload. Optionally scope logical counts and registered exports to one draft. Use before considering cleanup."
    )]
    async fn storage_usage(&self, Parameters(input): Parameters<storage::Usage>) -> CallToolResult {
        self.storage_task(move |store, drafts| store.usage(drafts, input))
            .await
    }
    #[tool(
        annotations(read_only_hint = true, open_world_hint = false),
        description = "Preview one draft's registered exports, eligible abandoned temporary files and byte estimates. Delivered files are report-only. No disk changes. Pass next_after_id to see more."
    )]
    async fn plan_cleanup(
        &self,
        Parameters(input): Parameters<storage::CleanupScope>,
    ) -> CallToolResult {
        self.storage_task(move |store, drafts| store.plan_cleanup(drafts, input))
            .await
    }
    #[tool(
        annotations(destructive_hint = true, open_world_hint = false),
        description = "Remove selected abandoned temporary files from a fresh plan in this session. Intended only for reclaiming failed exports. A plan is not permission to delete user deliverables. No paths, completed exports, manuscript history, fonts, papers or reviews can be selected."
    )]
    async fn apply_cleanup(
        &self,
        Parameters(input): Parameters<storage::ApplyCleanup>,
    ) -> CallToolResult {
        self.storage_task(move |store, drafts| store.apply_cleanup(drafts, input))
            .await
    }

    #[tool(
        description = "Deliver a saved revision as PDF for printing or ZIP of PNGs, including transparent ink assets. For print-and-report, report page count, unreviewed pages and pixel or comparison limitations. Use read_section to look up checks; request new ones only when needed. Pass include_file for supported host attachments. Return a host-confirmed attachment or its exact download URL when available. Otherwise give the server-local path in inline code and tell the user to open it on the computer running Panache."
    )]
    async fn export_handwriting(
        &self,
        Parameters(input): Parameters<Export>,
        ctx: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let progress_token = ctx.meta.get_progress_token();
        let peer = ctx.peer.clone();
        let result = self.render(ctx, move |state, engine, cancel| {
            let format = input.format.unwrap_or_default();
            let finish = engine::export_blur::finish(input.export_blur_px, input.export_blur_gradient)?;
            let active_finish = finish.filter(|f| f.active());
            ensure!(matches!(format, Format::Zip) || active_finish.is_none(), "Nonzero PNG blur requires format=zip. For PDF, omit the blur settings or use zero strength.");
            let revision = match input.rsi_task_id.as_deref() {
                Some(task_id) => Some(state.drafts.rsi_export_revision(task_id, &input.draft_id, input.revision)?),
                None => input.revision,
            };
            let draft = state.drafts.snapshot(&input.draft_id, revision)?;
            let sections = state.drafts.sections(&input.draft_id, draft.revision, None)?;
            let reviewed_pages = draft.reviewed_pages()?;
            let mut unreviewed = Vec::new();
            let mut visibility_flags = 0;
            let mut ruled_flags = Vec::new();
            let simple_paper = draft.paper.as_ref().is_some_and(|p| p.scene != PaperScene::Photographed);
            let reflect = draft.style.homework && !state.preserve_reviews && !simple_paper;
            let mut evidence = Vec::new();
            let topics = if reflect {
                draft.experience_topics(&sections)?
            } else {
                Default::default()
            };
            let mut validation_pages = Vec::new();
            let mut matching = 0;
            let mut different = Vec::new();
            let mut pdf_pages_with_alpha = Vec::new();
            let params = controls::parameters(&draft, 1, &draft.controls)?;
            let zero_text_ink = params.ink_opacity == 0 || params.fill[3] == 0;
            let pdf_adds_paper = matches!(format, Format::Pdf) && params.transparent_background;
            let pdf_may_drop_alpha = matches!(format, Format::Pdf) && draft.paper.is_some();
            let render = |writer: &mut storage::BudgetWriter<'_>| {
                let pages = engine.export(writer, &draft, sections, (format, active_finish), cancel, |pages, section, page, image| {
                    match reviewed_pages.get(&(section, page)) {
                        Some(record) => {
                            visibility_flags += usize::from(record.visibility_flag);
                            if record.flagged_ruled_cells > 0 {
                                ruled_flags.push(json!({"section":section,"page":page,"review_id":record.review_id,
                                    "flagged_cells":record.flagged_ruled_cells}));
                            }
                            if reflect && record.pixel_sha256.is_some() && evidence.len() < 8 {
                                evidence.push(json!({"section":section,"page":page,
                                    "earlier_reference":record.earlier_reference,
                                    "reference":{"revision":draft.revision,"review_id":record.review_id}}));
                            }
                            if !pdf_adds_paper && let Some(saved) = &record.pixel_sha256 {
                                if pdf_may_drop_alpha && image.pixels().any(|pixel| pixel[3] != 255) {
                                    pdf_pages_with_alpha.push(json!({"section":section,"page":page}));
                                } else if review::pixel_sha256(image) == *saved {
                                    matching += 1;
                                    if let Some(tags) = topics.get(&section)
                                        .filter(|tags| tags.len() > 1 && validation_pages.len() < 8 && active_finish.is_none())
                                    {
                                        validation_pages.push(json!({"section":section,"page":page,"tags":tags,
                                            "reference":{"revision":draft.revision,"review_id":record.review_id},
                                            "earlier_reference":record.earlier_reference,"pixel_sha256":saved}));
                                    }
                                } else {
                                    different.push(json!({"section":section,"page":page}));
                                }
                            }
                        }
                        None => unreviewed.push(json!({"section":section,"page":page})),
                    }
                    if let Some(token) = &progress_token {
                        let update = rmcp::model::ProgressNotificationParam::new(token.clone(), pages as f64)
                            .with_message(format!("{pages} pages rendered"));
                        let _ = tokio::runtime::Handle::current().block_on(peer.notify_progress(update));
                    }
                })?;
                let delivery = input.rsi_task_id.as_deref().map(|task_id| storage::RsiDelivery {
                    task_id,
                    pixel_matched: unreviewed.is_empty() && different.is_empty() && !pdf_adds_paper
                        && pdf_pages_with_alpha.is_empty() && matching == pages && pages > 0,
                });
                Ok((pages, delivery))
            };
            let storage::PublishedExport {id: export_id, path, pages, file, application} = state.storage.export(
                &state.drafts, draft.id, draft.revision, format, input.applied_experience_ids.as_deref(), render,
            )?;
            let reviewed = pages - unreviewed.len();
            let direct_delivery = simple_paper || (draft.paper.is_none() && params.transparent_background && matches!(format, Format::Zip));
            let warning = if zero_text_ink || visibility_flags > 0 {
                "墨迹可见性需要复查。"
            } else if reviewed < pages && !direct_delivery {
                "未复盘页的局部墨迹可见性尚未核验。"
            } else {
                ""
            };
            let remaining = if unreviewed.is_empty() {
                String::new()
            } else {
                format!(" 未建整页检查单的节内页码：{}。", serde_json::to_string(&unreviewed)?)
            };
            let mut review = json!({
                "pages_with_evidence": reviewed,
                "pages_with_visibility_flags": visibility_flags,
                "global_text_ink_zero": zero_text_ink,
                "pages_without_visibility_evidence": unreviewed.len(),
                "unreviewed_pages": unreviewed,
            });
            let mut pixel_warning = String::new();
            if pdf_adds_paper && reviewed > 0 {
                review["pdf_pixels"] = json!({
                    "status":"not_compared_transparent_preview",
                    "reviewed_pages_not_compared":reviewed,
                });
                pixel_warning.push_str(" PDF 含底纸。已有检查单来自透明预览，本次未比对像素。");
            } else {
                let without_digest = reviewed - matching - different.len() - pdf_pages_with_alpha.len();
                if !different.is_empty() {
                    let stage = match format {
                        Format::Pdf => "PDF 中",
                        Format::Zip if active_finish.is_some() => "柔化前",
                        Format::Zip => "ZIP 中",
                    };
                    pixel_warning = format!(" {stage}这些页的像素与该版最近一次整页检查单不一致：{}。", serde_json::to_string(&different)?);
                }
                if without_digest > 0 {
                    pixel_warning.push_str(&format!(" {without_digest} 页的检查单没有像素摘要，无法比对。"));
                }
                let mut comparison = json!({
                    "pages_matching_latest_review": matching,
                    "different_pages": different,
                    "reviewed_pages_without_digest": without_digest,
                });
                if !pdf_pages_with_alpha.is_empty() {
                    pixel_warning.push_str(&format!(" PDF 不保留透明底纸的透明度，未比对这些页：{}。", serde_json::to_string(&pdf_pages_with_alpha)?));
                    comparison["not_compared_translucent_pages"] = json!(pdf_pages_with_alpha);
                }
                let field = if matches!(format, Format::Pdf) { "pdf_pixels" } else { "zip_pixels" };
                review[field] = if let Some(finish) = active_finish {
                    let mut evidence = json!({"status":"not_compared_after_export_blur","before_blur":comparison});
                    finish.write_metadata(&mut evidence);
                    pixel_warning.push_str(" 此次导出的 PNG 已按所选参数柔化。检查单的像素摘要对应柔化前的页面。");
                    evidence
                } else { comparison };
            }
            let mut message = format!("已导出 **{pages} 页**（版本 {}）。该版已有 {reviewed}/{pages} 页复盘证据。{warning}{remaining}{pixel_warning}\n\n运行 Panache 的电脑上的文件：`{}`", draft.revision, path.display());
            if !ruled_flags.is_empty() {
                message.push_str(&format!("\n本版有 {} 页的检查单提示墨迹紧邻或跨过横线，或多行文字落入同一格。按 review_id 查看具体位置并核对原图。", ruled_flags.len()));
                review["pages_with_ruled_row_flags"] = json!(ruled_flags);
            }
            let mut metadata = json!({
                "draft_id": input.draft_id, "revision": draft.revision, "export_id": export_id, "path": path, "pages": pages, "review": review,
            });
            if matches!(format, Format::Zip) && let Some(finish @ engine::export_blur::Finish::Gradient(_)) = finish {
                finish.write_metadata(&mut metadata);
            }
            if let Some(application) = application {
                message.push_str("\n\n");
                message.push_str(&application.receipt_text());
                metadata["experience_application"] = serde_json::to_value(application)?;
            }
            let message = if let Some(task_id) = input.rsi_task_id {
                metadata["rsi_task_id"] = json!(task_id);
                format!("{message}\n\nRSI 任务 `{task_id}` 已按选定版本 {} 导出。", draft.revision)
            } else {
                message
            };
            let mut result = reply(message, metadata);
            if input.include_file {
                delivery::include_file(&mut result, file, &path, format);
            }
            if reflect {
                delivery::append_experience_reflection(&mut result, draft.id, draft.revision, &export_id, &evidence, reviewed);
            }
            if warning.is_empty() && !validation_pages.is_empty() {
                match state.drafts.validation_opportunity(draft.id, draft.revision, &export_id, &validation_pages) {
                    Ok(Some(offer)) => delivery::append_experience_validation(&mut result, offer),
                    Ok(None) => {}
                    Err(error) => eprintln!("Could not find homework validation opportunity: {error}"),
                }
            }
            Ok(result)
        }).await;
        tool_result(result)
    }
}

fn asset(key: &str, beside: &Path, name: &str, source: &str) -> PathBuf {
    env::var_os(key).map(PathBuf::from).unwrap_or_else(|| {
        let installed = beside.join(name);
        if installed.exists() || beside.join("VERSION").is_file() {
            installed
        } else {
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join(source)
        }
    })
}

#[tokio::main]
async fn main() -> Result<()> {
    let exe = env::current_exe()?;
    let beside = exe.parent().context("Missing executable directory")?;
    let font_dir = asset(
        "PANACHE_FONT_DIR",
        beside,
        "font_assets",
        "assets/font_assets",
    );
    let engine = Engine::new(font_dir.clone())?;
    let worker=asset("PANACHE_MARKDOWN_WORKER",beside,"prepare-text-worker.js","app/web/prepare-text-worker.js")
        .canonicalize().context("Build the Markdown worker with python scripts/build-text-worker.py, or set PANACHE_MARKDOWN_WORKER")?;
    let home = env::var_os("PANACHE_MCP_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            env::var_os("LOCALAPPDATA")
                .or_else(|| env::var_os("XDG_DATA_HOME"))
                .map(PathBuf::from)
                .or_else(|| env::var_os("HOME").map(|v| PathBuf::from(v).join(".local/share")))
                .map(|p| p.join("Panache/mcp"))
        })
        .context("Set PANACHE_MCP_HOME to a writable directory")?;
    let output = home.join("exports");
    fs::create_dir_all(&output)?;
    let drafts = Drafts::open(&home)?;
    let preserve_reviews = match env::var_os("PANACHE_MCP_PRESERVE_REVIEWS").as_deref() {
        None => false,
        Some(value) if value == "0" => false,
        Some(value) if value == "1" => true,
        _ => anyhow::bail!("PANACHE_MCP_PRESERVE_REVIEWS must be 0 or 1"),
    };
    let rsi_enabled = env::var_os("PANACHE_MCP_RSI")
        .as_deref()
        .is_some_and(|value| value == "1");
    let state = State {
        preserve_reviews,
        rsi_enabled,
        tools: Panache::visible_tools(rsi_enabled),
        storage: storage::Storage::open(&home)?,
        drafts,
        local_fonts: LocalFonts::new(engine.names.clone(), Limits::default().max_file_bytes)
            .with_bundled_dir(font_dir),
        fonts: engine.names.clone(),
        engine: Mutex::new(engine),
        paper_focus: Default::default(),
        worker: fs::read_to_string(worker)?.into(),
        render_slot: Arc::new(Semaphore::new(1)),
        prepare_slot: Arc::new(Semaphore::new(1)),
    };
    Panache(Arc::new(state))
        .serve(rmcp::transport::stdio())
        .await?
        .waiting()
        .await?;
    Ok(())
}
