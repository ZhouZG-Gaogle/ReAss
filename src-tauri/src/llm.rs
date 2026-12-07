//! 大模型接入：厂商目录、三种协议（OpenAI 兼容 / Anthropic Messages / Gemini）的请求与响应解析。
//!
//! Rust 没有各厂商的官方 SDK，这里直接用 reqwest 调用各家的 HTTP 接口。
//! 模型名称只是默认值，用户可以在界面里从厂商接口拉取最新列表后自行选择。

use crate::text::truncate_chars;
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION, CONTENT_TYPE};
use serde::Serialize;
use serde_json::{json, Value};
use std::sync::LazyLock;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
    OpenAI,
    Anthropic,
    Gemini,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderDef {
    pub id: String,
    pub name: String,
    /// domestic 国内 / international 国际 / local 本地与自定义
    pub group: String,
    pub protocol: Protocol,
    pub base_url: String,
    pub default_model: String,
    pub models: Vec<String>,
    pub docs_url: String,
    pub needs_key: bool,
    pub note: String,
}

struct RawProvider {
    id: &'static str,
    name: &'static str,
    group: &'static str,
    protocol: Protocol,
    base_url: &'static str,
    default_model: &'static str,
    models: &'static [&'static str],
    docs_url: &'static str,
    needs_key: bool,
    note: &'static str,
}

