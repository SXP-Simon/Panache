//! AI 文本撰写辅助的 HTTP 接口（`/api/ai/*`）。
//!
//! API Key 可以由容器环境变量提供，也可以在应用设置界面写入服务端本地配置文件；
//! 响应里只返回是否已配置、来源与掩码后的末四位。
use crate::Server;
use axum::{
    Json,
    extract::{Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use panache_ai::AiError;
use serde::Deserialize;
use serde_json::json;

pub(crate) struct AiApiError(AiError);

impl From<AiError> for AiApiError {
    fn from(e: AiError) -> Self {
        Self(e)
    }
}

impl IntoResponse for AiApiError {
    fn into_response(self) -> Response {
        let status = match self.0.code.as_str() {
            "ai_not_configured" | "ai_no_model" => StatusCode::SERVICE_UNAVAILABLE,
            "ai_config_unavailable" => StatusCode::NOT_IMPLEMENTED,
            "ai_config_write_failed" | "ai_config_unreadable" | "ai_config_invalid" => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
            "ai_timeout" => StatusCode::GATEWAY_TIMEOUT,
            "ai_unreachable" | "ai_bad_response" | "ai_empty_response" | "ai_no_models" => {
                StatusCode::BAD_GATEWAY
            }
            "ai_upstream_error" => match self.0.status {
                Some(429) => StatusCode::TOO_MANY_REQUESTS,
                _ => StatusCode::BAD_GATEWAY,
            },
            _ => StatusCode::BAD_REQUEST,
        };
        let body = json!({
            "status": "error",
            "error_code": self.0.code,
            "message": self.0.message,
        });
        (status, Json(body)).into_response()
    }
}

fn config_json(ai: &panache_ai::AiConfig) -> serde_json::Value {
    json!({
        "available": ai.any_configured(),
        "providers": ai.providers(),
        "timeout_seconds": ai.timeout().as_secs(),
        "local_config": ai.has_config_file(),
    })
}

pub(crate) async fn config(State(s): State<Server>) -> Json<serde_json::Value> {
    Json(config_json(&s.0.config.ai))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct KeyBody {
    provider: String,
    /// 新的 API Key；空串表示清除界面写入的本地密钥（有环境变量时回退到环境变量）。
    #[serde(default)]
    api_key: String,
}

pub(crate) async fn update_key(
    State(s): State<Server>,
    Json(body): Json<KeyBody>,
) -> Result<Json<serde_json::Value>, AiApiError> {
    s.0.config
        .ai
        .update_api_key(&body.provider, &body.api_key)?;
    Ok(Json(config_json(&s.0.config.ai)))
}

#[derive(Deserialize)]
pub(crate) struct ModelsQuery {
    #[serde(default)]
    provider: Option<String>,
}

pub(crate) async fn models(
    State(s): State<Server>,
    Query(q): Query<ModelsQuery>,
) -> Result<Json<serde_json::Value>, AiApiError> {
    let provider = q.provider.as_deref();
    let list = s.0.config.ai.list_models(provider).await?;
    Ok(Json(json!({
        "provider": provider.unwrap_or(""),
        "models": list,
    })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ChatBody {
    #[serde(default)]
    provider: Option<String>,
    #[serde(default)]
    model: Option<String>,
    instruction: String,
    #[serde(default)]
    context: Option<String>,
    /// 界面语言为中文时为 true（默认 true）。
    #[serde(default)]
    chinese: Option<bool>,
}

pub(crate) async fn chat(
    State(s): State<Server>,
    Json(body): Json<ChatBody>,
) -> Result<Json<serde_json::Value>, AiApiError> {
    let out =
        s.0.config
            .ai
            .generate_text(
                body.provider.as_deref(),
                body.model.as_deref(),
                &body.instruction,
                body.context.as_deref(),
                body.chinese.unwrap_or(true),
            )
            .await?;
    Ok(Json(json!({
        "provider": out.provider,
        "model": out.model,
        "text": out.text,
    })))
}
