//! Client for AI services. A service is described by its interface (`Kind`),
//! address, key and model, not by its vendor. Every request is one user
//! message with a streamed answer.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::LazyLock;
use std::time::Duration;

use futures_util::StreamExt;
use reqwest::{RequestBuilder, Url};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::sync::watch;

use crate::http;

/// `Err` value of a request that a newer one replaced.
pub const CANCELLED: &str = "cancelled";
/// Id of the built-in service.
pub const FREE: &str = "free";

/// Third-party gateways know this version, and Anthropic still accepts it.
const ANTHROPIC_VERSION: &str = "2023-06-01";
/// Anthropic requires a limit, and the model's thinking counts toward it.
const ANTHROPIC_MAX_TOKENS: u32 = 16_000;

static GENERATION: AtomicU64 = AtomicU64::new(1);
static CANCEL_TX: LazyLock<watch::Sender<u64>> = LazyLock::new(|| watch::channel(1).0);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Openai,
    Responses,
    Anthropic,
    Gemini,
    Ollama,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Openai => "OpenAI 兼容",
            Kind::Responses => "OpenAI Responses",
            Kind::Anthropic => "Anthropic",
            Kind::Gemini => "Google Gemini",
            Kind::Ollama => "Ollama",
        }
    }

    fn default_url(self) -> &'static str {
        match self {
            Kind::Openai | Kind::Responses => "https://api.openai.com/v1",
            Kind::Anthropic => "https://api.anthropic.com",
            Kind::Gemini => "https://generativelanguage.googleapis.com/v1beta",
            Kind::Ollama => "http://localhost:11434",
        }
    }
}

/// One configured service. The key lives in `platform::secrets` under `id` and
/// is never serialized; the frontend only sees `has_key`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    pub kind: Kind,
    #[serde(default)]
    pub base_url: String,
    #[serde(default)]
    pub model: String,
    #[serde(skip)]
    pub key: String,
    #[serde(default, skip_deserializing)]
    pub has_key: bool,
}

impl Profile {
    pub fn new(id: &str, name: &str, kind: Kind, base_url: &str, model: &str) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind,
            base_url: base_url.into(),
            model: model.into(),
            key: String::new(),
            has_key: false,
        }
    }

    /// Bilibili's public Index-Translate service; it needs no key. The 9B model
    /// is the fast one that also polishes: 2B turns Chinese into English there.
    pub fn free() -> Self {
        Self::new(
            FREE,
            "免费",
            Kind::Openai,
            "https://index-translate.bilibili.com/v1",
            "Index-Translate-9B",
        )
    }

    pub fn local_ollama(id: &str, model: &str) -> Self {
        Self::new(id, "Ollama", Kind::Ollama, Kind::Ollama.default_url(), model)
    }

    /// Clean up what the user typed, or say what is wrong with it.
    pub fn cleaned(mut self) -> Result<Self, String> {
        self.base_url = clean_base_url(self.kind, &self.base_url);
        let valid = Url::parse(&self.base_url)
            .is_ok_and(|url| matches!(url.scheme(), "http" | "https") && url.has_host());
        if !valid {
            return Err("地址格式不对。例如：https://api.deepseek.com/v1。".into());
        }
        let model = self.model.trim();
        self.model = model.strip_prefix("models/").unwrap_or(model).to_string();
        if self.model.is_empty() && self.kind != Kind::Ollama {
            return Err("还没有填写模型。".into());
        }
        self.name = self.name.trim().chars().take(40).collect();
        if self.name.is_empty() {
            self.name = self.kind.label().into();
        }
        Ok(self)
    }

    /// Whether text sent to this service stays on this computer.
    pub fn is_local(&self) -> bool {
        self.kind == Kind::Ollama
            && Url::parse(&self.base_url)
                .is_ok_and(|url| http::is_loopback(url.host_str().unwrap_or("")))
    }

    fn authorize(&self, request: RequestBuilder) -> RequestBuilder {
        let request = match self.kind {
            Kind::Anthropic => request.header("anthropic-version", ANTHROPIC_VERSION),
            _ => request,
        };
        if self.key.is_empty() {
            return request;
        }
        match self.kind {
            Kind::Openai | Kind::Responses => request.bearer_auth(&self.key),
            Kind::Anthropic => request.header("x-api-key", &self.key),
            Kind::Gemini => request.header("x-goog-api-key", &self.key),
            Kind::Ollama => request,
        }
    }

    fn chat_request(&self, model: &str, prompt: &str) -> RequestBuilder {
        let base = &self.base_url;
        let messages = json!([{ "role": "user", "content": prompt }]);
        let (url, body) = match self.kind {
            Kind::Openai => (
                format!("{base}/chat/completions"),
                json!({ "model": model, "stream": true, "messages": messages }),
            ),
            Kind::Ollama => (
                format!("{base}/v1/chat/completions"),
                json!({ "model": model, "stream": true, "messages": messages }),
            ),
            // Responses are kept on the server unless `store` is false.
            Kind::Responses => (
                format!("{base}/responses"),
                json!({ "model": model, "stream": true, "store": false, "input": prompt }),
            ),
            Kind::Anthropic => (
                format!("{base}/v1/messages"),
                json!({
                    "model": model,
                    "stream": true,
                    "max_tokens": ANTHROPIC_MAX_TOKENS,
                    "messages": messages,
                }),
            ),
            Kind::Gemini => (
                format!("{base}/models/{model}:streamGenerateContent?alt=sse"),
                json!({ "contents": [{ "role": "user", "parts": [{ "text": prompt }] }] }),
            ),
        };
        self.authorize(http::client_for(base).post(url).json(&body))
    }

    fn models_request(&self) -> RequestBuilder {
        let base = &self.base_url;
        let url = match self.kind {
            Kind::Openai | Kind::Responses => format!("{base}/models"),
            Kind::Anthropic => format!("{base}/v1/models?limit=1000"),
            Kind::Gemini => format!("{base}/models?pageSize=1000"),
            Kind::Ollama => format!("{base}/api/tags"),
        };
        self.authorize(http::client_for(base).get(url))
    }
}