const RAW_PROVIDERS: &[RawProvider] = &[
    RawProvider {
        id: "deepseek",
        name: "DeepSeek",
        group: "domestic",
        protocol: Protocol::OpenAI,
        base_url: "https://api.deepseek.com/v1",
        default_model: "deepseek-chat",
        models: &["deepseek-chat", "deepseek-reasoner"],
        docs_url: "https://platform.deepseek.com/api_keys",
        needs_key: true,
        note: "",
    },
    RawProvider {
        id: "qwen",
        name: "阿里云百炼（通义千问）",
        group: "domestic",
        protocol: Protocol::OpenAI,
        base_url: "https://dashscope.aliyuncs.com/compatible-mode/v1",
        default_model: "qwen-plus",
        models: &["qwen-max", "qwen-plus", "qwen-turbo", "qwen3-max"],
        docs_url: "https://bailian.console.aliyun.com/",
        needs_key: true,
        note: "",
    },
    RawProvider {
        id: "zhipu",
        name: "智谱 GLM",
        group: "domestic",
        protocol: Protocol::OpenAI,
        base_url: "https://open.bigmodel.cn/api/paas/v4",
        default_model: "glm-4.6",
        models: &["glm-4.6", "glm-4.5", "glm-4.5-air", "glm-4-plus"],
        docs_url: "https://open.bigmodel.cn/usercenter/apikeys",
        needs_key: true,
        note: "",
    },
    RawProvider {
        id: "moonshot",
        name: "月之暗面 Kimi",
        group: "domestic",
        protocol: Protocol::OpenAI,
        base_url: "https://api.moonshot.cn/v1",
        default_model: "kimi-k2-0905-preview",
        models: &[
            "kimi-k2-0905-preview",
            "kimi-k2-turbo-preview",
            "kimi-latest",
            "moonshot-v1-32k",
        ],
        docs_url: "https://platform.moonshot.cn/console/api-keys",
        needs_key: true,
        note: "",
    },
    RawProvider {
        id: "doubao",
        name: "火山引擎 豆包",
        group: "domestic",
        protocol: Protocol::OpenAI,
        base_url: "https://ark.cn-beijing.volces.com/api/v3",
        default_model: "",
        models: &[],
        docs_url: "https://console.volcengine.com/ark",
        needs_key: true,
        note: "模型名通常填写火山方舟的「推理接入点 ID」（形如 ep-xxxxx）。",
    },
    RawProvider {
        id: "ernie",
        name: "百度文心一言",
        group: "domestic",
        protocol: Protocol::OpenAI,
        base_url: "https://qianfan.baidubce.com/v2",
        default_model: "ernie-4.5-turbo-128k",
        models: &[
            "ernie-4.5-turbo-128k",
            "ernie-4.5-turbo-32k",
            "ernie-4.0-turbo-128k",
        ],
        docs_url: "https://console.bce.baidu.com/qianfan/overview",
        needs_key: true,
        note: "",
    },
    RawProvider {
        id: "hunyuan",
        name: "腾讯混元",
        group: "domestic",
        protocol: Protocol::OpenAI,
        base_url: "https://api.hunyuan.cloud.tencent.com/v1",
        default_model: "hunyuan-turbos-latest",
        models: &["hunyuan-turbos-latest", "hunyuan-turbo", "hunyuan-pro"],
        docs_url: "https://console.cloud.tencent.com/hunyuan",
        needs_key: true,
        note: "",
    },
    RawProvider {
        id: "openai",
        name: "OpenAI",
        group: "international",
        protocol: Protocol::OpenAI,
        base_url: "https://api.openai.com/v1",
        default_model: "gpt-4.1",
        models: &[
            "gpt-4.1",
            "gpt-4.1-mini",
            "gpt-4o",
            "gpt-5",
            "gpt-5-mini",
            "o4-mini",
        ],
        docs_url: "https://platform.openai.com/api-keys",
        needs_key: true,
        note: "",
    },
    RawProvider {
        id: "anthropic",
        name: "Anthropic Claude",
        group: "international",
        protocol: Protocol::Anthropic,
        base_url: "https://api.anthropic.com",
        default_model: "claude-opus-5-5",
        models: &[
            "claude-opus-5-5",
            "claude-sonnet-5-5",
            "claude-haiku-5-5",
            "claude-fable-5-2",
        ],
        docs_url: "https://console.anthropic.com/settings/keys",
        needs_key: true,
        note: "",
    },
    RawProvider {
        id: "google",
        name: "Google Gemini",
        group: "international",
        protocol: Protocol::Gemini,
        base_url: "https://generativelanguage.googleapis.com",
        default_model: "gemini-2.5-pro",
        models: &["gemini-2.5-pro", "gemini-2.5-flash", "gemini-3-pro-preview"],
        docs_url: "https://aistudio.google.com/apikey",
        needs_key: true,
        note: "",
    },
    RawProvider {
        id: "groq",
        name: "Groq",
        group: "international",
        protocol: Protocol::OpenAI,
        base_url: "https://api.groq.com/openai/v1",
        default_model: "llama-3.3-70b-versatile",
        models: &[
            "llama-3.3-70b-versatile",
            "openai/gpt-oss-120b",
            "qwen/qwen3-32b",
        ],
        docs_url: "https://console.groq.com/keys",
        needs_key: true,
        note: "",
    },
    RawProvider {
        id: "openrouter",
        name: "OpenRouter",
        group: "international",
        protocol: Protocol::OpenAI,
        base_url: "https://openrouter.ai/api/v1",
        default_model: "openai/gpt-4.1",
        models: &[
            "openai/gpt-4.1",
            "anthropic/claude-sonnet-4.5",
            "google/gemini-2.5-pro",
        ],
        docs_url: "https://openrouter.ai/keys",
        needs_key: true,
        note: "",
    },
    RawProvider {
        id: "xai",
        name: "xAI Grok",
        group: "international",
        protocol: Protocol::OpenAI,
        base_url: "https://api.x.ai/v1",
        default_model: "grok-4",
        models: &["grok-4", "grok-3", "grok-3-mini"],
        docs_url: "https://console.x.ai/",
        needs_key: true,
        note: "",
    },
    RawProvider {
        id: "mistral",
        name: "Mistral",
        group: "international",
        protocol: Protocol::OpenAI,
        base_url: "https://api.mistral.ai/v1",
        default_model: "mistral-large-latest",
        models: &[
            "mistral-large-latest",
            "mistral-medium-latest",
            "ministral-8b-latest",
        ],
        docs_url: "https://console.mistral.ai/api-keys",
        needs_key: true,
        note: "",
    },
    RawProvider {
        id: "ollama",
        name: "Ollama（本地）",
        group: "local",
        protocol: Protocol::OpenAI,
        base_url: "http://localhost:11434/v1",
        default_model: "qwen2.5:7b",
        models: &["qwen2.5:7b", "qwen2.5:14b", "llama3.1:8b"],
        docs_url: "https://ollama.com/",
        needs_key: false,
        note: "需要先在本机运行 Ollama 并拉取模型；无需 API Key。",
    },
    RawProvider {
        id: "custom",
        name: "自定义（OpenAI 兼容）",
        group: "local",
        protocol: Protocol::OpenAI,
        base_url: "",
        default_model: "",
        models: &[],
        docs_url: "",
        needs_key: true,
        note: "填写任何兼容 OpenAI Chat Completions 接口的地址与模型名。",
    },
];

