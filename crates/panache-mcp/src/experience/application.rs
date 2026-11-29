//! Optional host declarations, separate from rule evidence and ranking.
use anyhow::Result;
use rusqlite::{Connection, params};
use serde::Serialize;
use std::collections::BTreeSet;

const MAX_IDS: usize = 16;

#[derive(Serialize)]
pub(crate) struct Report {
    basis: &'static str,
    recorded: bool,
    applied_experience_ids: Vec<String>,
    ignored_count: usize,
}

pub(super) fn initialize(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS experience_application_reports(
        export_id TEXT PRIMARY KEY,
        rule_ids TEXT NOT NULL,
        ignored_count INTEGER NOT NULL
    );",
    )?;
    Ok(())
}

/// Call during publication. A malformed or stale declaration cannot prevent the file delivery.
pub(crate) fn record(db: &Connection, export_id: &str, ids: &[String]) -> Result<Report> {
    let mut report = Report {
        basis: "host_report",
        recorded: false,
        applied_experience_ids: Vec::new(),
        ignored_count: ids.len(),
    };
    if ids.len() <= MAX_IDS {
        let mut seen = BTreeSet::new();
        let mut exists = db.prepare(
            "SELECT EXISTS(SELECT 1 FROM experience_rules WHERE id=? AND status='active')",
        )?;
        for id in ids {
            if uuid::Uuid::parse_str(id).is_ok()
                && seen.insert(id)
                && exists.query_row([id], |row| row.get::<_, bool>(0))?
            {
                report.applied_experience_ids.push(id.clone());
            }
        }
        report.ignored_count -= report.applied_experience_ids.len();
        if ids.is_empty() || !report.applied_experience_ids.is_empty() {
            db.execute(
                "INSERT INTO experience_application_reports(export_id,rule_ids,ignored_count)
                 VALUES(?,?,?)",
                params![
                    export_id,
                    serde_json::to_string(&report.applied_experience_ids)?,
                    u32::try_from(report.ignored_count)?
                ],
            )?;
            report.recorded = true;
        }
    }
    Ok(report)
}
