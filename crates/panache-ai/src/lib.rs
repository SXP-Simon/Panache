//! Panache AI 文本撰写辅助：OpenAI 兼容 Chat Completions 客户端与系统提示词。
//!
//! API Key 有两个来源：进程环境变量（容器部署时由环境变量注入），以及服务端本地
//! 配置文件（由应用设置界面写入，默认是数据目录下的 `ai-config.json`，也可用
//! `HANDWRITING_AI_CONFIG_FILE` 指定）。两者同时存在时本地配置优先，界面里可以
//! 清除本地配置回退到环境变量。密钥永远不会出现在 `/api/ai/config` 的响应里，
//! 只会返回是否已配置、来源与掩码后的末四位。服务商固定为 DeepSeek、OpenAI
//! 与一个自定义的 OpenAI 兼容端点（`HANDWRITING_AI_COMPAT_BASE_URL`）。
//!
//! 环境变量：
//! - `HANDWRITING_AI_DEEPSEEK_API_KEY` / `HANDWRITING_AI_DEEPSEEK_BASE_URL` / `HANDWRITING_AI_DEEPSEEK_MODEL`
//! - `HANDWRITING_AI_OPENAI_API_KEY` / `HANDWRITING_AI_OPENAI_BASE_URL` / `HANDWRITING_AI_OPENAI_MODEL`
//! - `HANDWRITING_AI_COMPAT_API_KEY` / `HANDWRITING_AI_COMPAT_BASE_URL` / `HANDWRITING_AI_COMPAT_MODEL` / `HANDWRITING_AI_COMPAT_NAME`
//! - `HANDWRITING_AI_TIMEOUT_SECONDS`（默认 120）
//! - `HANDWRITING_AI_SYSTEM_PROMPT`（可选，附加在默认书写规则之后的额外要求）

use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Arc, RwLock},
    time::Duration,
};

const DEFAULT_DEEPSEEK_BASE: &str = "https://api.deepseek.com/v1";
const DEFAULT_OPENAI_BASE: &str = "https://api.openai.com/v1";
const DEFAULT_DEEPSEEK_MODEL: &str = "deepseek-chat";
const DEFAULT_OPENAI_MODEL: &str = "gpt-4o-mini";
/// 正文上下文最多带多少字符，避免把整篇长文塞进提示词。
const MAX_CONTEXT_CHARS: usize = 6000;
/// 上游错误正文最多回传多少字符。
const MAX_ERROR_BODY: usize = 400;

#[derive(Debug, Clone)]
pub struct AiError {
    pub code: String,
    pub message: String,
    /// 上游 HTTP 状态码（如果错误来自上游）。
    pub status: Option<u16>,
}

impl AiError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            status: None,
        }
    }

    fn upstream(message: impl Into<String>, status: u16) -> Self {
        Self {
            code: "ai_upstream_error".into(),
            message: message.into(),
            status: Some(status),
        }
    }
}

impl std::fmt::Display for AiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for AiError {}

/// 一个可用的 AI 服务商（含密钥，仅服务端持有）。
#[derive(Debug, Clone)]
pub struct Provider {
    pub id: &'static str,
    pub name: String,
    pub base_url: String,
    pub env_api_key: &'static str,
    pub env_key: Option<String>,
    /// 由应用设置界面写入本地配置文件的密钥（优先于环境变量）。
    pub file_key: Option<String>,
    pub default_model: Option<String>,
}

impl Provider {
    /// 生效的密钥：本地配置优先，其次环境变量。
    pub fn api_key(&self) -> Option<&str> {
        self.file_key
            .as_deref()
            .or(self.env_key.as_deref())
            .map(str::trim)
            .filter(|k| !k.is_empty())
    }

    pub fn configured(&self) -> bool {
        self.api_key().is_some()
    }

    /// 密钥来源：`file`（应用设置写入的本地配置）或 `env`（环境变量）。
    pub fn key_source(&self) -> Option<&'static str> {
        if self
            .file_key
            .as_deref()
            .is_some_and(|k| !k.trim().is_empty())
        {
            Some("file")
        } else if self
            .env_key
            .as_deref()
            .is_some_and(|k| !k.trim().is_empty())
        {
            Some("env")
        } else {
            None
        }
    }
}

