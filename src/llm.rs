//! Minimal Anthropic Messages API client. Rust has no official Anthropic SDK,
//! so per the claude-api guidance we use raw HTTP — here via the system `curl`
//! binary (zero extra crates, no TLS build). Model defaults to `claude-opus-4-8`
//! (override with `PROBATIO_MODEL`); API key from `ANTHROPIC_API_KEY`.

use std::io::Write;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

pub struct Llm {
    api_key: String,
    pub model: String,
}

impl Llm {
    /// Build from the environment. Returns `None` if `ANTHROPIC_API_KEY` is unset
    /// (so callers can degrade gracefully without a key).
    pub fn from_env() -> Option<Self> {
        let api_key = std::env::var("ANTHROPIC_API_KEY").ok()?;
        if api_key.is_empty() {
            return None;
        }
        let model =
            std::env::var("PROBATIO_MODEL").unwrap_or_else(|_| "claude-opus-4-8".to_string());
        Some(Self { api_key, model })
    }

    /// POST a request body to /v1/messages and return the parsed JSON response.
    fn call(&self, body: &Value) -> Result<Value, String> {
        let mut last_error = String::new();
        let mut last_status = None;
        for attempt in 0..MAX_CALL_ATTEMPTS {
            let response = self.call_once(body)?;
            let retryable = classify_retry(&response);

            if let Some(value) = response.value {
                return Ok(value);
            }

            last_status = response.http_status;
            last_error = response
                .error
                .unwrap_or_else(|| "anthropic call failed".to_string());

            if !retryable || attempt + 1 == MAX_CALL_ATTEMPTS {
                return Err(format!(
                    "{} (last status: {})",
                    last_error,
                    format_status(last_status)
                ));
            }

            thread::sleep(retry_delay(attempt));
        }
        Err(format!(
            "{} (last status: {})",
            last_error,
            format_status(last_status)
        ))
    }

    /// One forced-tool turn over an explicit message history. Returns the
    /// assistant `content` array and the forced tool's `input` object.
    pub fn turn(
        &self,
        system: &str,
        messages: &[Value],
        tools: &[Value],
        tool_name: &str,
    ) -> Result<(Value, Value), String> {
        let body = json!({
            "model": self.model,
            "max_tokens": 1024,
            "system": system,
            "tools": tools,
            "tool_choice": {"type": "tool", "name": tool_name},
            "messages": messages,
        });
        let resp = self.call(&body)?;
        let content = resp
            .get("content")
            .cloned()
            .ok_or("response has no content")?;
        let input = extract_tool_input(&content, tool_name)?;
        Ok((content, input))
    }

    /// Single-shot forced tool call (no history). Returns the tool `input`.
    pub fn force_tool(
        &self,
        system: &str,
        user: &str,
        tool: &Value,
        tool_name: &str,
    ) -> Result<Value, String> {
        let messages = vec![json!({"role": "user", "content": user})];
        let (_, input) = self.turn(system, &messages, std::slice::from_ref(tool), tool_name)?;
        Ok(input)
    }
}

const MAX_CALL_ATTEMPTS: usize = 3;

struct CallResponse {
    http_status: Option<u16>,
    transport_ok: bool,
    value: Option<Value>,
    error: Option<String>,
    api_error_type: Option<String>,
}

