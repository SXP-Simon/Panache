mod ai_tools;
mod controls;
mod delivery;
mod document_import;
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
mod writerstudio;

use anyhow::{Context, Result, ensure};
use drafts::Drafts;
use engine::Engine;
use handwriting_core::{
    Cancellation, Limits,
    local_fonts::{FontDirectory, FontSearch, LocalFonts},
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

fn export_progress(ctx: &RequestContext<RoleServer>) -> impl Fn(usize) + use<> {
    let progress_token = ctx.meta.get_progress_token();
    let peer = ctx.peer.clone();
    move |pages| {
        if let Some(token) = &progress_token {
            let update = rmcp::model::ProgressNotificationParam::new(token.clone(), pages as f64)
                .with_message(format!("{pages} pages rendered"));
            let _ = tokio::runtime::Handle::current().block_on(peer.notify_progress(update));
        }
    }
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
        let instructions = concat!(
            "When someone only asks for handwriting help, use the text or photo already supplied. If the outcome is unclear, offer only relevant examples: a printable page, writing on their own sheet, or just the ink to paste elsewhere. Ask one short question, inviting them to paste missing text in the same turn. Skip this choice for a clear request. ",
            "For an undecided layout show one page with view=image. Invite a concrete change such as larger writing or lighter ink. After feedback show the revised page and export the version the user chose. ",
            "If a required area of a photo is outside the frame, or blur, occlusion or perspective prevents locating it, identify that area before drafting. ",
            "Ask for a photo clearly showing it or permission to fill only visible areas; wait before saving or trial placement. If partial work was requested, proceed there. ",
            "When the user identifies the purpose of an uploaded sheet, pass paper_scene: artwork for composition, clean_notes for a flat note or clear scan, photographed for matching a physical photo. Otherwise omit it and follow paper.scene from save_section. conservative_fallback means the evidence was inconclusive. ",
            "For clean_notes, save and export; preview if requested or placement is uncertain. Keep the first result when it fits. For artwork or social copy, choose the requested ink, font and composition. For ink alone set style.transparent_background=true on creation and export format=zip. A style comparison is optional. ",
            "Use search_homework_experience with the user's original words when the selected homework workflow offers experience_search. Apply validated rules within their scope. Recheck the affected location after an edit. When export returns experience_reflection, consider only lessons supported by existing evidence. ",
            "When a published homework export offers experience_validation and its matched_tags concern the work you just checked, call its read_candidate tool to check scope. If work you already observed directly tests the rule, call validate_homework_experience with the offered delivery and review references, kind, passed and a concrete observation. This check is optional for delivery and separate from deciding whether to record a new lesson. Skip unrelated or inconclusive cases and deliver the published file. Never apply a candidate to this assignment or change, re-review, or re-export the draft for validation. \x20",
            "For a school assignment, even text alone, set style.homework=true on creation; omit font unless the user specifies one. For math, set style.math_writing_style=loose for scratch calculations or hurried lecture notes, neat for a clean copy or handout. Use style.ink_thickness for a heavier or lighter pen across text and math. On an existing draft set either field under tune_handwriting.changes. For general letter variation (字稍微草一点), inspect describe_controls(group=variation). For requested crossed-out mistakes (涂改痕迹), inspect group=strike. ",
            "Standard TeX needs no package selection. For unfamiliar disciplinary notation, use list_tex_packages by topic or command before saving. New drafts enable default built-ins; [] disables extensions. Only query configured custom packages when the user asks to use them. Keep literal commands in Markdown backticks. Existing drafts keep their saved definitions. ",
            "English letters and digits follow the main font by default. Leave Latin controls unset unless the user requests a different look for them or dislikes how they appear. For requested mixed text use style.latin_font, latin_font_scale and latin_digits on creation. Adjust Han, English and digit strokes independently using han_thickness, latin_thickness and digit_thickness in style at creation or tune_handwriting.changes on an existing draft. For a font comparison, show the labeled images from list_fonts(sample=...) on the actual draft paper and mixed text. A paper_path must be readable on the server computer. For a chat photo, use client transfer or run Panache on the computer with the photo. Ask for the missing file only if needed. ",
            "For print-and-report, export once and report review.unreviewed_pages. Look up existing receipts with read_section(view=review); full-page preview_handwriting(view=review) files a check. Last-page lookups use current pagination and cannot confirm the historical last page. Follow photo_appearance.preview_arguments for a native detail crop. ",
            "For photographed ruled paper, check the final revision page by page against the original. Use ruled_row_check for each row's start, indent, ink clearance, local letter height and diagram reservations. If placement drifts, measure the real line endpoints for paper_guides, reflow and recheck affected pages. ",
            "For new labeled diagrams use the native [flowchart] example in save_section.markdown. On photos use diagram_perspective_check to compare the entire drawing and its labels with the local paper plane. Adjust only when the difference is visible and the correction can be measured. ",
            "For realistic ink, use the relevant paper_focus_check and local_paper_ink_check crops to compare added strokes and printed marks across light and focus changes. Follow png_finish_comparison if returned. Plain PNGs need no blur. For requested light uniform softness start at export_blur_px=0.6; preview directional export_blur_gradient at both anchors and between them before exporting the same finish. If the host cannot see the image, report the measurements and ask the user to inspect it before judging its appearance. ",
            "On forms and artwork, honor the specified or delegated placement, including field orientation and printed labels. ",
            "If the intended writing area is ambiguous, ask which field to fill or leave clear. ",
            "Photo coordinates use native output pixels; local dx/dy use paper-space pixels. ",
            "Inspect appearance with view=image; revisit actions with read_section(view=trajectory)."
        );
        let draft_intent = concat!(
            "First identify the source of the work. For a PDF or DOCX the user wants handwritten, call import_document with its absolute path on this computer. If confirmation is required, show what may be missing and wait for the user before retrying with allow_partial=true. ",
            "When the user supplies text or a problem to write out and asks to see page one, they mean the first page of the new output. Call save_section first (style.homework=true for a new assignment), then preview the returned draft_id. Look up a saved draft only when the user refers to one, even if an existing draft resembles the supplied text. "
        );
        let mode = if self.0.preserve_reviews {
            "This connection preserves stored reviews. Use view=image to inspect and export_handwriting to print. "
        } else {
            "When correcting ordinary homework, obtain the original revision's full-page review (preview_handwriting view=review) before editing; keep its review_id and any relevant region so you can inspect the same place afterward. "
        };
        let rsi = if self.0.rsi_enabled {
            " For a requested iterative policy experiment, use start_rsi_task after creating the initial draft. The host model chooses and explains each bounded action using the pinned policy and actual preview evidence."
        } else {
            ""
        };
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new(
                "panache-mcp",
                handwriting_core::app_version(),
            ))
            .with_instructions(format!("{mode}{draft_intent}{instructions}{rsi}"))
    }
}