/// 返回给前端的服务商信息（不含密钥，只给掩码后缀）。
#[derive(Debug, Clone, Serialize)]
pub struct ProviderView {
    pub id: String,
    pub name: String,
    pub base_url: String,
    pub configured: bool,
    pub default_model: Option<String>,
    /// 需要在容器环境变量里配置的变量名，方便界面提示。
    pub env_api_key: String,
    /// 当前生效密钥的来源：`file`、`env`，未配置时为 null。
    pub key_source: Option<String>,
    /// 掩码后的密钥末四位，例如 `••••abcd`。
    pub key_hint: Option<String>,
}

impl ProviderView {
    fn from_provider(p: &Provider) -> Self {
        Self {
            id: p.id.to_string(),
            name: p.name.clone(),
            base_url: p.base_url.clone(),
            configured: p.configured(),
            default_model: p.default_model.clone(),
            env_api_key: p.env_api_key.to_string(),
            key_source: p.key_source().map(str::to_owned),
            key_hint: p.api_key().map(mask_key),
        }
    }
}

/// 掩码 API Key，只保留末四位。
fn mask_key(key: &str) -> String {
    let chars: Vec<char> = key.trim().chars().collect();
    if chars.len() <= 4 {
        return "••••".into();
    }
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("••••{tail}")
}

