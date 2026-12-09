use serde_json::Value;

use super::{redact_secret, AiUsageAdapter, AiUsageSnapshotDraft, BillingMode, SyncStatus};

pub struct OpenAiAdapter {
    base_url: String,
}

impl OpenAiAdapter {
    pub fn new(base_url: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into(),
        }
    }
}

pub struct DeepSeekAdapter {
    base_url: String,
}

impl DeepSeekAdapter {
    pub fn new(base_url: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into(),
        }
    }
}

pub struct ProbeOnlyAdapter {
    id: &'static str,
    display_label: &'static str,
    console: &'static str,
    probe_url: &'static str,
    header_mode: ProbeHeaderMode,
}

#[derive(Clone, Copy)]
enum ProbeHeaderMode {
    Bearer,
    Anthropic,
    GeminiKey,
}

fn unsupported_draft(msg: &str) -> AiUsageSnapshotDraft {
    AiUsageSnapshotDraft {
        billing_mode: BillingMode::Unsupported,
        used_amount: None,
        remaining_amount: None,
        total_amount: None,
        unit: None,
        sync_status: SyncStatus::Unsupported,
        error_message: Some(msg.to_string()),
    }
}

fn error_draft(msg: String, secret: &str) -> AiUsageSnapshotDraft {
    AiUsageSnapshotDraft {
        billing_mode: BillingMode::Unsupported,
        used_amount: None,
        remaining_amount: None,
        total_amount: None,
        unit: None,
        sync_status: SyncStatus::Error,
        error_message: Some(redact_secret(&msg, secret)),
    }
}

#[async_trait::async_trait]
impl AiUsageAdapter for DeepSeekAdapter {
    fn platform_id(&self) -> &'static str {
        "deepseek"
    }

    fn label(&self) -> &'static str {
        "DeepSeek"
    }

    fn console_url(&self) -> &'static str {
        "https://platform.deepseek.com/usage"
    }

    async fn fetch_usage(
        &self,
        client: &reqwest::Client,
        api_key: &str,
        _manual_note: Option<&str>,
    ) -> AiUsageSnapshotDraft {
        let url = format!("{}/user/balance", self.base_url.trim_end_matches('/'));
        let resp = match client.get(&url).bearer_auth(api_key).send().await {
            Ok(r) => r,
            Err(e) => {
                let kind = if e.is_timeout() {
                    "请求超时（10s）"
                } else {
                    "网络不可达"
                };
                return error_draft(format!("DeepSeek 同步失败：{}", kind), api_key);
            }
        };

        let status = resp.status();
        if status.as_u16() == 401 {
            return error_draft("DeepSeek API Key 无效或已过期（401）。".to_string(), api_key);
        }
        if status.as_u16() == 403 {
            return unsupported_draft("当前 Key 无余额查询权限，支持手动记录额度。");
        }
        if !status.is_success() {
            return error_draft(format!("DeepSeek 接口返回状态码 {}", status.as_u16()), api_key);
        }

        let body: Value = match resp.json().await {
            Ok(v) => v,
            Err(e) => return error_draft(format!("DeepSeek 响应解析失败：{}", e), api_key),
        };

        let balance_info = body
            .get("balance_infos")
            .and_then(|v| v.as_array())
            .and_then(|arr| arr.first());

        let remaining = balance_info
            .and_then(|b| b.get("total_balance"))
            .and_then(|v| {
                v.as_f64()
                    .or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok()))
            });
        let currency = balance_info
            .and_then(|b| b.get("currency"))
            .and_then(|v| v.as_str())
            .unwrap_or("CNY")
            .to_string();

        AiUsageSnapshotDraft {
            billing_mode: BillingMode::Balance,
            used_amount: None,
            remaining_amount: remaining,
            total_amount: None,
            unit: Some(currency),
            sync_status: SyncStatus::Success,
            error_message: None,
        }
    }
}

