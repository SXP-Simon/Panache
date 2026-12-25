//! 供 Agent（如 Hermes）连接的最小 Streamable HTTP MCP 端点（`POST /mcp`）。
//!
//! 只暴露 AI 撰写相关工具：列出 AI 服务商、拉取模型、按 Panache 书写约定生成正文。
//! 认证与来源校验由 `access::boundary` 统一处理（与 `/api/*` 相同）。
use crate::Server;
use axum::{
    Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::{Value, json};

/// MCP 协议版本（客户端请求的版本若在支持列表内则原样回显）。
const SUPPORTED_PROTOCOLS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

fn tools() -> Value {
    json!([
        {
            "name": "panache_ai_generate_text",
            "title": "Panache AI 撰写正文",
            "description": "按 Panache 手写排版工具的正文/公式约定，把写作要求写成可直接粘贴进 Panache 编辑器“书写内容”的正文（支持 $...$ LaTeX 公式、--- 分页、>>> 右对齐、circuitikz 电路/流程图、Markdown 表格、\\ce 化学式等）。只返回正文，不含解释。适用于让 Panache 渲染手写页前先生成或改写文字。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "instruction": {"type": "string", "description": "写作要求，例如“写一段 120 字关于勾股定理的证明说明，包含一个公式”。"},
                    "provider": {"type": "string", "description": "AI 服务商 id（deepseek / openai / compat）。省略时使用第一个已配置的服务商。"},
                    "model": {"type": "string", "description": "模型名，例如 deepseek-chat。省略时使用服务商默认模型。"},
                    "context": {"type": "string", "description": "可选：当前已有正文，作为风格与内容的参考（最多约 6000 字）。"},
                    "chinese": {"type": "boolean", "description": "是否用中文书写规则与中文输出提示，默认 true。"}
                },
                "required": ["instruction"]
            }
        },
        {
            "name": "panache_ai_list_providers",
            "title": "列出 Panache AI 服务商",
            "description": "列出 Panache 服务端已配置（由环境变量提供密钥）的 AI 服务商及其默认模型。",
            "inputSchema": {"type": "object", "properties": {}}
        },
        {
            "name": "panache_ai_list_models",
            "title": "列出 Panache AI 服务商的可用模型",
            "description": "向指定的 AI 服务商拉取可用模型列表（GET {base}/models）。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "provider": {"type": "string", "description": "AI 服务商 id（deepseek / openai / compat）。"}
                }
            }
        }
    ])
}

fn text_result(text: impl Into<String>, structured: Option<Value>, is_error: bool) -> Value {
    let mut result = json!({
        "content": [{"type": "text", "text": text.into()}],
        "isError": is_error,
    });
    if let Some(s) = structured {
        result["structuredContent"] = s;
    }
    result
}

async fn call_tool(s: &Server, params: &Value) -> Value {
    let name = params["name"].as_str().unwrap_or("");
    let args = &params["arguments"];
    match name {
        "panache_ai_list_providers" => {
            let providers = s.0.config.ai.providers();
            let text = providers
                .iter()
                .map(|p| {
                    format!(
                        "{}（{}）{} — {}（密钥环境变量：{}）",
                        p.id,
                        p.name,
                        if p.configured { "" } else { "未配置" },
                        p.base_url,
                        p.env_api_key
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            let text = if text.is_empty() {
                "没有可用的 AI 服务商".to_string()
            } else {
                text
            };
            text_result(text, Some(json!({"providers": providers})), false)
        }
        "panache_ai_list_models" => {
            let provider = args["provider"].as_str();
            match s.0.config.ai.list_models(provider).await {
                Ok(models) => {
                    let text = models.join("\n");
                    text_result(text, Some(json!({"models": models})), false)
                }
                Err(e) => text_result(e.message, Some(json!({"error_code": e.code})), true),
            }
        }
        "panache_ai_generate_text" => {
            let instruction = args["instruction"].as_str().unwrap_or("");
            let provider = args["provider"].as_str();
            let model = args["model"].as_str();
            let context = args["context"].as_str();
            let chinese = args["chinese"].as_bool().unwrap_or(true);
            match s
                .0
                .config
                .ai
                .generate_text(provider, model, instruction, context, chinese)
                .await
            {
                Ok(out) => text_result(
                    out.text.clone(),
                    Some(json!({"provider": out.provider, "model": out.model, "text": out.text})),
                    false,
                ),
                Err(e) => text_result(e.message, Some(json!({"error_code": e.code})), true),
            }
        }
        other => text_result(format!("未知工具：{other}"), None, true),
    }
}

async fn handle(s: &Server, body: &Value) -> Option<Value> {
    let id = body.get("id").cloned();
    let method = body["method"].as_str().unwrap_or("");
    let params = body.get("params").cloned().unwrap_or(Value::Null);

    // 通知没有 id，不需要响应。
    if method.starts_with("notifications/") {
        return None;
    }
    let id = id?;
    let reply = |result: Value| json!({"jsonrpc": "2.0", "id": id, "result": result});
    let error = |code: i64, message: &str| json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}});
    match method {
        "initialize" => {
            let requested = params["protocolVersion"].as_str().unwrap_or("2025-03-26");
            let version = if SUPPORTED_PROTOCOLS.contains(&requested) {
                requested
            } else {
                "2025-03-26"
            };
            Some(reply(json!({
                "protocolVersion": version,
                "capabilities": {"tools": {"listChanged": false}},
                "serverInfo": {"name": "panache-ai", "version": s.0.config.version},
                "instructions": "Panache 手写排版工具的 AI 撰写服务。调用 panache_ai_generate_text 按 Panache 正文/公式约定生成可粘贴的正文；如需了解可用模型，先用 panache_ai_list_providers / panache_ai_list_models。",
            })))
        }
        "ping" => Some(reply(json!({}))),
        "tools/list" => Some(reply(json!({"tools": tools()}))),
        "tools/call" => Some(reply(call_tool(s, &params).await)),
        "resources/list" => Some(reply(json!({"resources": []}))),
        "prompts/list" => Some(reply(json!({"prompts": []}))),
        _ => Some(error(-32601, &format!("Method not found: {method}"))),
    }
}

pub(crate) async fn endpoint(State(s): State<Server>, Json(body): Json<Value>) -> Response {
    if let Some(batch) = body.as_array() {
        let mut replies = Vec::new();
        for item in batch {
            if let Some(reply) = handle(&s, item).await {
                replies.push(reply);
            }
        }
        if replies.is_empty() {
            return StatusCode::ACCEPTED.into_response();
        }
        return Json(Value::Array(replies)).into_response();
    }
    match handle(&s, &body).await {
        Some(reply) => Json(reply).into_response(),
        None => StatusCode::ACCEPTED.into_response(),
    }
}