/// 本地配置文件 `ai-config.json` 的结构：按服务商 id 保存界面写入的密钥。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct FileConfig {
    #[serde(default)]
    providers: BTreeMap<String, FileProvider>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct FileProvider {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    api_key: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AiConfig {
    providers: Arc<RwLock<Vec<Provider>>>,
    http: reqwest::Client,
    timeout: Duration,
    extra_prompt: Option<String>,
    config_file: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GeneratedText {
    pub provider: String,
    pub model: String,
    pub text: String,
}

impl Default for AiConfig {
    fn default() -> Self {
        Self::from_env()
    }
}

fn env_non_empty(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
}

fn clean_base(value: &str) -> String {
    value.trim().trim_end_matches('/').to_owned()
}

impl AiConfig {
    pub fn from_env() -> Self {
        let timeout = env_non_empty("HANDWRITING_AI_TIMEOUT_SECONDS")
            .and_then(|v| v.parse::<u64>().ok())
            .filter(|v| *v > 0)
            .map(Duration::from_secs)
            .unwrap_or_else(|| Duration::from_secs(120));
        let http = reqwest::Client::builder()
            .timeout(timeout)
            .connect_timeout(Duration::from_secs(15))
            .user_agent(format!("panache-ai/{}", env!("CARGO_PKG_VERSION")))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        let mut providers = Vec::new();
        providers.push(Provider {
            id: "deepseek",
            name: "DeepSeek".into(),
            base_url: clean_base(
                &env_non_empty("HANDWRITING_AI_DEEPSEEK_BASE_URL")
                    .unwrap_or_else(|| DEFAULT_DEEPSEEK_BASE.into()),
            ),
            env_api_key: "HANDWRITING_AI_DEEPSEEK_API_KEY",
            env_key: env_non_empty("HANDWRITING_AI_DEEPSEEK_API_KEY"),
            file_key: None,
            default_model: Some(
                env_non_empty("HANDWRITING_AI_DEEPSEEK_MODEL")
                    .unwrap_or_else(|| DEFAULT_DEEPSEEK_MODEL.into()),
            ),
        });
        providers.push(Provider {
            id: "openai",
            name: "OpenAI".into(),
            base_url: clean_base(
                &env_non_empty("HANDWRITING_AI_OPENAI_BASE_URL")
                    .unwrap_or_else(|| DEFAULT_OPENAI_BASE.into()),
            ),
            env_api_key: "HANDWRITING_AI_OPENAI_API_KEY",
            env_key: env_non_empty("HANDWRITING_AI_OPENAI_API_KEY"),
            file_key: None,
            default_model: Some(
                env_non_empty("HANDWRITING_AI_OPENAI_MODEL")
                    .unwrap_or_else(|| DEFAULT_OPENAI_MODEL.into()),
            ),
        });
        if let Some(base) = env_non_empty("HANDWRITING_AI_COMPAT_BASE_URL") {
            providers.push(Provider {
                id: "compat",
                name: env_non_empty("HANDWRITING_AI_COMPAT_NAME")
                    .unwrap_or_else(|| "OpenAI 兼容".into()),
                base_url: clean_base(&base),
                env_api_key: "HANDWRITING_AI_COMPAT_API_KEY",
                env_key: env_non_empty("HANDWRITING_AI_COMPAT_API_KEY"),
                file_key: None,
                default_model: env_non_empty("HANDWRITING_AI_COMPAT_MODEL"),
            });
        }
        let config_file = env_non_empty("HANDWRITING_AI_CONFIG_FILE").map(PathBuf::from);
        let mut config = Self {
            providers: Arc::new(RwLock::new(providers)),
            http,
            timeout,
            extra_prompt: env_non_empty("HANDWRITING_AI_SYSTEM_PROMPT"),
            config_file,
        };
        config.reload_file_keys();
        config
    }

    /// 指定本地配置文件路径，并加载其中保存的密钥。
    pub fn set_config_file(&mut self, path: PathBuf) {
        self.config_file = Some(path);
        self.reload_file_keys();
    }

    /// 是否启用了本地配置文件（设置界面可写）。
    pub fn has_config_file(&self) -> bool {
        self.config_file.is_some()
    }

    /// 本地配置文件路径（未启用时为 `None`）。
    pub fn config_file_path(&self) -> Option<&Path> {
        self.config_file.as_deref()
    }

    /// 读取本地配置文件并把其中的密钥合并进服务商列表。
    fn reload_file_keys(&mut self) {
        let file = self.read_file().unwrap_or_default();
        let mut providers = self.providers.write().unwrap();
        for provider in providers.iter_mut() {
            provider.file_key = file
                .providers
                .get(provider.id)
                .and_then(|p| p.api_key.clone())
                .map(|k| k.trim().to_owned())
                .filter(|k| !k.is_empty());
        }
    }

    fn read_file(&self) -> Result<FileConfig, AiError> {
        let Some(path) = self.config_file.as_deref() else {
            return Ok(FileConfig::default());
        };
        if !path.is_file() {
            return Ok(FileConfig::default());
        }
        let text = std::fs::read_to_string(path).map_err(|_| {
            AiError::new(
                "ai_config_unreadable",
                format!("读取 AI 配置文件失败：{}", readable_path(path)),
            )
        })?;
        serde_json::from_str(&text).map_err(|_| {
            AiError::new(
                "ai_config_invalid",
                format!("AI 配置文件不是合法 JSON：{}", readable_path(path)),
            )
        })
    }

    fn write_file(&self, file: &FileConfig) -> Result<(), AiError> {
        let Some(path) = self.config_file.as_deref() else {
            return Err(AiError::new(
                "ai_config_unavailable",
                "服务端未启用本地 AI 配置文件",
            ));
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|_| {
                AiError::new("ai_config_write_failed", "无法创建 AI 配置文件所在目录")
            })?;
        }
        let body = serde_json::to_string_pretty(file).unwrap_or_else(|_| "{}".into()) + "\n";
        let tmp = path.with_extension("json.tmp");
        write_private_file(&tmp, &body)
            .and_then(|_| std::fs::rename(&tmp, path))
            .map_err(|e| {
                let _ = std::fs::remove_file(&tmp);
                AiError::new(
                    "ai_config_write_failed",
                    format!("写入 AI 配置文件失败：{e}"),
                )
            })
    }

    pub fn timeout(&self) -> Duration {
        self.timeout
    }

    pub fn providers(&self) -> Vec<ProviderView> {
        self.providers
            .read()
            .unwrap()
            .iter()
            .map(ProviderView::from_provider)
            .collect()
    }

    pub fn any_configured(&self) -> bool {
        self.providers
            .read()
            .unwrap()
            .iter()
            .any(Provider::configured)
    }

    /// 在应用设置界面里保存某个服务商的 API Key；传入空串表示清除本地配置的密钥
    /// （若有环境变量则回退到环境变量）。
    pub fn update_api_key(
        &self,
        provider_id: &str,
        api_key: &str,
    ) -> Result<ProviderView, AiError> {
        let id = provider_id.trim();
        let key = api_key.trim();
        if id.is_empty() {
            return Err(AiError::new("ai_unknown_provider", "缺少 AI 服务标识"));
        }
        if key.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(AiError::new(
                "ai_invalid_key",
                "API Key 不能包含空白或控制字符",
            ));
        }
        if key.len() > 512 {
            return Err(AiError::new("ai_invalid_key", "API Key 过长"));
        }
        if !self.providers.read().unwrap().iter().any(|p| p.id == id) {
            return Err(AiError::new(
                "ai_unknown_provider",
                format!("未知的 AI 服务：{id}"),
            ));
        }
        let mut file = self.read_file()?;
        let entry = file.providers.entry(id.to_owned()).or_default();
        entry.api_key = (!key.is_empty()).then(|| key.to_owned());
        file.providers
            .retain(|_, v| v.api_key.as_deref().is_some_and(|k| !k.trim().is_empty()));
        self.write_file(&file)?;

        let mut providers = self.providers.write().unwrap();
        let provider = providers
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or_else(|| AiError::new("ai_unknown_provider", format!("未知的 AI 服务：{id}")))?;
        provider.file_key = (!key.is_empty()).then(|| key.to_owned());
        Ok(ProviderView::from_provider(provider))
    }

    fn provider(&self, id: Option<&str>) -> Result<Provider, AiError> {
        let providers = self.providers.read().unwrap().clone();
        let provider = match id.map(str::trim).filter(|v| !v.is_empty()) {
            None => providers
                .iter()
                .find(|p| p.configured())
                .cloned()
                .ok_or_else(|| {
                    AiError::new(
                        "ai_not_configured",
                        "尚未配置任何 AI 服务：请在应用设置 →「AI 模型服务」中填写 API Key，或在容器环境变量中设置 HANDWRITING_AI_*_API_KEY",
                    )
                })?,
            Some(id) => providers
                .iter()
                .find(|p| p.id == id)
                .cloned()
                .ok_or_else(|| AiError::new("ai_unknown_provider", format!("未知的 AI 服务：{id}")))?,
        };
        if !provider.configured() {
            return Err(AiError::new(
                "ai_not_configured",
                format!(
                    "AI 服务 {} 未配置：请在应用设置 →「AI 模型服务」中填写 API Key，或设置环境变量 {}",
                    provider.name, provider.env_api_key
                ),
            ));
        }
        Ok(provider)
    }

    /// 拉取服务商可用模型（`GET {base}/models`）。
    pub async fn list_models(&self, provider_id: Option<&str>) -> Result<Vec<String>, AiError> {
        let provider = self.provider(provider_id)?;
        let key = provider.api_key().unwrap_or_default();
        let url = format!("{}/models", provider.base_url);
        let response = self
            .send_with_retry(|| {
                self.http
                    .get(&url)
                    .bearer_auth(key)
                    .header("Accept", "application/json")
            })
            .await?;
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(self.http_error(status.as_u16(), &body));
        }
        let value: serde_json::Value = serde_json::from_str(&body)
            .map_err(|e| AiError::new("ai_bad_response", format!("模型列表不是合法 JSON：{e}")))?;
        let mut models: Vec<String> = value["data"]
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| {
                        item["id"]
                            .as_str()
                            .or_else(|| item["name"].as_str())
                            .map(str::to_owned)
                    })
                    .collect()
            })
            .unwrap_or_default();
        if models.is_empty()
            && let Some(list) = value["models"].as_array()
        {
            models = list
                .iter()
                .filter_map(|item| item["id"].as_str().or_else(|| item["name"].as_str()))
                .map(str::to_owned)
                .collect();
        }
        models.sort();
        models.dedup();
        if models.is_empty() {
            return Err(AiError::new(
                "ai_no_models",
                format!("{} 没有返回任何可用模型", provider.name),
            ));
        }
        Ok(models)
    }

    /// 让模型按 Panache 的文本/公式约定撰写正文。
    pub async fn generate_text(
        &self,
        provider_id: Option<&str>,
        model: Option<&str>,
        instruction: &str,
        context: Option<&str>,
        chinese: bool,
    ) -> Result<GeneratedText, AiError> {
        let instruction = instruction.trim();
        if instruction.is_empty() {
            return Err(AiError::new("ai_empty_instruction", "请输入写作要求"));
        }
        let provider = self.provider(provider_id)?;
        let model = model
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_owned)
            .or_else(|| provider.default_model.clone())
            .ok_or_else(|| {
                AiError::new(
                    "ai_no_model",
                    format!("请选择 {} 的模型（可在设置中拉取模型列表）", provider.name),
                )
            })?;
        let system = build_system_prompt(chinese, self.extra_prompt.as_deref());
        let mut user = String::new();
        if let Some(ctx) = context.map(str::trim).filter(|v| !v.is_empty()) {
            let mut trimmed: String = ctx.chars().take(MAX_CONTEXT_CHARS).collect();
            if trimmed.len() < ctx.len() {
                trimmed.push_str("\n……（上下文已截断）");
            }
            user.push_str("以下是当前编辑器里的正文，仅作为风格与内容的参考（不要原样复述）：\n");
            user.push_str(&trimmed);
            user.push_str("\n\n");
        }
        user.push_str("写作要求：\n");
        user.push_str(instruction);
        let payload = serde_json::json!({
            "model": model,
            "stream": false,
            "messages": [
                {"role": "system", "content": system},
                {"role": "user", "content": user},
            ],
        });
        let url = format!("{}/chat/completions", provider.base_url);
        let key = provider.api_key().unwrap_or_default();
        let response = self
            .send_with_retry(|| {
                self.http
                    .post(&url)
                    .bearer_auth(key)
                    .header("Accept", "application/json")
                    .json(&payload)
            })
            .await?;
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(self.http_error(status.as_u16(), &body));
        }
        let value: serde_json::Value = serde_json::from_str(&body)
            .map_err(|e| AiError::new("ai_bad_response", format!("AI 返回不是合法 JSON：{e}")))?;
        let message = &value["choices"][0]["message"];
        let mut text = extract_content(&message["content"]);
        if text.trim().is_empty() {
            // 部分兼容服务把纯文本放在 content 为字符串以外的位置，或只返回 reasoning_content。
            text = extract_content(&value["choices"][0]["text"]);
        }
        let text = strip_code_fence(text.trim()).to_owned();
        if text.is_empty() {
            return Err(AiError::new(
                "ai_empty_response",
                format!("{} 返回了空内容，请换个模型或稍后重试", provider.name),
            ));
        }
        Ok(GeneratedText {
            provider: provider.id.to_string(),
            model,
            text,
        })
    }

    /// 发送请求；连接层瞬时失败（DNS 抖动、连接被重置等）自动重试一次。
    async fn send_with_retry(
        &self,
        make: impl Fn() -> reqwest::RequestBuilder,
    ) -> Result<reqwest::Response, AiError> {
        let mut attempt = 0;
        loop {
            match make().send().await {
                Ok(response) => return Ok(response),
                Err(error) => {
                    let failure = self.transport_error(&error);
                    attempt += 1;
                    if attempt >= 2 || error.is_timeout() {
                        return Err(failure);
                    }
                    tokio::time::sleep(Duration::from_millis(400)).await;
                }
            }
        }
    }

    fn transport_error(&self, e: &reqwest::Error) -> AiError {
        if e.is_timeout() {
            return AiError::new(
                "ai_timeout",
                format!(
                    "AI 服务请求超时（{} 秒），请稍后重试",
                    self.timeout.as_secs()
                ),
            );
        }
        // reqwest 的 Display 只有 "error sending request for url (...)"，
        // 把底层原因（DNS 解析失败 / 连接被拒 / TLS 等）一起带出来方便排查。
        let mut detail = e.to_string();
        let mut source = std::error::Error::source(e);
        while let Some(cause) = source {
            detail.push('：');
            detail.push_str(&cause.to_string());
            source = cause.source();
        }
        if e.is_connect() {
            AiError::new(
                "ai_unreachable",
                format!("无法连接 AI 服务（请检查网络或 DNS）：{detail}"),
            )
        } else {
            AiError::new("ai_unreachable", format!("AI 服务请求失败：{detail}"))
        }
    }

    fn http_error(&self, status: u16, body: &str) -> AiError {
        let detail = extract_upstream_message(body);
        let message = match status {
            401 | 403 => format!("AI 服务鉴权失败（HTTP {status}），请检查 API Key 是否正确"),
            404 => format!("AI 服务地址或模型不存在（HTTP 404）{detail}"),
            429 => format!("AI 服务限流或额度不足（HTTP 429）{detail}"),
            _ => format!("AI 服务返回 HTTP {status}{detail}"),
        };
        AiError::upstream(message, status)
    }
}