/// Accept what people paste: a bare host, a trailing slash, or the full request
/// address from a vendor's documentation.
fn clean_base_url(kind: Kind, raw: &str) -> String {
    let raw = raw.trim();
    if raw.is_empty() {
        return kind.default_url().into();
    }
    let mut url = if raw.contains("://") {
        raw.to_string()
    } else if raw.starts_with("localhost") || raw.starts_with("127.") {
        format!("http://{raw}")
    } else {
        format!("https://{raw}")
    };
    if kind == Kind::Gemini
        && let Some(at) = url.find("/models/")
    {
        url.truncate(at);
    }
    let endings: &[&str] = match kind {
        Kind::Openai | Kind::Responses => &["/chat/completions", "/responses", "/models"],
        Kind::Anthropic => &["/messages", "/models", "/v1"],
        Kind::Gemini => &["/models"],
        Kind::Ollama => &["/chat/completions", "/chat", "/generate", "/tags", "/v1", "/api"],
    };
    let mut url = url.trim_end_matches('/');
    for ending in endings {
        url = url.strip_suffix(ending).unwrap_or(url).trim_end_matches('/');
    }
    let bare_host = url.split_once("://").is_some_and(|(_, rest)| !rest.contains('/'));
    match kind {
        Kind::Openai | Kind::Responses if bare_host => format!("{url}/v1"),
        Kind::Gemini if bare_host => format!("{url}/v1beta"),
        _ => url.into(),
    }
}

/// Stop the request that is running, if any. Returns the number the next
/// request goes by.
pub fn cancel() -> u64 {
    let next = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let _ = CANCEL_TX.send(next);
    next
}

/// Send one prompt. `on_chunk` gets the whole answer so far, each time it grows.
/// A new call cancels the one before it.
pub async fn chat(
    profile: &Profile,
    prompt: &str,
    on_chunk: &(dyn Fn(String) + Send + Sync),
) -> Result<String, String> {
    let generation = cancel();
    let mut cancelled = CANCEL_TX.subscribe();
    let work = async {
        let model = match profile.model.as_str() {
            "" => first_model(profile).await?,
            model => model.to_string(),
        };
        // A local model may have to load first, which can take minutes.
        let timeout = if profile.kind == Kind::Ollama { 300 } else { 90 };
        let secrets = [profile.key.as_str()];
        let response = profile
            .chat_request(&model, prompt)
            .timeout(Duration::from_secs(timeout))
            .send()
            .await
            .map_err(|err| http::send_error(err, &secrets))?;
        let response = http::check(response, &secrets).await?;
        let mut answer = Answer::new(profile.kind);
        let mut stream = response.bytes_stream();
        while let Some(bytes) = stream.next().await {
            let bytes = bytes.map_err(|err| http::send_error(err, &secrets))?;
            let grew = answer
                .push(&bytes)
                .map_err(|err| http::redact(err, &secrets))?;
            if grew {
                on_chunk(answer.text.clone());
            }
        }
        answer.finish().map_err(|err| http::redact(err, &secrets))
    };
    tokio::select! {
        biased;
        _ = cancelled.wait_for(|now| *now > generation) => Err(CANCELLED.into()),
        result = work => result,
    }
}

