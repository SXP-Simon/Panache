use anyhow::{Context as _, Result};
use rquickjs::{CatchResultExt, Context, Runtime};
use std::time::{Duration, Instant};

/// 2026-11-22：在无文件和网络 API 的 JS 上下文执行与工作台相同的文本整理 Worker。
pub fn prepare(worker: &str, source: &str) -> Result<String> {
    prepare_with_packages(worker, source, None)
}

pub fn prepare_with_packages(
    worker: &str,
    source: &str,
    packages_json: Option<&str>,
) -> Result<String> {
    let runtime = Runtime::new()?;
    runtime.set_memory_limit(128 * 1024 * 1024);
    runtime.set_max_stack_size(1024 * 1024);
    let deadline = Instant::now() + Duration::from_secs(30);
    runtime.set_interrupt_handler(Some(Box::new(move || Instant::now() >= deadline)));
    let context = Context::full(&runtime)?;
    context.with(|ctx| {
        let run = || -> rquickjs::Result<String> {
            ctx.eval::<(), _>("globalThis.self = globalThis; globalThis.postMessage = m => { globalThis.reply = m; };")?;
            ctx.eval::<(), _>(worker)?;
            ctx.globals().set("markdownSource", source)?;
            ctx.globals().set("packagesJson", packages_json.unwrap_or("[]"))?;
            ctx.eval(r#"
                const packages = JSON.parse(packagesJson);
                if (!Array.isArray(packages)) throw Error('Expected a package array');
                onmessage({data: {text: markdownSource, tableMode: 'latex', packages}});
                if (typeof reply?.result !== 'string') throw Error('Markdown conversion failed');
                reply.result
            "#)
        };
        run().catch(&ctx).map_err(|e| anyhow::anyhow!("{e}"))
    }).context("Markdown worker failed")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mock_worker_receives_packages_and_rejects_invalid_json() {
        let worker = r#"globalThis.onmessage = event => postMessage({result: JSON.stringify(event.data.packages)});"#;
        let packages = r#"[{"id":"example"},{"id":"another"}]"#;
        assert_eq!(
            prepare_with_packages(worker, "text", Some(packages)).unwrap(),
            packages
        );
        assert_eq!(prepare(worker, "text").unwrap(), "[]");
        assert!(prepare_with_packages(worker, "text", Some("{")).is_err());
        assert!(prepare_with_packages(worker, "text", Some("{}")).is_err());
    }

    #[test]
    fn worker_expands_macros_and_conditional_reaction_arrows() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../app/web/prepare-text-worker.js");
        if !path.exists() {
            return;
        }
        let worker = std::fs::read_to_string(path).expect("read generated worker");
        let packages = serde_json::json!([{
            "id": "example", "name": "Example",
            "macros": [{"command": "expect", "args": 1, "template": "E(#1)"}],
            "capabilities": ["mhchem-reaction-arrows"],
            "drawings": [{"command": "cearrow", "args": 3, "primitive": "arrow",
                          "arrowKind": "#1", "aboveTemplate": "#2", "belowTemplate": "#3"}]
        }]);
        let source = r"$\expect{X}$ $\ce{H2 ->[\Delta] H}$";
        let prepared = prepare_with_packages(&worker, source, Some(&packages.to_string())).unwrap();
        assert_eq!(prepared, "E(X) H₂⟦ arrow: -> ; above=Δ ⟧H");
        assert_eq!(prepare(&worker, source).unwrap(), source);
    }
}