fn extract_upstream_message(body: &str) -> String {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let detail = serde_json::from_str::<serde_json::Value>(trimmed)
        .ok()
        .and_then(|v| {
            v["error"]["message"]
                .as_str()
                .or_else(|| v["error"].as_str())
                .or_else(|| v["message"].as_str())
                .map(str::to_owned)
        })
        .unwrap_or_else(|| trimmed.chars().take(MAX_ERROR_BODY).collect());
    if detail.is_empty() {
        String::new()
    } else {
        format!(
            "：{}",
            detail.chars().take(MAX_ERROR_BODY).collect::<String>()
        )
    }
}

fn extract_content(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Array(parts) => parts
            .iter()
            .filter_map(|p| p["text"].as_str().or_else(|| p.as_str()).map(str::to_owned))
            .collect::<Vec<_>>()
            .join(""),
        _ => String::new(),
    }
}

/// 去掉模型偶尔带上的 ``` 代码围栏（正文里允许有反引号，但整体围栏要去掉）。
fn strip_code_fence(text: &str) -> &str {
    let trimmed = text.trim();
    if !trimmed.starts_with("```") {
        return trimmed;
    }
    let without_open = match trimmed.find('\n') {
        Some(idx) => &trimmed[idx + 1..],
        None => return trimmed,
    };
    let body = without_open.trim_end();
    match body.strip_suffix("```") {
        Some(inner) => inner.trim(),
        None => trimmed,
    }
}