#[async_trait::async_trait]
impl AiUsageAdapter for OpenAiAdapter {
    fn platform_id(&self) -> &'static str {
        "openai"
    }

    fn label(&self) -> &'static str {
        "OpenAI"
    }

    fn console_url(&self) -> &'static str {
        "https://platform.openai.com/usage"
    }

    async fn fetch_usage(
        &self,
        client: &reqwest::Client,
        api_key: &str,
        _manual_note: Option<&str>,
    ) -> AiUsageSnapshotDraft {
        let url = format!(
            "{}/v1/dashboard/billing/credit_grants",
            self.base_url.trim_end_matches('/')
        );
        let resp = match client.get(&url).bearer_auth(api_key).send().await {
            Ok(r) => r,
            Err(e) => {
                let kind = if e.is_timeout() {
                    "请求超时（10s）"
                } else {
                    "网络不可达"
                };
                return error_draft(format!("OpenAI 同步失败：{}", kind), api_key);
            }
        };

        let status = resp.status();
        if status.as_u16() == 401 {
            return error_draft("OpenAI API Key 无效或已过期（401）。".to_string(), api_key);
        }
        if status.as_u16() == 403 || status.as_u16() == 404 {
            return unsupported_draft("当前 Key 无余额查询权限，支持手动记录额度。");
        }
        if !status.is_success() {
            return error_draft(format!("OpenAI 接口返回状态码 {}", status.as_u16()), api_key);
        }

        let body: Value = match resp.json().await {
            Ok(v) => v,
            Err(e) => return error_draft(format!("OpenAI 响应解析失败：{}", e), api_key),
        };

        let total = body.get("total_granted").and_then(|v| v.as_f64());
        let used = body.get("total_used").and_then(|v| v.as_f64());
        let remaining = body.get("total_available").and_then(|v| v.as_f64());

        if total.is_none() && remaining.is_none() {
            return unsupported_draft("当前 Key 无余额查询权限，支持手动记录额度。");
        }

        AiUsageSnapshotDraft {
            billing_mode: BillingMode::Balance,
            used_amount: used,
            remaining_amount: remaining,
            total_amount: total,
            unit: Some("USD".to_string()),
            sync_status: SyncStatus::Success,
            error_message: None,
        }
    }
}

#[async_trait::async_trait]
impl AiUsageAdapter for ProbeOnlyAdapter {
    fn platform_id(&self) -> &'static str {
        self.id
    }

    fn label(&self) -> &'static str {
        self.display_label
    }

    fn console_url(&self) -> &'static str {
        self.console
    }

    async fn fetch_usage(
        &self,
        client: &reqwest::Client,
        api_key: &str,
        _manual_note: Option<&str>,
    ) -> AiUsageSnapshotDraft {
        let mut req = client.get(self.probe_url);
        req = match self.header_mode {
            ProbeHeaderMode::Bearer => req.bearer_auth(api_key),
            ProbeHeaderMode::Anthropic => req
                .header("x-api-key", api_key)
                .header("anthropic-version", "2023-06-01"),
            ProbeHeaderMode::GeminiKey => req.header("x-goog-api-key", api_key),
        };

        match req.send().await {
            Ok(resp) => {
                let code = resp.status().as_u16();
                if code == 401 {
                    return error_draft(
                        format!("{} API Key 无效或无权限（401）。", self.display_label),
                        api_key,
                    );
                }
                unsupported_draft(&format!(
                    "{} 未开放公开余额查询 API（连通性状态 {}），请手动记录或前往控制台查看。",
                    self.display_label, code
                ))
            }
            Err(_) => unsupported_draft(&format!(
                "{} 未开放公开余额查询 API，请手动记录或前往控制台查看。",
                self.display_label
            )),
        }
    }
}

