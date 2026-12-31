//! AI 撰写辅助工具（OpenAI 兼容服务，密钥来自环境变量 `HANDWRITING_AI_*`）。
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GenerateTextInput {
    /// 写作要求，例如“写一段 150 字关于勾股定理的说明，包含一个公式”。
    pub instruction: String,
    /// AI 服务商 id：deepseek / openai / compat。省略时使用第一个已配置的服务商。
    pub provider: Option<String>,
    /// 模型名，例如 deepseek-chat。省略时使用服务商的默认模型。
    pub model: Option<String>,
    /// 可选：当前已有正文，作为风格与内容的参考（最多约 6000 字）。
    pub context: Option<String>,
    /// 是否用中文书写约定与中文输出提示，默认 true。
    pub chinese: Option<bool>,
}

#[derive(Default, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct ListModelsInput {
    /// AI 服务商 id：deepseek / openai / compat。省略时使用第一个已配置的服务商。
    pub provider: Option<String>,
}
