//! probatio-evm — EVM reconstruction adapter (Gate A: the seam).
//!
//! Drives the `reexec-server` binary (built in intentio-reexec) as a **persistent child process**,
//! speaking line-delimited JSON over stdio. This crate links **no revm/alloy** — the JSON protocol is
//! the entire contract, so its lockfile stays clean (isolation invariant, STAGE1.5_EVM_REEXEC.md §4).
//!
//! Gate A proves only the seam: a request round-trips, and a storage-mutating call's mutated storage
//! comes back. StateSnapshot reconstruction / verifier parity are later tasks (013/014).

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

pub mod perp;

/// How a request line is answered. Abstracting this lets tests substitute a **bypass backend** that
/// never spawns the child, and prove the anti-stub goes red against it (not merely that two expected
/// hashes differ).
pub trait RawCall {
    fn call_raw(&mut self, request_line: &str) -> std::io::Result<String>;
}

/// A live connection to a `reexec-server` child. Dropping it kills the child.
pub struct ReexecClient {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl ReexecClient {
    /// Spawn the server binary at `bin` and hold its stdio.
    pub fn spawn(bin: &str) -> std::io::Result<Self> {
        let mut child = Command::new(bin)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let stdin = child.stdin.take().expect("child stdin");
        let stdout = BufReader::new(child.stdout.take().expect("child stdout"));
        Ok(Self { child, stdin, stdout })
    }

    /// Send one JSON request line, return the raw JSON response line (untrimmed of semantic content,
    /// trailing newline removed). Returning the RAW line is deliberate: the anti-stub test asserts on
    /// exactly what the live child emitted, so a bypassed backend cannot pass by reading a fixture.
    pub fn call_raw(&mut self, request_line: &str) -> std::io::Result<String> {
        writeln!(self.stdin, "{request_line}")?;
        self.stdin.flush()?;
        let mut line = String::new();
        let n = self.stdout.read_line(&mut line)?;
        if n == 0 {
            return Err(std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "server closed"));
        }
        Ok(line.trim_end().to_string())
    }
}

impl RawCall for ReexecClient {
    fn call_raw(&mut self, request_line: &str) -> std::io::Result<String> {
        ReexecClient::call_raw(self, request_line)
    }
}

impl Drop for ReexecClient {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Decode `post_state[address].storage[slot]` from a raw response line. Returns the 0x-hex value.
pub fn decode_storage_slot(response: &str, address: &str, slot: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(response).ok()?;
    for acct in v.get("post_state")?.as_array()? {
        if acct.get("address")?.as_str()? == address {
            for pair in acct.get("storage")?.as_array()? {
                let p = pair.as_array()?;
                if p[0].as_str()? == slot {
                    return p[1].as_str().map(|s| s.to_string());
                }
            }
        }
    }
    None
}

/// Normalize a 0x-hex integer string to compare against the server's `{:#x}` output (which strips
/// leading zeros): lowercase, no `0x`, no leading zeros (min `"0"`).
pub fn normalize_hex(s: &str) -> String {
    let s = s.trim().to_lowercase();
    let s = s.strip_prefix("0x").unwrap_or(&s);
    let t = s.trim_start_matches('0');
    if t.is_empty() { "0".to_string() } else { t.to_string() }
}