pub fn get_adapter(platform: &str) -> Box<dyn AiUsageAdapter> {
    match platform {
        "openai" => Box::new(OpenAiAdapter::new("https://api.openai.com")),
        "deepseek" => Box::new(DeepSeekAdapter::new("https://api.deepseek.com")),
        "claude" => Box::new(ProbeOnlyAdapter {
            id: "claude",
            display_label: "Claude",
            console: "https://console.anthropic.com",
            probe_url: "https://api.anthropic.com/v1/models",
            header_mode: ProbeHeaderMode::Anthropic,
        }),
        "gemini" => Box::new(ProbeOnlyAdapter {
            id: "gemini",
            display_label: "Gemini",
            console: "https://aistudio.google.com",
            probe_url: "https://generativelanguage.googleapis.com/v1beta/models",
            header_mode: ProbeHeaderMode::GeminiKey,
        }),
        "doubao" => Box::new(ProbeOnlyAdapter {
            id: "doubao",
            display_label: "豆包",
            console: "https://console.volcengine.com/ark",
            probe_url: "https://ark.cn-beijing.volces.com/api/v3/models",
            header_mode: ProbeHeaderMode::Bearer,
        }),
        "muse" => Box::new(ProbeOnlyAdapter {
            id: "muse",
            display_label: "Muse",
            console: "https://museai.cc",
            probe_url: "https://api.museai.cc/v1/models",
            header_mode: ProbeHeaderMode::Bearer,
        }),
        _ => Box::new(OpenAiAdapter::new("https://api.openai.com")),
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::time::Duration;

    use super::*;

    fn spawn_mock_server(status_line: &str, json_body: &str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        let status_owned = status_line.to_string();
        let body_owned = json_body.to_string();

        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 2048];
                let _ = stream.read(&mut buf);
                let resp = format!(
                    "{}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    status_owned,
                    body_owned.len(),
                    body_owned
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
            }
        });

        format!("http://{}", addr)
    }

    #[tokio::test]
    async fn test_deepseek_balance_parse_success() {
        let base_url = spawn_mock_server(
            "HTTP/1.1 200 OK",
            r#"{"is_available":true,"balance_infos":[{"currency":"CNY","total_balance":"42.50"}]}"#,
        );
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap();
        let adapter = DeepSeekAdapter::new(base_url);
        let snap = adapter.fetch_usage(&client, "sk-ds-test-key", None).await;

        assert_eq!(snap.sync_status, SyncStatus::Success);
        assert_eq!(snap.billing_mode, BillingMode::Balance);
        assert_eq!(snap.remaining_amount, Some(42.50));
        assert_eq!(snap.unit.as_deref(), Some("CNY"));
    }

    #[tokio::test]
    async fn test_openai_permission_denied_degrades_to_unsupported() {
        let base_url = spawn_mock_server(
            "HTTP/1.1 403 Forbidden",
            r#"{"error":{"message":"insufficient permissions"}}"#,
        );
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap();
        let adapter = OpenAiAdapter::new(base_url);
        let snap = adapter.fetch_usage(&client, "sk-openai-normal-key", None).await;

        assert_eq!(snap.sync_status, SyncStatus::Unsupported);
        assert_eq!(snap.billing_mode, BillingMode::Unsupported);
        assert!(snap
            .error_message
            .as_deref()
            .unwrap_or("")
            .contains("无余额查询权限"));
    }

    #[tokio::test]
    async fn test_error_isolation_and_key_redaction() {
        let secret_key = "sk-super-secret-998877";
        let base_url = spawn_mock_server(
            "HTTP/1.1 401 Unauthorized",
            r#"{"error":{"message":"invalid key"}}"#,
        );
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap();
        let adapter = OpenAiAdapter::new(base_url);
        let snap = adapter.fetch_usage(&client, secret_key, None).await;

        assert_eq!(snap.sync_status, SyncStatus::Error);
        let err = snap.error_message.unwrap_or_default();
        assert!(!err.contains(secret_key));

        // 测试 redact_secret 脱敏函数
        let leaked = format!("Request failed for key {}", secret_key);
        let sanitized = redact_secret(&leaked, secret_key);
        assert!(!sanitized.contains(secret_key));
        assert!(sanitized.contains("***"));
    }
}
