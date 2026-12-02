use super::*;
use std::collections::BTreeMap;

#[derive(Clone, PartialEq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    /// How the host executes a candidate edit.
    pub execution: String,
    /// What to measure and which visual evidence to inspect.
    pub review: String,
    /// How the host chooses between reviewed candidate revisions.
    pub selection: String,
    /// Which uncertainty and experiment to prioritize next.
    pub experiment: String,
    /// Total decisions per task including its final select or stop.
    pub max_steps: usize,
    pub allowed_edit_tools: Vec<EditTool>,
    pub compare_before_select: bool,
}

#[derive(Deserialize, Serialize)]
pub(super) struct Policy {
    policy_id: String,
    parent_policy_id: Option<String>,
    source_task_ids: Vec<String>,
    pub(super) rules: Rules,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Publish {
    pub policy_id: String,
    pub parent_policy_id: String,
    /// Closed tasks on the parent policy whose evidence motivated the change.
    pub source_task_ids: Vec<String>,
    pub rules: Rules,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PolicyQuery {
    /// Omit to list recent versions. Use the exact ID to read a pinned document.
    pub policy_id: Option<String>,
    /// Include the current evidence guide alongside the list or policy document.
    #[serde(default)]
    pub include_evidence_guide: bool,
    /// Request an exact guide for comparison or replay, independently of the policy version.
    pub evidence_guide_version: Option<EvidenceGuide>,
}

#[derive(Clone, Copy, Deserialize, JsonSchema)]
pub enum EvidenceGuide {
    #[serde(rename = "paper-homework/1")]
    Original,
    #[serde(rename = "paper-homework/2")]
    Photo,
}

#[derive(Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Validate {
    pub policy_id: String,
    /// Completed tasks using this version on distinct held-out cases.
    pub task_ids: Vec<String>,
    /// Optional completed parent-policy tasks. Use separate drafts with identical starting cases for paired A/B.
    #[serde(default)]
    pub baseline_task_ids: Vec<String>,
    /// Host-reported outcome including failures, metrics and limitations.
    pub conclusion: String,
}

pub(super) fn seed(db: &Connection) -> Result<()> {
    let policy = Policy { policy_id: "pilot-v1".into(), parent_policy_id: None, source_task_ids: vec![],
        rules: Rules {
            execution: "Use one existing editing tool per decision. Preserve the supplied content, paper and requested placement.".into(),
            review: "Inspect the rendered candidate against the objective. Cite a full-page check or task-bound preview at the same revision.".into(),
            selection: "Select the candidate that best satisfies the objective; stop with the unresolved reason if none qualifies.".into(),
            experiment: "Choose a small reversible change that tests an observed problem. Request evidence first when the next edit is unclear.".into(),
            max_steps: 8, allowed_edit_tools: vec![EditTool::TuneHandwriting, EditTool::AdjustGlyphs, EditTool::SaveSection, EditTool::ReplaceSectionText],
            compare_before_select: false
        }
    };
    db.execute(
        "INSERT OR IGNORE INTO rsi_policies(id,document) VALUES(?,?)",
        params![policy.policy_id, serde_json::to_string(&policy)?],
    )?;
    Ok(())
}

pub(super) fn load(db: &Connection, id: &str) -> Result<Policy> {
    let s: String = db
        .query_row("SELECT document FROM rsi_policies WHERE id=?", [id], |r| {
            r.get(0)
        })
        .optional()?
        .context("Unknown policy; use read_rsi_policy to list versions")?;
    Ok(serde_json::from_str(&s)?)
}

fn held_out_tasks(
    db: &Connection,
    ids: &[String],
    policy_id: &str,
    source_drafts: &HashSet<String>,
    source_cases: &HashSet<String>,
) -> Result<BTreeMap<String, Task>> {
    let mut tasks = BTreeMap::new();
    let mut drafts = HashSet::new();
    for id in ids {
        let t = task(db, id)?;
        ensure!(
            t.status != "active"
                && t.policy_id == policy_id
                && t.decisions.iter().any(|d| !d.input.review_ids.is_empty()),
            "Validation requires closed tasks citing evidence on policy {policy_id}"
        );
        ensure!(
            !source_drafts.contains(&t.draft_id) && !source_cases.contains(&t.case_fingerprint),
            "Validation cases must be separate from policy source drafts and their starting cases"
        );
        let case_key = if t.case_fingerprint.is_empty() {
            &t.draft_id
        } else {
            &t.case_fingerprint
        };
        ensure!(
            drafts.insert(t.draft_id.clone()) && tasks.insert(case_key.clone(), t).is_none(),
            "Validation tasks must use distinct evaluation cases"
        );
    }
    Ok(tasks)
}

#[derive(Default, Serialize)]
struct Observed {
    origin: &'static str,
    tasks: usize,
    distinct_drafts: usize,
    selected: i64,
    stopped: i64,
    delivered: i64,
    pixel_matched_deliveries: i64,
    first_pixel_matched_deliveries: i64,
    published_exports: i64,
    tasks_with_multiple_published_exports: i64,
    non_monotonic_selections: i64,
    total_steps: usize,
    mean_steps: f64,
    edit_steps: usize,
    evidence_requests: usize,
    total_previews: i64,
}

fn hundredths(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn summarize_tasks<'a>(db: &Connection, tasks: impl Iterator<Item = &'a Task>) -> Result<Observed> {
    let mut result = Observed {
        origin: "server_ledger",
        ..Default::default()
    };
    let mut drafts = HashSet::new();
    let mut stmt = db.prepare(
        "WITH deliveries AS (
             SELECT r.rowid AS seq, r.pixel_matched AS matched
             FROM rsi_exports r JOIN export_files e ON e.id=r.export_id
             WHERE r.task_id=?1 AND e.published=1
         )
         SELECT count(*), coalesce(max(matched=1),0),
             coalesce((SELECT matched=1 FROM deliveries ORDER BY seq LIMIT 1),0),
             (SELECT count(*) FROM rsi_previews WHERE task=?1)
         FROM deliveries",
    )?;
    for t in tasks {
        result.tasks += 1;
        drafts.insert(&t.draft_id);
        result.selected += i64::from(t.status == "selected");
        result.stopped += i64::from(t.status == "stopped");
        result.non_monotonic_selections += i64::from(
            t.selected_revision
                .is_some_and(|sel| t.candidate_revisions.iter().copied().max() > Some(sel)),
        );
        result.total_steps += t.step;
        for decision in &t.decisions {
            match decision.input.action {
                Action::Revise => result.edit_steps += 1,
                Action::RequestEvidence => result.evidence_requests += 1,
                _ => {}
            }
        }
        let (exports, matched, first_matched, previews): (i64, i64, i64, i64) = stmt
            .query_row([&t.task_id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })?;
        result.delivered += i64::from(exports > 0);
        result.pixel_matched_deliveries += matched;
        result.first_pixel_matched_deliveries += first_matched;
        result.published_exports += exports;
        result.tasks_with_multiple_published_exports += i64::from(exports > 1);
        result.total_previews += previews;
    }
    result.distinct_drafts = drafts.len();
    if result.tasks > 0 {
        result.mean_steps = hundredths(result.total_steps as f64 / result.tasks as f64);
    }
    Ok(result)
}

