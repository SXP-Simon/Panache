use anyhow::{Context as _, Result, ensure};
use rquickjs::{CatchResultExt, Context, Runtime};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    env,
    fs::File,
    io::{Read, Write},
    path::PathBuf,
    time::{Duration, Instant},
};

const CATALOG_ENV: &str = "PANACHE_MCP_TEX_PACKAGE_FILE";
const MAX_CATALOG_BYTES: usize = 256 * 1024;
const MAX_SNAPSHOT_BYTES: usize = 512 * 1024;
const WORKER_VERSION: &str =
    "Use the matching Markdown worker or rebuild it with python scripts/build-text-worker.py";

#[derive(Deserialize, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum TexPackageChoice {
    /// A built-in package ID such as panache.ee-signals.
    BuiltIn(#[schemars(length(min = 1, max = 64))] String),
    /// A custom ID from the user-configured PANACHE_MCP_TEX_PACKAGE_FILE.
    Custom(CustomTexPackage),
}

#[derive(Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CustomTexPackage {
    #[schemars(length(min = 1, max = 64))]
    custom: String,
}

#[derive(Default, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct ListTexPackages {
    /// Filter by topic words (all must match, such as "laplace transform"), part of an ID, one TeX command (such as cearrow), or an environment (such as tikzcd). A command hit returns only command matches. Use the returned command spelling and example.
    #[schemars(length(max = 64))]
    query: String,
    /// Set true only when the user asks to use their configured custom packages. With a command query, returns its argument syntax as well as package IDs.
    include_custom: bool,
}

#[derive(Deserialize)]
struct WorkerReply {
    result: Option<String>,
    message: Option<String>,
    catalog: Option<Value>,
    packages: Option<Vec<Value>>,
    #[serde(default)]
    warnings: Vec<String>,
    #[serde(default)]
    warning_count: usize,
    #[serde(default)]
    saved_packages_validated: bool,
}

pub struct PreparedDraft {
    pub text: String,
    pub packages: Vec<Value>,
    pub warnings: Vec<String>,
    pub warning_count: usize,
}

impl PreparedDraft {
    pub fn snapshot(&self) -> Result<Option<String>> {
        if self.packages.is_empty() {
            return Ok(None);
        }
        let json = serde_json::to_string(&self.packages)?;
        ensure!(
            json.len() <= MAX_SNAPSHOT_BYTES,
            "TeX package snapshot exceeds 512 KiB"
        );
        Ok(Some(json))
    }
}

pub fn package_ids(packages: &[Value]) -> Vec<&str> {
    packages.iter().filter_map(|p| p["id"].as_str()).collect()
}

pub fn list_packages(worker: &str, input: &ListTexPackages) -> Result<Value> {
    ensure!(input.query.len() <= 64, "TeX query exceeds 64 bytes");
    let catalog = input.include_custom.then(read_catalog).transpose()?;
    invoke(
        worker,
        "",
        json!({
            "mcpTex": {"action":"list", "query":input.query.trim(), "catalog":catalog}
        }),
    )?
    .catalog
    .context(WORKER_VERSION)
}

pub fn prepare_new(
    worker: &str,
    source: &str,
    choices: Option<&[TexPackageChoice]>,
) -> Result<PreparedDraft> {
    if let Some(choices) = choices {
        ensure!(choices.len() <= 32, "Select at most 32 TeX packages");
        for choice in choices {
            let id = match choice {
                TexPackageChoice::BuiltIn(id) => id,
                TexPackageChoice::Custom(p) => &p.custom,
            };
            ensure!(
                !id.is_empty() && id.len() <= 64,
                "Each TeX package ID must contain 1 to 64 bytes"
            );
        }
        if choices.is_empty() {
            return Ok(PreparedDraft {
                text: prepare(worker, source, &[])?,
                packages: Vec::new(),
                warnings: Vec::new(),
                warning_count: 0,
            });
        }
    }
    let uses_custom = choices.is_some_and(|items| {
        items
            .iter()
            .any(|c| matches!(c, TexPackageChoice::Custom(_)))
    });
    let catalog = uses_custom.then(read_catalog).transpose()?;
    let result = invoke(
        worker,
        source,
        json!({
            "mcpTex": {"action":"prepare", "choices":choices, "catalog":catalog}
        }),
    )?;
    Ok(PreparedDraft {
        packages: result.packages.context(WORKER_VERSION)?,
        text: result.result.context("Markdown conversion failed")?,
        warnings: result.warnings,
        warning_count: result.warning_count,
    })
}

fn read_catalog() -> Result<String> {
    let path = env::var_os(CATALOG_ENV).map(PathBuf::from).context(
        "No custom TeX package file is configured. Use built-in packages or standard TeX; ask the user to set PANACHE_MCP_TEX_PACKAGE_FILE in the MCP client only if they need their own packages",
    )?;
    ensure!(
        path.is_absolute() && path.metadata().is_ok_and(|meta| meta.is_file()),
        "PANACHE_MCP_TEX_PACKAGE_FILE must be an absolute path to a regular JSON file"
    );
    let mut source = String::new();
    File::open(path)
        .context("Open PANACHE_MCP_TEX_PACKAGE_FILE")?
        .take(MAX_CATALOG_BYTES as u64 + 1)
        .read_to_string(&mut source)
        .context("Read PANACHE_MCP_TEX_PACKAGE_FILE as UTF-8")?;
    ensure!(
        source.len() <= MAX_CATALOG_BYTES,
        "PANACHE_MCP_TEX_PACKAGE_FILE exceeds 256 KiB"
    );
    Ok(source)
}

