//! Reusable named settings. A draft always gets its own snapshot at apply time.
use crate::{
    controls::{self, Changes},
    drafts::Drafts,
    storage::Storage,
};
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};
use uuid::Uuid;

const MAX_BYTES: usize = 640 * 1024;
const KEYS: &[&str] = &[
    "font",
    "ink",
    "hand_samples",
    "font_size",
    "line_spacing",
    "word_spacing",
    "font_size_sigma",
    "word_spacing_sigma",
    "line_spacing_sigma",
    "perturb_x_sigma",
    "perturb_y_sigma",
    "perturb_theta_sigma",
    "ink_depth_sigma",
    "ink_thickness",
    "ink_opacity",
    "ink_softness",
    "writing_rhythm",
    "optical_spacing",
    "math_pen_dynamics",
];

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Reference {
    id: String,
    revision: u32,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Manage {
    operation: Operation,
}

#[derive(Deserialize, JsonSchema)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Operation {
    List {
        #[serde(default)]
        offset: u32,
    },
    Get {
        id: String,
    },
    Create {
        name: String,
        changes: Changes,
    },
    /// Patch named controls. A null clears a key. Omitted controls are retained.
    Update {
        profile: Reference,
        name: Option<String>,
        #[serde(default)]
        changes: Changes,
    },
    Delete {
        profile: Reference,
    },
    Import {
        path: PathBuf,
    },
    Export {
        profile: Reference,
        path: PathBuf,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Portable {
    version: u8,
    name: String,
    changes: Changes,
}

fn path_check(path: &Path) -> Result<()> {
    ensure!(
        path.is_absolute()
            && path
                .file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|s| s.ends_with(".panache-profile.json") && !s.contains(':')),
        "Use an absolute .panache-profile.json path"
    );
    Ok(())
}

impl Portable {
    fn read(path: &Path) -> Result<Self> {
        path_check(path)?;
        let m = fs::metadata(path)?;
        ensure!(
            m.is_file() && m.len() <= MAX_BYTES as u64,
            "Profile must be a regular file up to 640 KiB"
        );
        let mut bytes = Vec::new();
        fs::File::open(path)?
            .take(MAX_BYTES as u64 + 1)
            .read_to_end(&mut bytes)?;
        ensure!(bytes.len() <= MAX_BYTES, "Profile exceeds 640 KiB");
        serde_json::from_slice(&bytes).map_err(|_| anyhow::anyhow!("Invalid profile format"))
    }

    fn validate(&self, fonts: &[String]) -> Result<()> {
        ensure!(
            self.version == 1
                && self.name.trim() == self.name
                && (1..=48).contains(&self.name.chars().count())
                && !self.name.chars().any(char::is_control),
            "Expected version 1 and a trimmed name of 1..48 characters"
        );
        ensure!(
            !self.changes.is_empty()
                && self
                    .changes
                    .iter()
                    .all(|(k, v)| KEYS.contains(&k.as_str()) && !v.is_null()),
            "Use nonempty handwriting controls only: {}",
            KEYS.join(", ")
        );
        ensure!(
            serde_json::to_vec(self)?.len() <= MAX_BYTES,
            "Profile exceeds 640 KiB"
        );
        controls::merge(&Changes::new(), &self.changes, fonts)?;
        Ok(())
    }

    fn receipt(&self, reference: &Reference) -> Value {
        json!({"profile":reference,"name":self.name,"changes":controls::summary(&self.changes)})
    }
}

fn find(db: &Connection, id: &str) -> Result<(Reference, Portable)> {
    let (revision, name, raw): (u32, String, String) = db
        .query_row(
            "SELECT revision,name,controls FROM handwriting_profiles WHERE id=?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?
        .context("Unknown handwriting profile")?;
    Ok((
        Reference {
            id: id.to_owned(),
            revision,
        },
        Portable {
            version: 1,
            name,
            changes: serde_json::from_str(&raw)?,
        },
    ))
}

impl Reference {
    fn current(&self, db: &Connection) -> Result<Portable> {
        let (reference, p) = find(db, &self.id)?;
        ensure!(
            reference.revision == self.revision,
            "Profile changed. Read the current revision before retrying."
        );
        Ok(p)
    }
    pub(crate) fn load(&self, drafts: &Drafts) -> Result<Changes> {
        Ok(self.current(&drafts.connect()?)?.changes)
    }
}

impl Manage {
    pub(crate) fn run(self, drafts: &Drafts, storage: &Storage, fonts: &[String]) -> Result<Value> {
        let mut db = drafts.connect()?;
        let action = match self.operation {
            Operation::List { offset } => {
                let mut stmt=db.prepare("SELECT id,revision,name FROM handwriting_profiles ORDER BY name LIMIT 51 OFFSET ?1")?;
                let mut rows = stmt
                    .query_map([offset], |r| {
                        Ok(json!({
                            "profile":{"id":r.get::<_,String>(0)?,"revision":r.get::<_,u32>(1)?},
                            "name":r.get::<_,String>(2)?
                        }))
                    })?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                let next = (rows.len() > 50).then(|| offset.saturating_add(50));
                rows.truncate(50);
                return Ok(json!({"profiles":rows,"next_offset":next}));
            }
            Operation::Get { id } => {
                let (reference, p) = find(&db, &id)?;
                return Ok(p.receipt(&reference));
            }
            Operation::Delete { profile } => {
                ensure!(
                    db.execute(
                        "DELETE FROM handwriting_profiles WHERE id=?1 AND revision=?2",
                        params![profile.id, profile.revision]
                    )? == 1,
                    "Unknown or changed profile"
                );
                return Ok(json!({"deleted":profile,"existing_drafts_unchanged":true}));
            }
            Operation::Export { profile, path } => {
                path_check(&path)?;
                let p = profile.current(&db)?;
                // Never stream private samples back to the model or overwrite a file.
                let mut tmp =
                    tempfile::NamedTempFile::new_in(path.parent().context("Choose a file")?)?;
                tmp.write_all(&serde_json::to_vec(&p)?)?;
                tmp.persist_noclobber(&path)
                    .context("Choose a new filename")?;
                return Ok(
                    json!({"profile":profile,"path":path,"includes_samples":p.changes.contains_key("hand_samples")}),
                );
            }
            Operation::Create { name, changes } => (
                None,
                Portable {
                    version: 1,
                    name,
                    changes,
                },
            ),
            Operation::Import { path } => (None, Portable::read(&path)?),
            Operation::Update {
                profile,
                name,
                changes,
            } => {
                ensure!(name.is_some() || !changes.is_empty(), "No fields to update");
                let mut p = profile.current(&db)?;
                if let Some(n) = name {
                    p.name = n;
                }
                for (key, value) in changes {
                    ensure!(
                        KEYS.contains(&key.as_str()),
                        "Unsupported handwriting control"
                    );
                    if value.is_null() {
                        p.changes.remove(&key);
                    } else {
                        p.changes.insert(key, value);
                    }
                }
                (Some(profile), p)
            }
        };
        let (prior, p) = action;
        p.validate(fonts)?;
        let raw = serde_json::to_string(&p.changes)?;
        let _guard = storage.import(raw.len() + p.name.len())?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut reference = prior.unwrap_or_else(|| Reference {
            id: Uuid::new_v4().to_string(),
            revision: 0,
        });
        ensure!(
            !tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM handwriting_profiles WHERE name=?1 AND id!=?2)",
                params![p.name, reference.id],
                |r| r.get::<_, bool>(0)
            )?,
            "A profile with this name already exists"
        );
        if reference.revision == 0 {
            tx.execute(
                "INSERT INTO handwriting_profiles(id,revision,name,controls) VALUES(?1,1,?2,?3)",
                params![reference.id, p.name, raw],
            )?;
        } else {
            ensure!(tx.execute("UPDATE handwriting_profiles SET revision=revision+1,name=?3,controls=?4 WHERE id=?1 AND revision=?2",params![reference.id,reference.revision,p.name,raw])?==1,"Profile changed during update");
        }
        reference.revision += 1;
        tx.commit()?;
        Ok(p.receipt(&reference))
    }
}