async fn first_model(profile: &Profile) -> Result<String, String> {
    list_models(profile)
        .await?
        .into_iter()
        .next()
        .ok_or_else(|| "Ollama 已连接，但还没有任何模型。请先 `ollama pull` 拉取。".into())
}

/// Names of the models this service offers.
pub async fn list_models(profile: &Profile) -> Result<Vec<String>, String> {
    let secrets = [profile.key.as_str()];
    let response = profile
        .models_request()
        .timeout(Duration::from_secs(if profile.is_local() { 3 } else { 15 }))
        .send()
        .await
        .map_err(|err| match profile.kind {
            Kind::Ollama => "未检测到 Ollama。请确认已安装并运行。".to_string(),
            _ => http::send_error(err, &secrets),
        })?;
    let body: Value = http::check(response, &secrets)
        .await?
        .json()
        .await
        .map_err(|_| "服务返回的模型列表无法识别，请手动填写模型。".to_string())?;
    Ok(model_names(profile.kind, &body))
}

fn model_names(kind: Kind, body: &Value) -> Vec<String> {
    let (list, field) = match kind {
        Kind::Gemini | Kind::Ollama => ("models", "name"),
        _ => ("data", "id"),
    };
    let can_chat = |model: &&Value| {
        model["supportedGenerationMethods"]
            .as_array()
            .is_none_or(|methods| methods.iter().any(|m| m == "generateContent"))
    };
    let models = body[list].as_array().map(Vec::as_slice).unwrap_or_default();
    models
        .iter()
        .filter(can_chat)
        .filter_map(|model| model[field].as_str())
        .map(|name| name.strip_prefix("models/").unwrap_or(name).to_string())
        .collect()
}

/// Collects a streamed answer. Services that ignore `stream` and send one plain
/// JSON body work too.
struct Answer {
    kind: Kind,
    text: String,
    refused: bool,
    /// Bytes after the last line break: a character may be split between chunks.
    pending: Vec<u8>,
    /// Lines that are not server-sent events.
    plain: String,
}

impl Answer {
    fn new(kind: Kind) -> Self {
        Self {
            kind,
            text: String::new(),
            refused: false,
            pending: Vec::new(),
            plain: String::new(),
        }
    }

    /// Returns whether the answer grew.
    fn push(&mut self, bytes: &[u8]) -> Result<bool, String> {
        let before = self.text.len();
        self.pending.extend_from_slice(bytes);
        while let Some(end) = self.pending.iter().position(|byte| *byte == b'\n') {
            let line: Vec<u8> = self.pending.drain(..=end).collect();
            self.line(&line)?;
        }
        Ok(self.text.len() > before)
    }

    fn line(&mut self, line: &[u8]) -> Result<(), String> {
        let line = String::from_utf8_lossy(line);
        let line = line.trim();
        match line.strip_prefix("data:") {
            Some(data) => match serde_json::from_str(data.trim()) {
                Ok(event) => self.event(&event),
                Err(_) => Ok(()),
            },
            None => {
                self.plain.push_str(line);
                Ok(())
            }
        }
    }

    fn event(&mut self, event: &Value) -> Result<(), String> {
        if let Some(message) = error_in(event) {
            return Err(format!("AI 服务返回错误：{message}"));
        }
        self.text.push_str(&text_in(self.kind, event));
        self.refused |= is_refusal(self.kind, event);
        Ok(())
    }

