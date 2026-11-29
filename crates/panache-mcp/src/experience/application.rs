//! Optional host declarations, separate from rule evidence and ranking.
use anyhow::Result;
use rusqlite::{Transaction, params};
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

pub(super) fn initialize(db: &Transaction<'_>) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS experience_application_reports(
            export_id TEXT PRIMARY KEY,
            ignored_count INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS experience_applications(
            seq INTEGER PRIMARY KEY,
            export_id TEXT NOT NULL REFERENCES experience_application_reports(export_id),
            rule_id TEXT NOT NULL REFERENCES experience_rules(id),
            UNIQUE(export_id,rule_id)
        );
        CREATE INDEX IF NOT EXISTS experience_applications_by_rule
            ON experience_applications(rule_id,seq,export_id);",
    )?;
    // Preserve reports made by earlier builds of this draft, including explicit empty reports.
    if db.column_exists(None, c"experience_application_reports", c"rule_ids")? {
        db.execute_batch(
            "INSERT INTO experience_applications(export_id,rule_id)
             SELECT DISTINCT r.export_id, j.value
             FROM experience_application_reports r, json_each(r.rule_ids) j
             ORDER BY r.rowid, j.key;
             ALTER TABLE experience_application_reports DROP COLUMN rule_ids;",
        )?;
    }
    Ok(())
}

#[derive(Serialize)]
pub(super) struct Applications {
    basis: &'static str,
    reported_exports: i64,
    items: Vec<Application>,
    next_after: Option<i64>,
}

#[derive(Serialize)]
struct Application {
    seq: i64,
    export_id: String,
    draft_id: String,
    revision: u32,
}

pub(super) fn read(
    db: &Transaction<'_>,
    rule_id: &str,
    after: Option<u64>,
) -> Result<Applications> {
    // Count and page on the same SQLite snapshot as the rule and its evidence.
    let reported_exports = db.query_row(
        "SELECT count(*) FROM experience_applications a
         CROSS JOIN export_files e ON e.id=a.export_id
         WHERE a.rule_id=? AND e.published=1",
        [rule_id],
        |row| row.get(0),
    )?;
    let mut stmt = db.prepare(
        "SELECT a.seq,a.export_id,e.draft,e.revision FROM experience_applications a
         CROSS JOIN export_files e ON e.id=a.export_id
         WHERE a.rule_id=? AND a.seq<? AND e.published=1 ORDER BY a.seq DESC LIMIT 21",
    )?;
    let mut items = stmt
        .query_map(
            params![
                rule_id,
                after.map(i64::try_from).transpose()?.unwrap_or(i64::MAX)
            ],
            |row| {
                Ok(Application {
                    seq: row.get(0)?,
                    export_id: row.get(1)?,
                    draft_id: row.get(2)?,
                    revision: row.get(3)?,
                })
            },
        )?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let more = items.len() > 20;
    items.truncate(20);
    Ok(Applications {
        basis: "host_report",
        reported_exports,
        next_after: if more {
            items.last().map(|item| item.seq)
        } else {
            None
        },
        items,
    })
}

/// Call during publication. A malformed or stale declaration cannot prevent the file delivery.
pub(crate) fn record(db: &Transaction<'_>, export_id: &str, ids: &[String]) -> Result<Report> {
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
                "INSERT INTO experience_application_reports(export_id,ignored_count)
                 VALUES(?,?)",
                params![export_id, u32::try_from(report.ignored_count)?],
            )?;
            let mut insert =
                db.prepare("INSERT INTO experience_applications(export_id,rule_id) VALUES(?,?)")?;
            for id in &report.applied_experience_ids {
                insert.execute(params![export_id, id])?;
            }
            report.recorded = true;
        }
    }
    Ok(report)
}