impl Drafts {
    pub fn read_rsi_policy(&self, input: PolicyQuery) -> Result<Value> {
        let mut result = self.policy_and_reports(input.policy_id)?;
        if input.include_evidence_guide || input.evidence_guide_version.is_some() {
            let document = match input.evidence_guide_version.unwrap_or(EvidenceGuide::Photo) {
                EvidenceGuide::Original => include_str!("../../evidence-guide-v1.json"),
                EvidenceGuide::Photo => include_str!("../../evidence-guide-v2.json"),
            };
            result["evidence_guide"] = serde_json::from_str(document)?;
        }
        Ok(result)
    }

    fn policy_and_reports(&self, policy_id: Option<String>) -> Result<Value> {
        let db = self.connect()?;
        let Some(id) = policy_id else {
            let mut stmt = db.prepare(
                "SELECT p.id,json_extract(p.document,'$.parent_policy_id'),
                    (SELECT count(*) FROM rsi_validations WHERE policy=p.id),
                    json_extract(v.report,'$.observed.tasks'),json_extract(v.report,'$.observed.delivered'),
                    json_extract(v.report,'$.observed.pixel_matched_deliveries'),json_extract(v.report,'$.observed.mean_steps'),
                    json_type(v.report,'$.paired_comparison') IS 'object'
                 FROM rsi_policies p LEFT JOIN rsi_validations v ON v.rowid=(
                    SELECT rowid FROM rsi_validations WHERE policy=p.id ORDER BY rowid DESC LIMIT 1
                 ) ORDER BY p.rowid DESC LIMIT 50",
            )?;
            let mut rows = stmt.query([])?;
            let mut ids = Vec::new();
            let mut summaries = Vec::new();
            while let Some(row) = rows.next()? {
                let id: String = row.get(0)?;
                let latest = if let Some(tasks) = row.get::<_, Option<i64>>(3)? {
                    json!({"tasks":tasks, "delivered":row.get::<_, i64>(4)?,
                        "pixel_matched_deliveries":row.get::<_, i64>(5)?, "mean_steps":row.get::<_, f64>(6)?,
                        "has_paired_comparison":row.get::<_, bool>(7)?})
                } else {
                    Value::Null
                };
                summaries.push(
                    json!({"policy_id":id, "parent_policy_id":row.get::<_, Option<String>>(1)?,
                    "validation_count":row.get::<_, i64>(2)?,
                    "latest_summary":latest}),
                );
                ids.push(id);
            }
            return Ok(
                json!({"recent_policy_ids":ids,"seed_policy_id":"pilot-v1","policy_summaries":summaries}),
            );
        };
        let mut result = serde_json::to_value(load(&db, &id)?)?;
        let mut stmt = db.prepare(
            "SELECT report FROM rsi_validations WHERE policy=? ORDER BY rowid DESC LIMIT 20",
        )?;
        let reports = stmt
            .query_map([id], |r| r.get::<_, String>(0))?
            .map(|r| Ok(serde_json::from_str::<Value>(&r?)?))
            .collect::<Result<Vec<_>>>()?;
        result["recent_validations"] = json!(reports);
        Ok(result)
    }