    fn finish(mut self) -> Result<String, String> {
        let rest = std::mem::take(&mut self.pending);
        self.line(&rest)?;
        if self.text.is_empty()
            && let Ok(body) = serde_json::from_str(&self.plain)
        {
            self.event(&body)?;
        }
        if self.refused {
            return Err("模型拒绝处理这段文字。请换一个 AI 引擎。".into());
        }
        let text = self.text.trim().trim_matches('"').trim();
        if text.is_empty() {
            return Err("AI 没有返回内容。".into());
        }
        Ok(text.into())
    }
}

fn error_in(event: &Value) -> Option<&str> {
    let error = match event["type"].as_str() {
        Some("response.failed") => &event["response"]["error"],
        Some("error") if event["error"].is_null() => event,
        _ => &event["error"],
    };
    match error {
        Value::Null => None,
        Value::String(message) => Some(message),
        error => Some(error["message"].as_str().unwrap_or("未知错误")),
    }
}

/// The answer text in a stream event or in a complete, unstreamed body.
fn text_in(kind: Kind, event: &Value) -> String {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    // Text of the parts of one type.
    let join = |parts: &Value, wanted: &str| -> String {
        let parts = parts.as_array().map(Vec::as_slice).unwrap_or_default();
        parts
            .iter()
            .filter(|part| part["type"] == wanted)
            .filter_map(|part| part["text"].as_str())
            .collect()
    };
    match kind {
        Kind::Openai | Kind::Ollama => {
            let choice = &event["choices"][0];
            let delta = text(&choice["delta"]["content"]);
            if delta.is_empty() {
                text(&choice["message"]["content"])
            } else {
                delta
            }
        }
        Kind::Responses => match event["type"].as_str() {
            Some("response.output_text.delta") => text(&event["delta"]),
            Some(_) => String::new(),
            None => {
                let items = event["output"].as_array().map(Vec::as_slice).unwrap_or_default();
                items
                    .iter()
                    .map(|item| join(&item["content"], "output_text"))
                    .collect()
            }
        },
        Kind::Anthropic => {
            if event["delta"]["type"] == "text_delta" {
                text(&event["delta"]["text"])
            } else {
                join(&event["content"], "text")
            }
        }
        Kind::Gemini => {
            let parts = event["candidates"][0]["content"]["parts"].as_array();
            parts
                .map(Vec::as_slice)
                .unwrap_or_default()
                .iter()
                .filter(|part| part["thought"] != true)
                .filter_map(|part| part["text"].as_str())
                .collect()
        }
    }
}