#[tool_router]
impl Panache {
    #[tool(
        annotations(read_only_hint = true, open_world_hint = true),
        description = "Ask the configured AI service (DeepSeek / OpenAI / OpenAI-compatible, key from env HANDWRITING_AI_*) to write body text that follows Panache's editor conventions (math in $...$, --- page break, >>> right aligned, circuitikz, \\ce chemistry, Markdown tables). Returns the text only, ready to pass to save_section. Use this to draft or rewrite section text from a requirement."
    )]
    async fn ai_generate_text(
        &self,
        Parameters(input): Parameters<ai_tools::GenerateTextInput>,
    ) -> CallToolResult {
        let ai = panache_ai::AiConfig::from_env();
        match ai
            .generate_text(
                input.provider.as_deref(),
                input.model.as_deref(),
                &input.instruction,
                input.context.as_deref(),
                input.chinese.unwrap_or(true),
            )
            .await
        {
            Ok(out) => reply(
                out.text.clone(),
                json!({"provider": out.provider, "model": out.model, "text": out.text}),
            ),
            Err(e) => CallToolResult::error(vec![ContentBlock::text(format!(
                "{}: {}",
                e.code, e.message
            ))]),
        }
    }

    #[tool(
        annotations(read_only_hint = true, open_world_hint = false),
        description = "List AI service providers configured on this machine (from env HANDWRITING_AI_*_API_KEY), their base URLs and default models."
    )]
    async fn ai_list_providers(&self) -> CallToolResult {
        let ai = panache_ai::AiConfig::from_env();
        let providers = ai.providers();
        let value = serde_json::to_value(&providers).unwrap_or_else(|_| json!([]));
        reply(value.to_string(), json!({"providers": value}))
    }

    #[tool(
        annotations(read_only_hint = true, open_world_hint = true),
        description = "List models available from a configured AI service provider (GET {base}/models). Pass provider id deepseek / openai / compat; omit to use the first configured provider."
    )]
    async fn ai_list_models(
        &self,
        Parameters(input): Parameters<ai_tools::ListModelsInput>,
    ) -> CallToolResult {
        let ai = panache_ai::AiConfig::from_env();
        match ai.list_models(input.provider.as_deref()).await {
            Ok(models) => reply(
                models.join("\n"),
                json!({"provider": input.provider.unwrap_or_default(), "models": models}),
            ),
            Err(e) => CallToolResult::error(vec![ContentBlock::text(format!(
                "{}: {}",
                e.code, e.message
            ))]),
        }
    }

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
        description = "List groups with {}. Pass group for fields, units, ranges and choices; add draft_id for effective values (optional revision). Use layout for text spacing and geometry, tune_handwriting.paper_guides for measured stationery lines, variation for loose writing, strike for occasional crossed-out mistakes, ink for whole-draft stroke thickness and typography for math_writing_style, Latin font, scale and digits."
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
        description = "Revise a draft's controls, font_path or paper_guides. For hurried math strokes pass changes.math_writing_style=loose; for a clean copy use neat. If the user wants earlier hand-placed text kept in place, pass preserve_local_adjustments=true on this call. Ink-only changes keep placement. Map the writing area onto the first/last writable baselines even on artwork or unruled paper. After a font, size or guide change, inspect the new layout and ruled_row_check on lined paper. Use view=image to inspect without filing a check."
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
        description = "Search bundled, personal and system fonts. Set include_sample_guidance=false when only looking up an already approved font. To compare fonts on the saved paper, pass sample with draft_id, one or two candidate IDs and an optional native-pixel crop. The current image retains local edits. Candidates reflow, so check which words occupy the same region. Samples show the paper even for transparent PNG drafts. Returns labeled images and tune_handwriting arguments without editing the draft."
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
        description = "Create a draft from text or a problem supplied in chat. To show its first page, save first, then preview. Saves Markdown without rendering. Use standard TeX without selecting packages. For unfamiliar subject-specific notation, call list_tex_packages by topic or command before saving and check its example and default_enabled flag. Omit tex_packages to use defaults. Select a custom ID at creation only when the user asks for their configured package. Keep commands meant to be copied verbatim in backticks. If a command is unavailable, do not guess a package or change settings. For schoolwork with or without a photo, set style.homework=true. For a math scratchpad, set style.math_writing_style=loose. Choose neat for a clean copy. Use replace_section_text for a local change in a wholly plain section. For a section with formulas, code or other markup, read the exact source before updating. For new flowcharts use \\begin{circuitikz}[flowchart] with node[ellipse] for start/end, node[rectangle], node[diamond] or node[circle] and \\draw[->] connections. The labels and outlines use the manuscript pen. Keep the diagram at natural scale. On a photo inspect diagram_perspective_check: compare its whole frame and labels with the local paper plane, both across and down the sheet, as well as their pen weight. On creation, optionally import a local stationery image with paper_path. Use paper_scene for a stated intent, or omit for automatic routing. For a transparent lettering asset set style.transparent_background=true. Append or revise a section with expected_revision. Each section starts a new page. Keep the returned draft_id and revision. Returns detected paper.alignment."
    )]
    async fn save_section(&self, Parameters(input): Parameters<Save>) -> CallToolResult {
        tool_result(save::run(self, input).await)
    }

    #[tool(
        description = "Create a new handwriting draft from a local PDF or Word DOCX. Pass the original file's absolute path on the computer running Panache. PDF uses its text layer; DOCX preserves supported text, formulas and embedded pictures. If status=confirmation_required, explain the warnings and retry with allow_partial=true only after user approval. Preview or export the returned draft_id when status=imported. For assignments set style.homework=true."
    )]
    async fn import_document(
        &self,
        Parameters(input): Parameters<document_import::ImportDocument>,
    ) -> CallToolResult {
        document_import::run(self, input).await
    }

    #[tool(
        annotations(read_only_hint = true, open_world_hint = false),
        description = "Discover TeX capabilities before saving unfamiliar notation. With no query, list built-in package IDs, short purposes and default flags. Search by topic, ID, command or environment. standard_examples contain ready-to-paste markdown for supported core notation, not package IDs. Leave tex_packages omitted for default built-ins and ordinary TeX. Use include_custom=true only when the user asks for their configured custom packages. A matching custom command returns its spelling and argument syntax. An empty search is not a support verdict. Keep unfamiliar source intact. This tool accepts no file paths and changes no settings."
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
        description = "Replace one whole line in an existing section at its current revision without resending Markdown or inline images. The entire section must consist of blank-line-separated blocks: single lines of letters (including Han characters), digits and interior ASCII spaces, or validated standalone embedded images. Skip this shortcut for sections containing formulas, code, headings or other formatting. On refusal follow the recovery instructions. Retry only when the result requests retry_plain=true."
    )]
    async fn replace_section_text(
        &self,
        Parameters(input): Parameters<ReplaceText>,
    ) -> CallToolResult {
        tool_result(replace_text::run(self, input).await)
    }

    #[tool(
        annotations(read_only_hint = true, open_world_hint = false),
        description = "Look up saved drafts across sessions when the user wants to find, list, or resume earlier work. When the user supplies a problem to write out and wants to see page one, call save_section directly even if other drafts exist. Returns up to 20 summaries, newest creations first. Continue with before_draft_id=next_before_draft_id when returned."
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
        description = "Read saved checks without filing one: view=review with review_id (检查单号), or section and page at a revision (default: current). For a check before added text, pass its literal before_text and section; page=\"last\" repaginates the old revision with the current environment. It cannot confirm the original last page. On a miss use IDs in other_recorded_reviews to read known checks. Cite review_id and receipt_summary or report no_recorded_review. Stored measurements and feedback belong to that version. Use view=trajectory for edits and evidence across versions; filter section and feedback_origin=user_quote for events[].details.text. Text views: excerpt (default, omits image data), summary (includes saved TeX package IDs), source (exact Markdown). When paging through one source revision, pass the revision returned by the first source page on every subsequent page together with its next_offset."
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
        description = "Use view=image to see the page without filing a check. On the photographed workflow, ruled_row_check compares visible ink with the rulings when available. A full-page view=review without compare_revision renders and records a check. To look up an existing check without rendering use read_section(view=review, section, page). view=review returns paper, finished appearance, overlay and full-page evidence. For a diagram on photographed paper, open diagram_perspective_check in review to compare the current four corners with the local paper axes. Its layout_arguments identify the whole drawing. To adjust only new ink on a photo, use full-page view=review; if photo_ink_adjustment is returned, pass its describe_arguments unchanged to describe_controls (group=ink), compare native crops, and preserve the print. Only when the requested PNG finish can soften both paper and ink, set export_blur_px for uniform softness or export_blur_gradient for two full-page focus anchors in image view. Use the same finish for ZIP. Add region for a 1:1 crop. Open the supplied crop arguments at native size before adjusting softness. With compare_revision and no region it reads stored data, review IDs, intervening edits and limitations. Add before_review_id to pin the earlier stored check for that draft, revision, section and page. With region it rerenders labeled crops in the current environment using native image coordinates and measures visible changes. The crops do not contain archived pixels. Add compare_revision for paired before/after and previous_region for the old location of moved content. Use a separate region to inspect protected content. view=layout returns glyph IDs and base boxes [x,y,width,height], paginated by offset/limit. Use region to select current glyph centers. drawings_only selects native diagrams and whole raster drawings. illustrations_only selects raster units including independently editable details. Edit its Markdown to change a label. Projected layouts include base photo_quad (TL,TR,BR,BL) and photo_baseline. view=paper returns the saved background."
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
        description = "Adjust selected glyphs by IDs from this section/page's layout at the same revision. For worksheet lettering use natural_line with two image points on the writing baseline. It preserves original letter proportions and spacing in paper space, replaces prior warps, and leaves unused row width blank. Use one uniform size across related rows. For an entire diagram on a photo, inspect diagram_perspective_check first. Use whole_drawing=true with its single root ID and place_center to translate all parts, or target_quad when four measured corners require a correction. Use target_quad only for an intentional exact four-corner warp. Offsets and per-glyph shape are in paper space. After an intervening edit, read the latest layout and locate the intended glyph again; do not reuse old IDs by changing only expected_revision."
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
        description = "Export a page or all_pages to a local WriterStudio .wsproj, panache-plotter v1 .plotter.json (format=\"json\", optional max_segment_mm arc subdivision for SCARA), or one page to 1:1 mm SVG (format=\"svg\", optional svg_grouping=\"blocks\"|\"by_color\"|\"by_kind\"|\"axidraw\"|\"preview\"), offline GRBL/grblHAL/Marlin/Klipper G-code (format=\"gcode\", optional gcode config with servo dialects, park_mm, frame/alignment/bed_mm/pen swaps/dot_dwell_ms/merge_gap_mm/progress=\"off\"|\"comments\"|\"m73\"|\"lcd\", rejected in frame mode, avoid m73/lcd on stock 8-bit GRBL 1.1), or classic HP-GL (format=\"hpgl\", optional hpgl config with 40 units/mm, origin/offset_mm/angle_deg/two_point_align, velocity_cm_s, force FS 1..=8, park_mm, frame_only, 8-slot pen_carousel, bed_mm, merge_gap_mm). Optional dot_dab=true expands pinpoint dots into a subtle tilted rolling micro-orbit across all five formats. Set calibration=true (optional calibration_height_mm) to emit a 4-block pure-vector hardware calibration sheet in any of the five formats. Hybrid retains native paths and estimates other centerlines. No paper, fonts or machine control. Check pen width, dots and travel before use. Pressure and stroke order are approximate."
    )]
    async fn export_writerstudio(
        &self,
        Parameters(input): Parameters<WriterStudio>,
        ctx: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let progress = export_progress(&ctx);
        tool_result(
            self.render(ctx, move |state, engine, cancel| {
                writerstudio::export(state, engine, cancel, input, progress)
            })
            .await,
        )
    }

    #[tool(
        description = "Export a revision in section order as PDF (default, includes paper) or ZIP of PNGs. For print-and-report, return the path, page count, review.unreviewed_pages and any pixel mismatch or comparison limitation in the receipt. To look up a listed page use read_section(view=review); only a requested new check needs preview_handwriting(view=review) at the exported revision. ZIP supports uniform export_blur_px or directional export_blur_gradient as shown in preview_handwriting. For transparent PNGs set style.transparent_background=true on creation (or tune transparent_background on an existing draft), then export ZIP. For clients that can receive embedded files, request include_file. An embedded resource URI is not a user-visible download URL. The returned path is local to the computer running Panache. With only this path, tell the user in their language: 'On the computer running Panache, open this file: <path>'. Put the path in inline code, never in a download link. If the chat host confirms a visible attachment, point to that attachment instead; if its receipt gives a download URL, include that exact URL in the final reply."
    )]
    async fn export_handwriting(
        &self,
        Parameters(input): Parameters<Export>,
        ctx: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let progress = export_progress(&ctx);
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
                    progress(pages);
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

fn asset(beside: &Path, name: &str, source: &str) -> PathBuf {
    let installed = beside.join(name);
    if installed.exists() || beside.join("VERSION").is_file() {
        installed
    } else {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(source)
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let exe = env::current_exe()?;
    let beside = exe.parent().context("Missing executable directory")?;
    let font_dir = env::var_os("PANACHE_FONT_DIR")
        .map(|dir| FontDirectory::Plain(dir.into()))
        .or_else(|| FontDirectory::installed(beside))
        .unwrap_or_else(|| {
            FontDirectory::Plain(asset(beside, "font_assets", "assets/font_assets"))
        });
    let engine = Engine::new(font_dir)?;
    let fonts: Vec<_> = engine.font_files.keys().cloned().collect();
    let worker = env::var_os("PANACHE_MARKDOWN_WORKER")
        .map(PathBuf::from)
        .unwrap_or_else(|| asset(beside, "prepare-text-worker.js", "app/web/prepare-text-worker.js"))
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
        local_fonts: LocalFonts::new(fonts.clone(), Limits::default().max_file_bytes)
            .with_bundled_files(engine.font_files.clone()),
        fonts,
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
