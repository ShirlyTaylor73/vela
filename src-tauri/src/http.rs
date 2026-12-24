//! Shared HTTP client and error messages for the translation services.

use std::cmp::Reverse;
use std::net::IpAddr;
use std::sync::LazyLock;

use reqwest::{Client, ClientBuilder, Response, StatusCode, Url};
use serde_json::Value;

pub static CLIENT: LazyLock<Client> =
    LazyLock::new(|| builder().build().expect("reqwest client"));
/// Ignores the system proxy.
static DIRECT: LazyLock<Client> =
    LazyLock::new(|| builder().no_proxy().build().expect("reqwest client"));

fn builder() -> ClientBuilder {
    Client::builder().user_agent("Mozilla/5.0 Vela")
}

/// The client for a user-supplied address. reqwest does not read the exceptions
/// of the macOS system proxy, so without this a proxy would also get requests
/// for this computer, such as those to Ollama.
pub fn client_for(url: &str) -> &'static Client {
    let nearby = Url::parse(url).is_ok_and(|url| is_nearby(url.host_str().unwrap_or("")));
    if nearby { &DIRECT } else { &CLIENT }
}

/// Whether a host is this computer.
pub fn is_loopback(host: &str) -> bool {
    host == "localhost" || ip(host).is_some_and(|ip| ip.is_loopback())
}

/// Whether a host is this computer or on the local network.
fn is_nearby(host: &str) -> bool {
    is_loopback(host)
        || host.ends_with(".local")
        || matches!(ip(host), Some(IpAddr::V4(ip)) if ip.is_private() || ip.is_link_local())
}

fn ip(host: &str) -> Option<IpAddr> {
    host.trim_matches(['[', ']']).parse().ok()
}

/// Describe a request that got no answer.
pub fn send_error(err: reqwest::Error, secrets: &[&str]) -> String {
    let host = err.url().and_then(|url| url.host_str()).unwrap_or("服务").to_string();
    if err.is_timeout() {
        format!("{host} 响应超时，请稍后再试。")
    } else if err.is_connect() {
        format!("无法连接到 {host}，请检查网络和地址。")
    } else {
        redact(err.without_url().to_string(), secrets)
    }
}

/// Turn an error status into a message.
pub async fn check(response: Response, secrets: &[&str]) -> Result<Response, String> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    let bytes = response.bytes().await.unwrap_or_default();
    let end = bytes.len().min(8 * 1024);
    Err(status_error(status, &String::from_utf8_lossy(&bytes[..end]), secrets))
}

fn status_error(status: StatusCode, body: &str, secrets: &[&str]) -> String {
    let json = serde_json::from_str::<Value>(body).unwrap_or_default();
    let message = json["error"]["message"]
        .as_str()
        .or(json["message"].as_str())
        .unwrap_or(body);
    let detail = truncate_chars(&redact(message.to_string(), secrets), 180);
    let hint = match status.as_u16() {
        401 | 403 => "Key 无效、没有填写或没有权限。",
        404 => "找不到接口或模型，请检查地址和模型。",
        429 => "请求太频繁或额度已用完。",
        _ => "",
    };
    format!("{hint}HTTP {} {detail}", status.as_u16()).trim().to_string()
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    let mut flattened = String::new();
    for ch in text.chars() {
        if ch.is_control() {
            if !flattened.ends_with(' ') {
                flattened.push(' ');
            }
        } else {
            flattened.push(ch);
        }
    }
    let short: String = flattened.trim().chars().take(max_chars).collect();
    short.trim().to_string()
}

/// Remove API keys from a message.
pub fn redact(message: String, secrets: &[&str]) -> String {
    if message.is_empty() {
        return message;
    }
    let mut needles = Vec::new();
    for secret in secrets {
        if secret.is_empty() {
            continue;
        }
        needles.push((*secret).to_string());
        let encoded = urlencoding::encode(secret);
        if encoded.as_ref() != *secret {
            needles.push(encoded.into_owned());
        }
    }
    needles.sort_by_key(|needle| Reverse(needle.len()));
    let mut out = message;
    for needle in &needles {
        out = out.replace(needle, "[redacted]");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_addresses_bypass_the_proxy() {
        for host in ["localhost", "127.0.0.1", "[::1]", "192.168.1.9", "nas.local"] {
            assert!(is_nearby(host), "{host}");
        }
        for host in ["api.openai.com", "8.8.8.8", "localhost.example.com"] {
            assert!(!is_nearby(host), "{host}");
        }
    }

    #[test]
    fn status_errors_explain_and_hide_keys() {
        let body = r#"{"error":{"message":"Incorrect API key provided: sk-secret."}}"#;
        let message = status_error(StatusCode::UNAUTHORIZED, body, &["sk-secret"]);
        assert_eq!(
            message,
            "Key 无效、没有填写或没有权限。HTTP 401 Incorrect API key provided: [redacted]."
        );
        assert_eq!(status_error(StatusCode::BAD_GATEWAY, "", &[]), "HTTP 502");
    }
}