fn catalog() -> &'static [ProviderDef] {
    static CATALOG: LazyLock<Vec<ProviderDef>> = LazyLock::new(|| {
        RAW_PROVIDERS
            .iter()
            .map(|r| ProviderDef {
                id: r.id.to_string(),
                name: r.name.to_string(),
                group: r.group.to_string(),
                protocol: r.protocol,
                base_url: r.base_url.to_string(),
                default_model: r.default_model.to_string(),
                models: r.models.iter().map(|m| (*m).to_string()).collect(),
                docs_url: r.docs_url.to_string(),
                needs_key: r.needs_key,
                note: r.note.to_string(),
            })
            .collect()
    });
    &CATALOG
}

pub fn providers() -> Vec<ProviderDef> {
    catalog().to_vec()
}

pub fn provider(id: &str) -> Option<ProviderDef> {
    catalog().iter().find(|p| p.id == id).cloned()
}

#[derive(Debug, Clone)]
pub struct ResolvedSub {
    pub def: ProviderDef,
    pub base_url: String,
    pub model: String,
    pub api_key: String,
}

#[derive(Debug)]
pub enum LlmError {
    Config(String),
    Network(String),
    Api { status: u16, message: String },
    Refusal(String),
    Empty(String),
}

impl std::fmt::Display for LlmError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LlmError::Config(m) => write!(f, "配置错误：{}", m),
            LlmError::Network(m) => write!(f, "网络请求失败：{}", m),
            LlmError::Api { status, message } => write!(f, "接口返回 {}：{}", status, message),
            LlmError::Refusal(m) => write!(f, "{}", m),
            LlmError::Empty(m) => write!(f, "{}", m),
        }
    }
}

impl std::error::Error for LlmError {}

pub struct Completion {
    pub text: String,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
}

fn http() -> &'static reqwest::Client {
    static CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(300))
            .connect_timeout(Duration::from_secs(20))
            .user_agent("ResumeAssistant/0.1")
            .build()
            .unwrap_or_else(|_| reqwest::Client::new())
    });
    &CLIENT
}

async fn send(req: reqwest::RequestBuilder) -> Result<(u16, String), LlmError> {
    let resp = req
        .send()
        .await
        .map_err(|e| LlmError::Network(e.to_string()))?;
    let status = resp.status().as_u16();
    let body = resp
        .text()
        .await
        .map_err(|e| LlmError::Network(e.to_string()))?;
    Ok((status, body))
}

fn api_error(status: u16, body: &str) -> LlmError {
    let parsed: Option<Value> = serde_json::from_str(body).ok();
    let message = parsed
        .as_ref()
        .and_then(|v| {
            v.get("error")
                .and_then(|e| e.get("message"))
                .and_then(|m| m.as_str())
                .map(|s| s.to_string())
                .or_else(|| {
                    v.get("error")
                        .and_then(|e| e.as_str())
                        .map(|s| s.to_string())
                })
                .or_else(|| {
                    v.get("message")
                        .and_then(|m| m.as_str())
                        .map(|s| s.to_string())
                })
        })
        .unwrap_or_else(|| truncate_chars(body, 300));
    LlmError::Api { status, message }
}