/// 错误信息里只显示文件名，不回显服务端完整路径。
fn readable_path(path: &Path) -> TextPath<'_> {
    TextPath(
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("ai-config.json"),
    )
}

struct TextPath<'a>(&'a str);

impl std::fmt::Display for TextPath<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

/// 写入只允许服务端进程读写（0600）的文件。
fn write_private_file(path: &Path, body: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    file.write_all(body.as_bytes())?;
    file.sync_all()
}

/// Panache 编辑器的正文与公式约定（与 `docs/math-support.md`、`docs/tex-packages.md` 保持一致）。
pub fn build_system_prompt(chinese: bool, extra: Option<&str>) -> String {
    let mut prompt = if chinese {
        r#"你是 Panache 手写排版工具的正文撰写助手。用户给出写作要求，你只输出可以直接粘贴进 Panache 编辑器「书写内容」的正文——它随后会被 Panache 的「整理文本」逐段转换成手写内容。不要解释、不要寒暄、不要 Markdown 标题（#）、不要 ``` 代码围栏、不要 HTML 或图片链接。

输出格式（必须遵守，否则公式无法被渲染）：
- 普通中文、英文、数字直接写，正常分段；段落之间空一行。
- 单独一行 --- 表示分页（不要在正文里用 --- 当分隔线或横线）；以 >>> 开头的行右对齐。
- 数学公式只能用 $...$（行内）或独占一行的 $$...$$（独立公式）。不要把公式放进反引号/代码块，不要用 \(...\) 或 \[...\]，不要用 \begin{document} 包裹全文。
- 所有 LaTeX 反斜杠只写一份（例 \frac{a}{b}，不要写成 \\frac）。
- 百分号写在公式里必须转义为 \%，或把 % 放在 $...$ 外面。

允许且推荐使用的写法（都能被正确转换）：
- 分式 \frac{a}{b}、\dfrac、\tfrac；根式 \sqrt{x}、\sqrt[n]{x}；上下标 ^ _；\binom{n}{k}。
- \sum、\prod、\int、\oint、\lim、\sin \cos \tan \cot \log \ln \exp、\max \min；希腊字母 \alpha \beta \gamma \theta \lambda \mu \pi \sigma \omega \Delta \Sigma ...。
- 关系与符号：\pm \mp \times \cdot \div \le \ge \ne \approx \equiv \sim \propto \to \leftarrow \Rightarrow \Leftrightarrow \in \notin \subset \subseteq \cup \cap \forall \exists \infty \partial \nabla \angle \perp \parallel \because \therefore \ldots \cdots \circ。
- 修饰：\vec{v}、\bar{x}、\overline{AB}、\hat{x}、\tilde{n}、\underline{x}、\underbrace{a+b}_{n}、\overbrace{a+b}^{n}、\boxed{...}、\overset{上}{...}、\underset{下}{...}、\stackrel{}{=}、\text{中文}、\mathrm{d}、\mathbf{F}、\mathbb{R}、\mathcal{L}、\boldsymbol{F}、\operatorname{rank}。
- 多行结构：\begin{aligned}...\end{aligned}（对齐用 &=，换行 \\）、\begin{align}、\begin{cases}...\end{cases}、\begin{array}{ll}、\begin{pmatrix}、\begin{bmatrix}、\begin{matrix}；这些环境放在 $...$ 或 $$...$$ 内。
- 化学：$\ce{2H2 + O2 ->[\Delta] 2H2O}$、\ce{...<=>...}、沉淀 v、气体 ^；单位：$\SI{9.8}{m/s^2}$、$\qty{3.0}{m/s}$。
- 电路图和流程图：用 \begin{circuitikz}...\end{circuitikz} 独占成段（不要放进 $...$ 里），只使用 to[battery]/to[R]/to[C]/to[L]/to[lamp]/to[switch]/--/to[short] 等常见元件与坐标连线；流程图用 \begin{circuitikz}[flowchart] 配合 node[ellipse]/node[rectangle]/node[diamond] 与 \draw[->]。
- 表格写成 Markdown 竖线表格（表头 + | --- | --- | 分隔行），单元格里可以放 $...$ 公式。

禁止使用（会转换失败、原样显示为代码）：\begin{equation}、\begin{eqnarray}、\begin{tabular}、\begin{table}、\begin{figure}、\tag{...}、\label{...}、\nonumber、\newcommand、\def、\usepackage、\cancel、\cancelto、\color、\textcolor、\underleftarrow、\overleftrightarrow、任何自定义宏、任何未知环境、任意 TikZ 绘图。

写作要求：公式尽量少而准，能内联就内联（$...$），需要独立成行才用 $$...$$；同一公式不要重复输出两遍。用中文回答时输出中文正文；用户用英文提问时用英文正文。"#
    } else {
        r#"You write body text for the Panache handwriting layout tool. The user gives writing requirements; output ONLY the text that will be pasted into Panache's editor “书写内容” — it is then passed through Panache's “Prepare text” step, which converts LaTeX into handwriting structure. No explanations, no Markdown headings (#), no ``` code fences, no HTML, no image links.

Output format (required, otherwise formulas will not render):
- Plain Chinese/English/numbers as normal paragraphs; a blank line may separate paragraphs.
- A line with only --- inserts a page break (do not use --- as a horizontal rule); lines beginning with >>> are right aligned.
- Math ONLY in $...$ (inline) or $$...$$ (display, on its own line). Never put math inside backticks/code blocks. Do not use \(...\) or \[...\]. Do not wrap the document in \begin{document}.
- Write each LaTeX backslash once (\frac{a}{b}, not \\frac).
- A percent sign inside math must be escaped as \%, or put % outside $...$.

Allowed and recommended LaTeX:
- \frac{a}{b}, \dfrac, \tfrac; \sqrt{x}, \sqrt[n]{x}; ^ and _; \binom{n}{k}.
- \sum, \prod, \int, \oint, \lim, \sin \cos \tan \cot \log \ln \exp, \max \min; Greek letters \alpha \beta \gamma \theta \lambda \mu \pi \sigma \omega \Delta \Sigma ...
- Relations and symbols: \pm \mp \times \cdot \div \le \ge \ne \approx \equiv \sim \propto \to \leftarrow \Rightarrow \Leftrightarrow \in \notin \subset \subseteq \cup \cap \forall \exists \infty \partial \nabla \angle \perp \parallel \because \therefore \ldots \cdots \circ.
- Decorations: \vec{v}, \bar{x}, \overline{AB}, \hat{x}, \tilde{n}, \underline{x}, \underbrace{a+b}_{n}, \overbrace{a+b}^{n}, \boxed{...}, \overset{top}{...}, \underset{bottom}{...}, \stackrel{}{=}, \text{...}, \mathrm{d}, \mathbf{F}, \mathbb{R}, \mathcal{L}, \boldsymbol{F}, \operatorname{rank}.
- Multi-line: \begin{aligned}...\end{aligned} (use &= for alignment and \\ for rows), \begin{align}, \begin{cases}...\end{cases}, \begin{array}{ll}, \begin{pmatrix}, \begin{bmatrix}, \begin{matrix}; keep these inside $...$ or $$...$$.
- Chemistry: $\ce{2H2 + O2 ->[\Delta] 2H2O}$, \ce{...<=>...}, precipitate v, gas ^; units: $\SI{9.8}{m/s^2}$, $\qty{3.0}{m/s}$.
- Circuits and flowcharts: write \begin{circuitikz}...\end{circuitikz} as its own block (NOT inside $...$), using common elements to[battery]/to[R]/to[C]/to[L]/to[lamp]/to[switch]/--/to[short] and coordinates; flowcharts use \begin{circuitikz}[flowchart] with node[ellipse]/node[rectangle]/node[diamond] and \draw[->].
- Tables as Markdown pipe tables (header row + | --- | --- | separator); cells may contain $...$ math.

Forbidden (they fail conversion and appear as raw code): \begin{equation}, \begin{eqnarray}, \begin{tabular}, \begin{table}, \begin{figure}, \tag{...}, \label{...}, \nonumber, \newcommand, \def, \usepackage, \cancel, \cancelto, \color, \textcolor, \underleftarrow, \overleftrightarrow, custom macros, unknown environments, arbitrary TikZ.

Writing rules: keep formulas minimal and accurate; prefer inline $...$ and use $$...$$ only when a formula deserves its own line; never print the same formula twice. Reply in the language of the user's request."#
    }
    .to_owned();
    if let Some(extra) = extra.map(str::trim).filter(|v| !v.is_empty()) {
        prompt.push_str("\n\n附加要求：\n");
        prompt.push_str(extra);
    }
    prompt
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_outer_code_fence() {
        assert_eq!(strip_code_fence("```\nhello\n```"), "hello");
        assert_eq!(strip_code_fence("$x$"), "$x$");
        assert_eq!(
            strip_code_fence("```txt\nline1\nline2\n```"),
            "line1\nline2"
        );
    }

    #[test]
    fn extracts_upstream_message() {
        assert_eq!(
            extract_upstream_message(r#"{"error":{"message":"bad key"}}"#),
            "：bad key"
        );
        assert_eq!(extract_upstream_message(""), "");
    }

    #[test]
    fn prompt_mentions_conventions() {
        let zh = build_system_prompt(true, None);
        assert!(zh.contains("---"));
        assert!(zh.contains(">>>"));
        assert!(zh.contains("$...$"));
        let en = build_system_prompt(false, Some("keep it short"));
        assert!(en.contains("keep it short"));
    }

    fn temp_config_path(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "panache-ai-{tag}-{}-{nanos}.json",
            std::process::id()
        ))
    }

    /// 构造不受进程环境变量影响的配置，避免测试依赖宿主环境。
    fn test_config(path: PathBuf) -> AiConfig {
        let mut config = AiConfig::from_env();
        for provider in config.providers.write().unwrap().iter_mut() {
            provider.env_key = None;
            provider.file_key = None;
        }
        config.set_config_file(path);
        config
    }

    #[test]
    fn masks_api_key_tail() {
        assert_eq!(mask_key("test-key-1234abcd"), "••••abcd");
        assert_eq!(mask_key("abc"), "••••");
    }

    #[test]
    fn saves_and_clears_api_key_in_local_file() {
        let path = temp_config_path("save");
        let config = test_config(path.clone());
        assert!(!config.any_configured());

        let view = config
            .update_api_key("deepseek", "  test-key-1234  ")
            .unwrap();
        assert!(view.configured);
        assert_eq!(view.key_source.as_deref(), Some("file"));
        assert_eq!(view.key_hint.as_deref(), Some("••••1234"));
        let saved: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved["providers"]["deepseek"]["api_key"], "test-key-1234");

        // 重新构造配置（模拟服务重启）后仍应读到文件里的密钥。
        let restarted = test_config(path.clone());
        let deepseek = restarted
            .providers()
            .into_iter()
            .find(|p| p.id == "deepseek")
            .unwrap();
        assert!(deepseek.configured);
        assert_eq!(deepseek.key_source.as_deref(), Some("file"));

        // 空串清除本地密钥，文件里也不再保留该服务商。
        let cleared = restarted.update_api_key("deepseek", "").unwrap();
        assert_eq!(cleared.key_source, None);
        let saved: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert!(saved["providers"].get("deepseek").is_none());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn rejects_invalid_keys_and_unknown_providers() {
        let path = temp_config_path("invalid");
        let config = test_config(path.clone());
        assert_eq!(
            config
                .update_api_key("deepseek", "test key")
                .unwrap_err()
                .code,
            "ai_invalid_key"
        );
        assert_eq!(
            config.update_api_key("nope", "test-key").unwrap_err().code,
            "ai_unknown_provider"
        );
        assert!(!path.exists());
    }
}
