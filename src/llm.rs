//! Minimal Anthropic Messages API client. Rust has no official Anthropic SDK,
//! so per the claude-api guidance we use raw HTTP — here via the system `curl`
//! binary (zero extra crates, no TLS build). Model defaults to `claude-opus-4-8`
//! (override with `PROBATIO_MODEL`); API key from `ANTHROPIC_API_KEY`.

use std::io::Write;
use std::process::{Command, Stdio};

use serde_json::{json, Value};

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
        if !out.status.success() {
            return Err(format!(
                "curl exited {}: {}",
                out.status,
                String::from_utf8_lossy(&out.stderr)
            ));
        }
        let v: Value = serde_json::from_slice(&out.stdout).map_err(|e| {
            format!("parse response: {e}; body={}", String::from_utf8_lossy(&out.stdout))
        })?;
        if v.get("type").and_then(Value::as_str) == Some("error") {
            return Err(format!("anthropic error: {v}"));
        }
        Ok(v)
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

/// Pull the `input` of the first `tool_use` block matching `name`.
fn extract_tool_input(content: &Value, name: &str) -> Result<Value, String> {
    let blocks = content.as_array().ok_or("content is not an array")?;
    for block in blocks {
        if block.get("type").and_then(Value::as_str) == Some("tool_use")
            && block.get("name").and_then(Value::as_str) == Some(name)
        {
            return block.get("input").cloned().ok_or_else(|| "tool_use has no input".to_string());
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