fn json_value(body: &str) -> Result<Value, LlmError> {
    serde_json::from_str(body).map_err(|e| LlmError::Empty(format!("响应不是合法 JSON：{}", e)))
}

fn header_value(s: &str) -> Option<HeaderValue> {
    HeaderValue::from_str(s).ok()
}

fn base_headers() -> HeaderMap {
    let mut h = HeaderMap::new();
    h.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    h
}

fn bearer_headers(sub: &ResolvedSub) -> HeaderMap {
    let mut h = base_headers();
    if !sub.api_key.is_empty() {
        if let Some(v) = header_value(&format!("Bearer {}", sub.api_key)) {
            h.insert(AUTHORIZATION, v);
        }
    }
    h
}

fn anthropic_headers(sub: &ResolvedSub, with_fallback_beta: bool) -> HeaderMap {
    const ANTHROPIC_VERSION: &str = "2026-10-21";
    let mut h = base_headers();
    if let Some(v) = header_value(&sub.api_key) {
        h.insert("x-api-key", v);
    }
    h.insert(
        "anthropic-version",
        HeaderValue::from_static(ANTHROPIC_VERSION),
    );
    if with_fallback_beta {
        h.insert(
            "anthropic-beta",
            HeaderValue::from_static("server-side-fallback-2026-07-01"),
        );
    }
    h
}

fn gemini_headers(sub: &ResolvedSub) -> HeaderMap {
    let mut h = base_headers();
    if !sub.api_key.is_empty() {
        if let Some(v) = header_value(&sub.api_key) {
            h.insert("x-goog-api-key", v);
        }
    }
    h
}

pub async fn complete(
    sub: &ResolvedSub,
    system: &str,
    user: &str,
    max_tokens: u32,
) -> Result<Completion, LlmError> {
    if sub.model.trim().is_empty() {
        return Err(LlmError::Config("请填写模型名称".to_string()));
    }
    match sub.def.protocol {
        Protocol::OpenAI => openai(sub, system, user, max_tokens).await,
        Protocol::Anthropic => anthropic(sub, system, user, max_tokens).await,
        Protocol::Gemini => gemini(sub, system, user).await,
    }
}

// ───────────────────────────── OpenAI 兼容 ─────────────────────────────

async fn openai(
    sub: &ResolvedSub,
    system: &str,
    user: &str,
    max_tokens: u32,
) -> Result<Completion, LlmError> {
    let url = format!("{}/chat/completions", sub.base_url.trim_end_matches('/'));
    let messages = json!([
        { "role": "system", "content": system },
        { "role": "user", "content": user }
    ]);
    let body =
        json!({ "model": sub.model, "messages": messages.clone(), "max_tokens": max_tokens });
    let (status, text) = send(http().post(&url).headers(bearer_headers(sub)).json(&body)).await?;
    if status == 400 {
        // 部分新模型不接受 max_tokens，去掉后重试一次。
        let minimal = json!({ "model": sub.model, "messages": messages });
        let (s2, t2) = send(
            http()
                .post(&url)
                .headers(bearer_headers(sub))
                .json(&minimal),
        )
        .await?;
        if s2 >= 400 {
            return Err(api_error(s2, &t2));
        }
        return parse_openai(&t2);
    }
    if status >= 400 {
        return Err(api_error(status, &text));
    }
    parse_openai(&text)
}

fn parse_openai(body: &str) -> Result<Completion, LlmError> {
    let v = json_value(body)?;
    let content = v
        .get("choices")
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(|c| {
            c.as_str().map(|s| s.to_string()).or_else(|| {
                c.as_array().map(|arr| {
                    arr.iter()
                        .filter_map(|p| p.get("text").and_then(|t| t.as_str()))
                        .collect::<Vec<_>>()
                        .join("")
                })
            })
        })
        .ok_or_else(|| LlmError::Empty("响应中没有 choices[0].message.content".to_string()))?;
    if content.trim().is_empty() {
        return Err(LlmError::Empty("模型返回了空内容".to_string()));
    }
    let usage = v.get("usage");
    Ok(Completion {
        text: content,
        input_tokens: usage
            .and_then(|u| u.get("prompt_tokens"))
            .and_then(|x| x.as_u64()),
        output_tokens: usage
            .and_then(|u| u.get("completion_tokens"))
            .and_then(|x| x.as_u64()),
    })
}