impl Llm {
    fn call_once(&self, body: &Value) -> Result<CallResponse, String> {
        // Note: the key rides in a -H arg (visible to same-user `ps`). Fine for a
        // local single-user dev tool; revisit if this ever runs multi-tenant.
        let mut child = Command::new("curl")
            .args([
                "-sS",
                "-X",
                "POST",
                "https://api.anthropic.com/v1/messages",
                "-H",
                "content-type: application/json",
                "-H",
                &format!("x-api-key: {}", self.api_key),
                "-H",
                "anthropic-version: 2023-06-01",
                "-w",
                "\nHTTP_STATUS:%{http_code}",
                "-d",
                "@-",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("spawn curl: {e}"))?;
        {
            let stdin = child.stdin.as_mut().ok_or("curl stdin unavailable")?;
            let bytes = serde_json::to_vec(body).map_err(|e| e.to_string())?;
            stdin.write_all(&bytes).map_err(|e| e.to_string())?;
        }

        let out = child.wait_with_output().map_err(|e| e.to_string())?;
        let stdout = String::from_utf8_lossy(&out.stdout);
        let (body_text, http_status) = split_http_status(&stdout)?;

        if !out.status.success() {
            return Ok(CallResponse {
                http_status,
                transport_ok: false,
                value: None,
                error: Some(format!(
                    "curl exited {}: {}",
                    out.status,
                    String::from_utf8_lossy(&out.stderr).trim()
                )),
                api_error_type: None,
            });
        }

        let value: Value = serde_json::from_str(body_text)
            .map_err(|e| format!("parse response: {e}; body={body_text}"))?;

        if value.get("type").and_then(Value::as_str) == Some("error") {
            let api_error_type = value
                .get("error")
                .and_then(|e| e.get("type"))
                .and_then(Value::as_str)
                .map(str::to_string);
            return Ok(CallResponse {
                http_status,
                transport_ok: true,
                value: None,
                error: Some(format!("anthropic error: {value}")),
                api_error_type,
            });
        }

        Ok(CallResponse {
            http_status,
            transport_ok: true,
            value: Some(value),
            error: None,
            api_error_type: None,
        })
    }
}

fn split_http_status(stdout: &str) -> Result<(&str, Option<u16>), String> {
    let Some((body, status_line)) = stdout.rsplit_once("\nHTTP_STATUS:") else {
        return Err(format!(
            "response missing HTTP status marker; body={stdout}"
        ));
    };
    let status = status_line
        .trim()
        .parse::<u16>()
        .map_err(|e| format!("invalid HTTP status {status_line:?}: {e}"))?;
    Ok((body, Some(status)))
}

fn classify_retry(response: &CallResponse) -> bool {
    if !response.transport_ok {
        return true;
    }
    if matches!(
        response.api_error_type.as_deref(),
        Some("overloaded_error" | "rate_limit_error")
    ) {
        return true;
    }
    is_retryable(response.http_status, response.transport_ok)
}

fn is_retryable(http_status: Option<u16>, transport_ok: bool) -> bool {
    if !transport_ok {
        return true;
    }
    match http_status {
        Some(429 | 529) => true,
        Some(500..=599) => true,
        _ => false,
    }
}

fn retry_delay(attempt: usize) -> Duration {
    let base_ms = match attempt {
        0 => 500,
        1 => 1_000,
        _ => 2_000,
    };
    let jitter_ms = (attempt as u64 + 1) * 17;
    Duration::from_millis(base_ms + jitter_ms)
}

fn format_status(status: Option<u16>) -> String {
    status
        .map(|s| s.to_string())
        .unwrap_or_else(|| "unknown".to_string())
}

/// Pull the `input` of the first `tool_use` block matching `name`.
fn extract_tool_input(content: &Value, name: &str) -> Result<Value, String> {
    let blocks = content.as_array().ok_or("content is not an array")?;
    for block in blocks {
        if block.get("type").and_then(Value::as_str) == Some("tool_use")
            && block.get("name").and_then(Value::as_str) == Some(name)
        {
            return block
                .get("input")
                .cloned()
                .ok_or_else(|| "tool_use has no input".to_string());
        }
    }
    Err(format!("no tool_use block named {name} in response"))
}

/// Find the id of the first `tool_use` block (to answer with a `tool_result`).
pub fn tool_use_id(content: &Value) -> Option<String> {
    content.as_array()?.iter().find_map(|b| {
        if b.get("type").and_then(Value::as_str) == Some("tool_use") {
            b.get("id").and_then(Value::as_str).map(String::from)
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use super::is_retryable;

    #[test]
    fn retry_classifier_matches_transient_statuses() {
        assert!(is_retryable(Some(429), true));
        assert!(is_retryable(Some(529), true));
        assert!(is_retryable(Some(500), true));
        assert!(is_retryable(None, false));

        assert!(!is_retryable(Some(400), true));
        assert!(!is_retryable(Some(401), true));
        assert!(!is_retryable(Some(404), true));
    }
}