pub fn prepare(worker: &str, source: &str, packages: &[Value]) -> Result<String> {
    let mut fields = json!({"packages": packages});
    if !packages.is_empty() {
        fields["mcpTex"] = json!({"action":"prepare_saved"});
    }
    let reply = invoke(worker, source, fields)?;
    ensure!(
        packages.is_empty() || reply.saved_packages_validated,
        WORKER_VERSION
    );
    reply.result.context("Markdown conversion failed")
}

/// Run the same Worker as the workbench in a JS runtime without file or network APIs.
fn invoke(worker: &str, source: &str, fields: Value) -> Result<WorkerReply> {
    // A fraction nested inside a cases row needs more JS stack than a plain
    // formula. Reserve native headroom independently of the caller's stack.
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .name("markdown-worker".into())
            .stack_size(8 * 1024 * 1024)
            .spawn_scoped(scope, || invoke_on_worker_stack(worker, source, fields))?
            .join()
            .map_err(|_| anyhow::anyhow!("Markdown worker thread panicked"))?
    })
}

fn invoke_on_worker_stack(worker: &str, source: &str, fields: Value) -> Result<WorkerReply> {
    let runtime = Runtime::new()?;
    runtime.set_memory_limit(128 * 1024 * 1024);
    runtime.set_max_stack_size(2 * 1024 * 1024);
    let deadline = Instant::now() + Duration::from_secs(30);
    runtime.set_interrupt_handler(Some(Box::new(move || Instant::now() >= deadline)));
    let context = Context::full(&runtime)?;
    let response: String = context
        .with(|ctx| {
            let run = || -> rquickjs::Result<String> {
                ctx.eval::<(), _>("globalThis.self = globalThis; globalThis.postMessage = m => { globalThis.reply = m; };")?;
                ctx.eval::<(), _>(worker)?;
                ctx.globals().set("markdownSource", source)?;
                ctx.globals().set("fieldsJson", fields.to_string())?;
                ctx.eval(r#"
                    onmessage({data: {text: markdownSource, tableMode: 'latex', ...JSON.parse(fieldsJson)}});
                    JSON.stringify(reply)
                "#)
            };
            run().catch(&ctx).map_err(|e| anyhow::anyhow!("{e}"))
        })
        .context("Markdown worker failed")?;
    let reply: WorkerReply =
        serde_json::from_str(&response).context("Read Markdown worker reply")?;
    if env::var("PANACHE_TRACE_TEXT").as_deref() == Ok("1") && reply.catalog.is_none() {
        let record = json!({"event":"text_preparation","source":source,"prepared":reply.result,"error":reply.message});
        let _ = writeln!(std::io::stderr().lock(), "{record}");
    }
    if let Some(message) = reply.message {
        anyhow::bail!("{message}");
    }
    Ok(reply)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mock_worker_receives_packages() {
        let worker = r#"globalThis.onmessage = event => postMessage({
            result: JSON.stringify(event.data.packages),
            saved_packages_validated: event.data.mcpTex?.action === 'prepare_saved'
        });"#;
        let packages = vec![json!({"id":"example"}), json!({"id":"another"})];
        assert_eq!(
            prepare(worker, "text", &packages).unwrap(),
            serde_json::to_string(&packages).unwrap()
        );
        assert_eq!(prepare(worker, "text", &[]).unwrap(), "[]");
        assert!(prepare_new(worker, "text", None).is_err());
    }

    #[test]
    fn compiled_worker_prepares_both_integral_cases_on_the_mcp_stack() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../app/web/prepare-text-worker.js");
        if !path.exists() {
            return;
        }
        let worker = std::fs::read_to_string(path).unwrap();
        let source = include_str!("../../../app/test/fixtures/pasted_integration.md");
        let draft = prepare_new(&worker, source, None).unwrap();
        assert_eq!(draft.text.matches("⟦ cases:").count(), 2);
        assert!(!draft.text.contains('\\'));
    }

    #[test]
    fn worker_expands_macros_and_conditional_reaction_arrows() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../app/web/prepare-text-worker.js");
        if !path.exists() {
            return;
        }
        let worker = std::fs::read_to_string(path).expect("read generated worker");
        let packages = [json!({
            "id": "example", "name": "Example",
            "macros": [{"command": "expect", "args": 1, "template": "E(#1)"}],
            "capabilities": ["mhchem-reaction-arrows"],
            "drawings": [{"command": "cearrow", "args": 3, "primitive": "arrow",
                          "arrowKind": "#1", "aboveTemplate": "#2", "belowTemplate": "#3"}]
        })];
        let source = r"$\expect{X}$ $\ce{H2 ->[\Delta] H}$";
        assert_eq!(
            prepare(&worker, source, &packages).unwrap(),
            "E(X) H₂⟦ arrow: -> ; above=Δ ⟧H"
        );
        assert_eq!(prepare(&worker, source, &[]).unwrap(), source);
    }
}