fn is_refusal(kind: Kind, event: &Value) -> bool {
    match kind {
        Kind::Openai | Kind::Ollama => event["choices"][0]["finish_reason"] == "content_filter",
        Kind::Responses => event["type"] == "response.refusal.delta",
        Kind::Anthropic => {
            event["delta"]["stop_reason"] == "refusal" || event["stop_reason"] == "refusal"
        }
        Kind::Gemini => {
            event["promptFeedback"]["blockReason"].is_string()
                || matches!(
                    event["candidates"][0]["finishReason"].as_str(),
                    Some("SAFETY" | "PROHIBITED_CONTENT" | "BLOCKLIST")
                )
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::sync::Mutex;

    use super::*;

    /// `cancel` is global, so tests that send requests must not overlap.
    static ONE_AT_A_TIME: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

    fn cleaned(kind: Kind, url: &str) -> String {
        clean_base_url(kind, url)
    }

    #[test]
    fn pasted_addresses_are_accepted() {
        for url in [
            "https://api.deepseek.com",
            "api.deepseek.com/",
            "https://api.deepseek.com/v1/",
            "https://api.deepseek.com/v1/chat/completions",
        ] {
            assert_eq!(cleaned(Kind::Openai, url), "https://api.deepseek.com/v1", "{url}");
        }
        assert_eq!(
            cleaned(Kind::Openai, "https://open.bigmodel.cn/api/paas/v4"),
            "https://open.bigmodel.cn/api/paas/v4"
        );
        for url in [
            "https://api.deepseek.com/anthropic",
            "https://api.deepseek.com/anthropic/v1/messages",
        ] {
            assert_eq!(cleaned(Kind::Anthropic, url), "https://api.deepseek.com/anthropic");
        }
        assert_eq!(
            cleaned(
                Kind::Gemini,
                "https://generativelanguage.googleapis.com/v1beta/models/x:generateContent"
            ),
            Kind::Gemini.default_url()
        );
        for url in ["", "localhost:11434", "http://localhost:11434/v1", "http://localhost:11434/api/chat"] {
            assert_eq!(cleaned(Kind::Ollama, url), "http://localhost:11434", "{url}");
        }
    }

    #[test]
    fn bad_profiles_are_rejected() {
        let profile = |url: &str, model: &str| Profile::new("ai-1", "", Kind::Openai, url, model).cleaned();
        assert!(profile("ftp://example.com", "m").is_err());
        assert!(profile("https://", "m").is_err());
        assert!(profile("https://example.com", " ").is_err());
        assert_eq!(profile("https://example.com", "m").unwrap().name, "OpenAI 兼容");
    }

    #[test]
    fn only_loopback_ollama_is_local() {
        let ollama = |url: &str| Profile::new("x", "", Kind::Ollama, url, "").is_local();
        assert!(ollama("http://localhost:11434"));
        assert!(ollama("http://127.0.0.1:1"));
        assert!(ollama("http://[::1]:11434"));
        assert!(!ollama("http://192.168.1.9:11434"));
        assert!(!ollama("http://localhost.example.com"));
        assert!(!Profile::new("x", "", Kind::Openai, "http://localhost:1234/v1", "m").is_local());
    }

    /// Feed `body` one byte at a time, so every character is split.
    fn read(kind: Kind, body: &str) -> Result<String, String> {
        let mut answer = Answer::new(kind);
        for byte in body.as_bytes() {
            answer.push(&[*byte])?;
        }
        answer.finish()
    }

    const OPENAI: &str = "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"想\"}}]}\n\n\
        data: {\"choices\":[{\"delta\":{\"content\":\"你\"}}]}\r\n\r\n\
        data: {\"choices\":[{\"delta\":{\"content\":\"好\"},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n";
    const RESPONSES: &str = "event: response.created\ndata: {\"type\":\"response.created\",\"response\":{\"error\":null}}\n\n\
        data: {\"type\":\"response.reasoning_summary_text.delta\",\"delta\":\"想\"}\n\n\
        data: {\"type\":\"response.output_text.delta\",\"delta\":\"你好\"}\n\n\
        data: {\"type\":\"response.output_text.done\",\"text\":\"你好\"}\n\n\
        data: {\"type\":\"response.completed\",\"response\":{\"output\":[{\"content\":[{\"type\":\"output_text\",\"text\":\"你好\"}]}]}}\n\n";
    const ANTHROPIC: &str = "event: message_start\ndata: {\"type\":\"message_start\",\"message\":{\"content\":[]}}\n\n\
        data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"thinking_delta\",\"thinking\":\"想\"}}\n\n\
        data: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"text_delta\",\"text\":\"你好\"}}\n\n\
        data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"}}\n\n";
    const GEMINI: &str = "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"想\",\"thought\":true},{\"text\":\"你\"}]}}]}\r\n\r\n\
        data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"好\"}]},\"finishReason\":\"STOP\"}]}\r\n\r\n";

    #[test]
    fn streams_of_every_kind_are_read() {
        for (kind, body) in [
            (Kind::Openai, OPENAI),
            (Kind::Responses, RESPONSES),
            (Kind::Anthropic, ANTHROPIC),
            (Kind::Gemini, GEMINI),
        ] {
            assert_eq!(read(kind, body).as_deref(), Ok("你好"), "{kind:?}");
        }
    }

    #[test]
    fn unstreamed_bodies_are_read() {
        for (kind, body) in [
            (Kind::Openai, r#"{"choices":[{"message":{"content":"你好"}}]}"#),
            (
                Kind::Responses,
                r#"{"output":[{"type":"reasoning"},{"content":[{"type":"output_text","text":"你好"}]}]}"#,
            ),
            (Kind::Anthropic, "{\n  \"type\": \"message\",\n  \"content\": [{\"type\":\"text\",\"text\":\"你好\"}]\n}"),
        ] {
            assert_eq!(read(kind, body).as_deref(), Ok("你好"), "{kind:?}");
        }
    }

    #[test]
    fn errors_and_refusals_in_a_stream_are_reported() {
        for (kind, body) in [
            (Kind::Openai, r#"data: {"error":{"message":"overloaded"}}"#),
            (Kind::Responses, r#"data: {"type":"error","message":"overloaded"}"#),
            (
                Kind::Responses,
                r#"data: {"type":"response.failed","response":{"error":{"message":"overloaded"}}}"#,
            ),
            (Kind::Anthropic, r#"data: {"type":"error","error":{"message":"overloaded"}}"#),
        ] {
            assert!(read(kind, body).unwrap_err().contains("overloaded"), "{body}");
        }
        for (kind, body) in [
            (Kind::Anthropic, r#"data: {"type":"message_delta","delta":{"stop_reason":"refusal"}}"#),
            (Kind::Gemini, r#"data: {"promptFeedback":{"blockReason":"SAFETY"}}"#),
        ] {
            assert!(read(kind, body).unwrap_err().contains("拒绝"), "{body}");
        }
    }

    #[test]
    fn model_lists_are_read() {
        let gemini = json!({ "models": [
            { "name": "models/gemini-x", "supportedGenerationMethods": ["generateContent"] },
            { "name": "models/embedding", "supportedGenerationMethods": ["embedContent"] },
        ]});
        assert_eq!(model_names(Kind::Gemini, &gemini), ["gemini-x"]);
        assert_eq!(model_names(Kind::Anthropic, &json!({ "data": [{ "id": "a" }] })), ["a"]);
        assert_eq!(model_names(Kind::Ollama, &json!({ "models": [{ "name": "b:1" }] })), ["b:1"]);
    }

    /// Answer one request with `body` and return what was sent.
    fn serve(body: &'static str) -> (String, std::thread::JoinHandle<(String, Value)>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(socket.try_clone().unwrap());
            let mut head = String::new();
            while !head.ends_with("\r\n\r\n") {
                reader.read_line(&mut head).unwrap();
            }
            let head = head.to_lowercase();
            let length = head.split("content-length: ").nth(1).unwrap();
            let length = length.split("\r\n").next().unwrap().parse().unwrap();
            let mut sent = vec![0; length];
            reader.read_exact(&mut sent).unwrap();
            write!(socket, "HTTP/1.1 200 OK\r\nconnection: close\r\n\r\n{body}").unwrap();
            (head, serde_json::from_slice(&sent).unwrap())
        });
        (address, server)
    }

    #[tokio::test]
    async fn requests_match_each_interface() {
        let _guard = ONE_AT_A_TIME.lock().await;
        for (kind, base, stream, path, auth, prompt_at) in [
            (Kind::Openai, "/v1", OPENAI, "/v1/chat/completions", "authorization: bearer sk", "/messages/0/content"),
            (Kind::Responses, "/v1", RESPONSES, "/v1/responses", "authorization: bearer sk", "/input"),
            (Kind::Anthropic, "", ANTHROPIC, "/v1/messages", "x-api-key: sk", "/messages/0/content"),
            (
                Kind::Gemini,
                "/v1beta",
                GEMINI,
                "/v1beta/models/m:streamgeneratecontent?alt=sse",
                "x-goog-api-key: sk",
                "/contents/0/parts/0/text",
            ),
            (Kind::Ollama, "", OPENAI, "/v1/chat/completions", "content-type: application/json", "/messages/0/content"),
        ] {
            let (address, server) = serve(stream);
            let mut profile = Profile::new("ai-1", "", kind, &format!("{address}{base}"), "m");
            profile.key = "sk".into();
            let last = Mutex::new(String::new());
            let answer = chat(&profile, "hi", &|text| *last.lock().unwrap() = text).await;
            assert_eq!(answer.as_deref(), Ok("你好"), "{kind:?}");
            let (head, body) = server.join().unwrap();
            assert_eq!(*last.lock().unwrap(), "你好");
            assert!(head.starts_with(&format!("post {path} http")), "{head}");
            assert!(head.contains(auth), "{head}");
            assert_eq!(body.pointer(prompt_at), Some(&json!("hi")), "{body}");
        }
    }

    #[tokio::test]
    async fn a_new_request_cancels_the_running_one() {
        let _guard = ONE_AT_A_TIME.lock().await;
        // Accepts the connection but never answers.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1", listener.local_addr().unwrap());
        let profile = Profile::new("ai-1", "", Kind::Openai, &url, "m");
        let running = chat(&profile, "hi", &|_| {});
        let newer = async {
            tokio::time::sleep(Duration::from_millis(50)).await;
            cancel();
        };
        let (result, ()) = tokio::join!(running, newer);
        assert_eq!(result, Err(CANCELLED.to_string()));
    }
}