// ───────────────────────────── Anthropic Messages ─────────────────────────────

/// 支持服务端拒绝回退的模型（官方端点默认开启）。
const FALLBACK_MODELS: &[&str] = &[
    "claude-fable-5-2",
    "claude-fable-5-1",
    "claude-opus-5-5",
    "claude-opus-5",
    "claude-sonnet-5-5",
];
/// 支持 output_config.effort 的模型。
const EFFORT_MODELS: &[&str] = &[
    "claude-fable-5-2",
    "claude-fable-5-1",
    "claude-opus-5-5",
    "claude-opus-5",
    "claude-sonnet-5-5",
    "claude-sonnet-5",
    "claude-haiku-5-5",
];

async fn anthropic(
    sub: &ResolvedSub,
    system: &str,
    user: &str,
    max_tokens: u32,
) -> Result<Completion, LlmError> {
    let url = format!("{}/v1/messages", sub.base_url.trim_end_matches('/'));
    let build = |with_optional: bool| -> (HeaderMap, Value) {
        let mut body = json!({
            "model": sub.model,
            "max_tokens": max_tokens,
            "system": system,
            "messages": [{ "role": "user", "content": user }]
        });
        // 仅在官方端点、且模型支持时附带可选参数；代理/中转站通常不识别这些字段。
        let use_fallback = with_optional
            && sub.base_url.contains("api.anthropic.com")
            && FALLBACK_MODELS.contains(&sub.model.as_str());
        if use_fallback {
            body["fallbacks"] = json!("default");
        }
        if with_optional && EFFORT_MODELS.contains(&sub.model.as_str()) {
            body["output_config"] = json!({ "effort": "medium" });
        }
        (anthropic_headers(sub, use_fallback), body)
    };

    let (headers, body) = build(true);
    let (status, text) = send(http().post(&url).headers(headers).json(&body)).await?;
    if status == 400 {
        // 可选参数不被接受时，退回最小请求体重试一次。
        let (h2, b2) = build(false);
        let (s2, t2) = send(http().post(&url).headers(h2).json(&b2)).await?;
        if s2 >= 400 {
            return Err(api_error(s2, &t2));
        }
        return parse_anthropic(&t2);
    }
    if status >= 400 {
        return Err(api_error(status, &text));
    }
    parse_anthropic(&text)
}