    pub fn publish_rsi_policy(&self, input: Publish) -> Result<Value> {
        bounded(&input.policy_id, "policy_id", 80)?;
        ensure!(
            input
                .policy_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)),
            "Use an alphanumeric version ID with hyphen, underscore or dot"
        );
        distinct(&input.source_task_ids, 16)?;
        ensure!(
            !input.source_task_ids.is_empty(),
            "Cite at least one completed source task"
        );
        let rules = &input.rules;
        for text in [
            &rules.execution,
            &rules.review,
            &rules.selection,
            &rules.experiment,
        ] {
            bounded(text, "policy rule", 1600)?;
        }
        ensure!(
            (2..=16).contains(&rules.max_steps),
            "max_steps must be 2..16"
        );
        ensure!(
            rules
                .allowed_edit_tools
                .iter()
                .collect::<HashSet<_>>()
                .len()
                == rules.allowed_edit_tools.len(),
            "Duplicate edit tool"
        );
        let mut db = self.connect()?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let parent = load(&tx, &input.parent_policy_id)?;
        ensure!(
            parent.rules != input.rules,
            "Change a rule to publish a new version"
        );
        for id in &input.source_task_ids {
            let t = task(&tx, id)?;
            ensure!(
                t.status != "active"
                    && t.policy_id == parent.policy_id
                    && t.decisions.iter().any(|d| !d.input.review_ids.is_empty()),
                "Source tasks must be closed, cite evidence, and use the named parent policy"
            );
        }
        let policy = Policy {
            policy_id: input.policy_id,
            parent_policy_id: Some(input.parent_policy_id),
            source_task_ids: input.source_task_ids,
            rules: input.rules,
        };
        ensure!(
            tx.execute(
                "INSERT INTO rsi_policies(id,document) VALUES(?,?) ON CONFLICT(id) DO NOTHING",
                params![policy.policy_id, serde_json::to_string(&policy)?]
            )? == 1,
            "Policy version already exists and is immutable"
        );
        tx.commit()?;
        Ok(serde_json::to_value(policy)?)
    }

    pub fn validate_rsi_policy(&self, input: Validate) -> Result<Value> {
        distinct(&input.task_ids, 16)?;
        ensure!(
            !input.task_ids.is_empty(),
            "Cite at least one validation task"
        );
        bounded(&input.conclusion, "conclusion", 3000)?;
        let mut db = self.connect()?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut version = load(&tx, &input.policy_id)?;
        let parent_policy_id = version.parent_policy_id.clone();
        // Keep development drafts and copies of their starting cases out of both arms.
        let mut source_drafts = HashSet::new();
        let mut source_cases = HashSet::new();
        loop {
            for id in version.source_task_ids {
                let t = task(&tx, &id)?;
                source_drafts.insert(t.draft_id);
                if !t.case_fingerprint.is_empty() {
                    source_cases.insert(t.case_fingerprint);
                }
            }
            let Some(parent) = version.parent_policy_id else {
                break;
            };
            version = load(&tx, &parent)?;
        }
        let tasks = held_out_tasks(
            &tx,
            &input.task_ids,
            &input.policy_id,
            &source_drafts,
            &source_cases,
        )?;
        let mut report = json!({"origin":"host_report","task_ids":input.task_ids,"conclusion":input.conclusion,
            "observed":summarize_tasks(&tx, tasks.values())?});
        if !input.baseline_task_ids.is_empty() {
            let parent = parent_policy_id.context("Paired validation requires a parent policy")?;
            distinct(&input.baseline_task_ids, 16)?;
            let baseline = held_out_tasks(
                &tx,
                &input.baseline_task_ids,
                &parent,
                &source_drafts,
                &source_cases,
            )?;
            let pairs: Vec<_> = tasks
                .iter()
                .filter_map(|(case, candidate)| baseline.get(case).map(|base| (base, candidate)))
                .collect();
            ensure!(
                !pairs.is_empty(),
                "Baseline and candidate tasks must share at least one held-out case for paired comparison"
            );
            let isolated = pairs
                .iter()
                .filter(|(base, cand)| base.draft_id != cand.draft_id)
                .count();
            let base = summarize_tasks(&tx, pairs.iter().map(|&(base, _)| base))?;
            let cand = summarize_tasks(&tx, pairs.iter().map(|&(_, cand)| cand))?;
            report["paired_comparison"] = json!({"origin":"server_ledger","parent_policy_id":parent,
            "baseline_task_ids":input.baseline_task_ids,"pairing_key":"case_fingerprint","paired_case_count":pairs.len(),
            "isolated_draft_pairs":isolated,"shared_draft_pairs":pairs.len()-isolated,
            "baseline":base,"candidate":cand,"delta":{
                "selected":cand.selected-base.selected, "delivered":cand.delivered-base.delivered,
                "pixel_matched_deliveries":cand.pixel_matched_deliveries-base.pixel_matched_deliveries,
                "first_pixel_matched_deliveries":cand.first_pixel_matched_deliveries-base.first_pixel_matched_deliveries,
                "published_exports":cand.published_exports-base.published_exports,
                "tasks_with_multiple_published_exports":cand.tasks_with_multiple_published_exports-base.tasks_with_multiple_published_exports,
                "mean_steps":hundredths(cand.mean_steps-base.mean_steps),
                "non_monotonic_selections":cand.non_monotonic_selections-base.non_monotonic_selections
            }});
        }
        tx.execute(
            "INSERT OR IGNORE INTO rsi_validations(policy,report) VALUES(?,?)",
            params![input.policy_id, report.to_string()],
        )?;
        tx.commit()?;
        Ok(report)
    }
}