fn parse_anthropic(body: &str) -> Result<Completion, LlmError> {
    let v = json_value(body)?;
    if v.get("stop_reason").and_then(|s| s.as_str()) == Some("refusal") {
        let category = v
            .get("stop_details")
            .and_then(|d| d.get("category"))
            .and_then(|c| c.as_str())
            .unwrap_or("");
        let suffix = if category.is_empty() {
            String::new()
        } else {
            format!("（类别：{}）", category)
        };
        return Err(LlmError::Refusal(format!(
            "模型以安全策略拒绝了本次请求{}",
            suffix
        )));
    }
    let text = v
        .get("content")
        .and_then(|c| c.as_array())
        .map(|arr| {
            arr.iter()
                .filter(|b| b.get("type").and_then(|t| t.as_str()) == Some("text"))
                .filter_map(|b| b.get("text").and_then(|t| t.as_str()))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default();
    if text.trim().is_empty() {
        return Err(LlmError::Empty("模型返回了空内容".to_string()));
    }
    let usage = v.get("usage");
    Ok(Completion {
        text,
        input_tokens: usage
            .and_then(|u| u.get("input_tokens"))
            .and_then(|x| x.as_u64()),
        output_tokens: usage
            .and_then(|u| u.get("output_tokens"))
            .and_then(|x| x.as_u64()),
    })
}

// ───────────────────────────── Gemini ─────────────────────────────

async fn gemini(sub: &ResolvedSub, system: &str, user: &str) -> Result<Completion, LlmError> {
    let url = format!(
        "{}/v1beta/models/{}:generateContent",
        sub.base_url.trim_end_matches('/'),
        sub.model
    );
    let body = json!({
        "systemInstruction": { "parts": [{ "text": system }] },
        "contents": [{ "role": "user", "parts": [{ "text": user }] }],
        "generationConfig": { "responseMimeType": "application/json" }
    });
    let (status, text) = send(http().post(&url).headers(gemini_headers(sub)).json(&body)).await?;
    if status >= 400 {
        return Err(api_error(status, &text));
    }
    let v = json_value(&text)?;
    if let Some(reason) = v
        .get("promptFeedback")
        .and_then(|p| p.get("blockReason"))
        .and_then(|r| r.as_str())
    {
        return Err(LlmError::Refusal(format!(
            "模型以安全策略拒绝了本次请求（{}）",
            reason
        )));
    }
    let out = v
        .get("candidates")
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("content"))
        .and_then(|c| c.get("parts"))
        .and_then(|p| p.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|p| p.get("text").and_then(|t| t.as_str()))
                .collect::<Vec<_>>()
                .join("")
        })
        .unwrap_or_default();
    if out.trim().is_empty() {
        return Err(LlmError::Empty("模型返回了空内容".to_string()));
    }
    let usage = v.get("usageMetadata");
    Ok(Completion {
        text: out,
        input_tokens: usage
            .and_then(|u| u.get("promptTokenCount"))
            .and_then(|x| x.as_u64()),
        output_tokens: usage
            .and_then(|u| u.get("candidatesTokenCount"))
            .and_then(|x| x.as_u64()),
    })
}

// ───────────────────────────── 模型列表 ─────────────────────────────

/// 过滤明显不是对话模型的条目（向量、TTS、图像生成等），避免用户误选。
fn is_chat_model(id: &str) -> bool {
    let lower = id.to_lowercase();
    !["embed", "tts", "whisper", "image", "audio", "rerank", "moderation", "ocr"]
        .iter()
        .any(|k| lower.contains(k))
}

pub async fn list_models(sub: &ResolvedSub) -> Result<Vec<String>, LlmError> {
    let base = sub.base_url.trim_end_matches('/');
    let (url, headers) = match sub.def.protocol {
        Protocol::OpenAI => (format!("{}/models", base), bearer_headers(sub)),
        Protocol::Anthropic => (format!("{}/v1/models", base), anthropic_headers(sub, false)),
        Protocol::Gemini => (format!("{}/v1beta/models", base), gemini_headers(sub)),
    };
    let (status, text) = send(http().get(&url).headers(headers)).await?;
    if status >= 400 {
        return Err(api_error(status, &text));
    }
    let v = json_value(&text)?;
    let mut out: Vec<String> = Vec::new();
    if sub.def.protocol == Protocol::Gemini {
        if let Some(arr) = v.get("models").and_then(|m| m.as_array()) {
            for m in arr {
                let supported = m
                    .get("supportedGenerationMethods")
                    .and_then(|s| s.as_array())
                    .map(|a| a.iter().any(|x| x.as_str() == Some("generateContent")))
                    .unwrap_or(true);
                if supported {
                    if let Some(name) = m.get("name").and_then(|n| n.as_str()) {
                        out.push(name.trim_start_matches("models/").to_string());
                    }
                }
            }
        }
    } else if let Some(arr) = v.get("data").and_then(|d| d.as_array()) {
        for m in arr {
            if let Some(id) = m.get("id").and_then(|n| n.as_str()) {
                if is_chat_model(id) {
                    out.push(id.to_string());
                }
            }
        }
    }
    out.sort();
    out.dedup();
    Ok(out)
}
