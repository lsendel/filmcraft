//! Native loopback adapter for `podcast-mcp` (`127.0.0.1:8787`), `blender-mcp` (`127.0.0.1:9876`),
//! and self-hosted `Postiz` (`127.0.0.1:5000`).
//!
//! Security guarantees:
//! - Strictly connects to `Ipv4Addr::LOCALHOST` (`127.0.0.1`) — zero outbound internet requests,
//!   zero SSRF surface, zero external HTTP crate dependencies.
//! - Reads `PODCAST_MCP_TOKEN` only from the environment or `~/Library/LaunchAgents/com.podcast-mcp.plist`
//!   at call time; never persists tokens in `.fcproj` or UI state and redacts tokens from errors.
//! - Validates header values against CRLF/control-char injection and bounds every line, header block,
//!   and body read to prevent memory DoS.

use crate::domain::{ServiceHealth, ToolCallSpec};
use crate::ports::StudioBackend;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;

const PODCAST_MCP_PORT: u16 = 8787;
const BLENDER_MCP_PORT: u16 = 9876;
const POSTIZ_PORT: u16 = 5000;
const MAX_HTTP_BODY_BYTES: usize = 8 * 1024 * 1024;
const MAX_LINE_BYTES: usize = 8 * 1024;
const MAX_HEADERS: usize = 128;
const MAX_HEADER_TOTAL_BYTES: usize = 64 * 1024;

#[derive(Default)]
pub struct LoopbackMcpBackend {
    port_override: Option<u16>,
    token_override: Option<String>,
    cached_media_dir: OnceLock<Option<String>>,
}

impl LoopbackMcpBackend {
    pub fn new() -> Self {
        Self::default()
    }

    #[cfg(test)]
    pub fn with_port_and_token(port: u16, token: String) -> Self {
        Self {
            port_override: Some(port),
            token_override: Some(token),
            cached_media_dir: OnceLock::new(),
        }
    }

    fn mcp_port(&self) -> u16 {
        self.port_override.unwrap_or(PODCAST_MCP_PORT)
    }

    fn probe_port(port: u16) -> bool {
        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port);
        TcpStream::connect_timeout(&addr, Duration::from_millis(150)).is_ok()
    }

    fn load_plist_env(key: &str) -> Option<String> {
        let home = std::env::var("HOME").ok()?;
        let path = PathBuf::from(home)
            .join("Library")
            .join("LaunchAgents")
            .join("com.podcast-mcp.plist");
        let val = plist::Value::from_file(&path).ok()?;
        val.as_dictionary()?
            .get("EnvironmentVariables")?
            .as_dictionary()?
            .get(key)?
            .as_string()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }

    fn resolve_token(&self) -> Result<String, String> {
        let raw = if let Some(t) = &self.token_override {
            t.clone()
        } else if let Some(t) = std::env::var("PODCAST_MCP_TOKEN")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
        {
            t
        } else if let Some(t) = Self::load_plist_env("PODCAST_MCP_TOKEN") {
            t
        } else {
            return Err(
                "PODCAST_MCP_TOKEN not found in environment or ~/Library/LaunchAgents/com.podcast-mcp.plist"
                    .into(),
            );
        };
        validate_header_token(&raw)?;
        Ok(raw)
    }

    fn post_jsonrpc(
        port: u16,
        token: &str,
        session_id: Option<&str>,
        payload: &Value,
    ) -> Result<(u16, Option<String>, String), String> {
        validate_header_token(token)?;
        if let Some(sid) = session_id {
            validate_header_value(sid, "Mcp-Session-Id")?;
        }

        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port);
        let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(3))
            .map_err(|_| format!("podcast-mcp is not reachable on 127.0.0.1:{port}"))?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(120)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(15)));

        let body = serde_json::to_string(payload).map_err(|e| format!("JSON encode error: {e}"))?;
        let mut req = format!(
            "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nAuthorization: Bearer {token}\r\nContent-Length: {}\r\n",
            body.len()
        );
        if let Some(sid) = session_id {
            req.push_str(&format!("Mcp-Session-Id: {sid}\r\n"));
        }
        req.push_str("\r\n");
        req.push_str(&body);

        stream
            .write_all(req.as_bytes())
            .map_err(|e| format!("write error: {}", e.to_string().replace(token, "<token>")))?;

        let mut reader = BufReader::new(stream);
        let status_line = read_line_bounded(&mut reader, MAX_LINE_BYTES)
            .map_err(|e| e.replace(token, "<token>"))?;
        let status_code = status_line
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse::<u16>().ok())
            .ok_or_else(|| "malformed HTTP status line from podcast-mcp".to_string())?;

        let mut resp_session: Option<String> = None;
        let mut is_chunked = false;
        let mut content_length: Option<usize> = None;
        let mut header_count = 0usize;
        let mut header_bytes = 0usize;
        loop {
            let line = read_line_bounded(&mut reader, MAX_LINE_BYTES)?;
            if line.is_empty() || line == "\r\n" || line == "\n" {
                break;
            }
            header_count += 1;
            header_bytes = header_bytes.saturating_add(line.len());
            if header_count > MAX_HEADERS || header_bytes > MAX_HEADER_TOTAL_BYTES {
                return Err("HTTP response headers exceeded safety limit".into());
            }
            if let Some((k, v)) = line.split_once(':') {
                let kl = k.trim().to_ascii_lowercase();
                let vt = v.trim();
                if kl == "mcp-session-id" && !vt.is_empty() {
                    validate_header_value(vt, "Mcp-Session-Id")?;
                    resp_session = Some(vt.to_string());
                } else if kl == "transfer-encoding" && vt.to_ascii_lowercase().contains("chunked") {
                    is_chunked = true;
                } else if kl == "content-length" {
                    let cl = vt
                        .parse::<usize>()
                        .map_err(|_| "malformed Content-Length header".to_string())?;
                    if cl > MAX_HTTP_BODY_BYTES {
                        return Err("podcast-mcp response exceeded 8 MiB limit".into());
                    }
                    content_length = Some(cl);
                }
            }
        }

        // 204 No Content / 304 Not Modified have no body
        if status_code == 204 || status_code == 304 {
            return Ok((status_code, resp_session, String::new()));
        }

        let raw_body = if is_chunked {
            read_chunked_body(&mut reader, MAX_HTTP_BODY_BYTES)?
        } else if let Some(cl) = content_length {
            let mut buf = Vec::new();
            reader
                .take(cl as u64)
                .read_to_end(&mut buf)
                .map_err(|e| format!("body read error: {e}"))?;
            if buf.len() != cl {
                return Err("truncated HTTP body from podcast-mcp".into());
            }
            String::from_utf8_lossy(&buf).into_owned()
        } else {
            let mut buf = Vec::new();
            reader
                .take((MAX_HTTP_BODY_BYTES + 1) as u64)
                .read_to_end(&mut buf)
                .map_err(|e| format!("body read error: {e}"))?;
            if buf.len() > MAX_HTTP_BODY_BYTES {
                return Err("podcast-mcp response exceeded 8 MiB limit".into());
            }
            String::from_utf8_lossy(&buf).into_owned()
        };

        Ok((status_code, resp_session, raw_body))
    }
}

fn validate_header_token(token: &str) -> Result<(), String> {
    if token.is_empty() || token.len() > 512 {
        return Err("invalid authentication token length".into());
    }
    if token.bytes().any(|b| b <= 0x20 || b == 0x7f) {
        return Err("authentication token contains invalid control or whitespace characters".into());
    }
    Ok(())
}

fn validate_header_value(val: &str, name: &str) -> Result<(), String> {
    if val.is_empty() || val.len() > 512 {
        return Err(format!("invalid {name} header length"));
    }
    if val.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return Err(format!("{name} header contains control characters"));
    }
    Ok(())
}

fn read_line_bounded<R: BufRead>(reader: &mut R, max_bytes: usize) -> Result<String, String> {
    let mut buf = Vec::new();
    let n = reader
        .take((max_bytes + 1) as u64)
        .read_until(b'\n', &mut buf)
        .map_err(|e| format!("read error: {e}"))?;
    if n > max_bytes {
        return Err("HTTP response line exceeded 8 KiB safety limit".into());
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

fn read_chunked_body<R: BufRead>(reader: &mut R, max_bytes: usize) -> Result<String, String> {
    let mut out = Vec::new();
    loop {
        let size_line = read_line_bounded(reader, MAX_LINE_BYTES)?;
        if size_line.is_empty() {
            break;
        }
        let hex = size_line.trim().split(';').next().unwrap_or("").trim();
        let chunk_len = usize::from_str_radix(hex, 16)
            .map_err(|_| "invalid chunked encoding length".to_string())?;
        if chunk_len == 0 {
            break;
        }
        if out.len().saturating_add(chunk_len) > max_bytes {
            return Err("podcast-mcp response exceeded 8 MiB limit".into());
        }
        let mut chunk = Vec::new();
        reader
            .take(chunk_len as u64)
            .read_to_end(&mut chunk)
            .map_err(|e| format!("chunk body error: {e}"))?;
        if chunk.len() != chunk_len {
            return Err("truncated chunked body from podcast-mcp".into());
        }
        out.extend_from_slice(&chunk);
        let _ = read_line_bounded(reader, MAX_LINE_BYTES)?;
    }
    Ok(String::from_utf8_lossy(&out).into_owned())
}

/// Extract the JSON-RPC payload from either plain JSON or an SSE `data: {...}` stream.
fn extract_jsonrpc_value(raw: &str) -> Result<Value, String> {
    let trimmed = raw.trim();
    if trimmed.starts_with('{') {
        return serde_json::from_str(trimmed).map_err(|e| format!("invalid JSON reply: {e}"));
    }
    for line in trimmed.lines().rev() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("data:") {
            let candidate = rest.trim();
            if candidate.starts_with('{') {
                if let Ok(v) = serde_json::from_str::<Value>(candidate) {
                    return Ok(v);
                }
            }
        }
    }
    Err("empty or non-JSON response from podcast-mcp".into())
}

impl StudioBackend for LoopbackMcpBackend {
    fn check_health(&self) -> ServiceHealth {
        // Warm cached_media_dir on the background health thread so UI thread never touches plist I/O.
        let _ = self.media_dir();
        ServiceHealth {
            podcast_mcp: Self::probe_port(self.mcp_port()),
            blender_mcp: Self::probe_port(BLENDER_MCP_PORT),
            postiz: Self::probe_port(POSTIZ_PORT),
        }
    }

    fn media_dir(&self) -> Option<String> {
        self.cached_media_dir
            .get_or_init(|| {
                std::env::var("PODCAST_MCP_MEDIA_DIR")
                    .ok()
                    .filter(|s| !s.trim().is_empty())
                    .or_else(|| Self::load_plist_env("PODCAST_MCP_MEDIA_DIR"))
            })
            .clone()
    }

    fn call_tool(&self, spec: &ToolCallSpec) -> Result<Value, String> {
        let token = self.resolve_token()?;
        let port = self.mcp_port();

        // Step 1: MCP Streamable HTTP initialize handshake
        let init_req = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": "filmcraft-podcast-studio", "version": "0.1.0" }
            }
        });
        let (code, session_id, _) = Self::post_jsonrpc(port, &token, None, &init_req)?;
        if code == 401 || code == 403 {
            return Err("podcast-mcp rejected authentication token (401/403)".into());
        }
        if !(200..300).contains(&code) {
            return Err(format!("podcast-mcp initialize failed with HTTP {code}"));
        }

        // Step 2: Send notifications/initialized (best-effort if server expects it)
        if let Some(sid) = session_id.as_deref() {
            let notif = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
            let _ = Self::post_jsonrpc(port, &token, Some(sid), &notif);
        }

        // Step 3: tools/call
        let call_req = json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": spec.tool,
                "arguments": spec.arguments,
            }
        });
        let (code2, _, body2) = Self::post_jsonrpc(port, &token, session_id.as_deref(), &call_req)?;
        if !(200..300).contains(&code2) {
            return Err(format!("podcast-mcp tools/call returned HTTP {code2}"));
        }
        let rpc = extract_jsonrpc_value(&body2)?;
        if let Some(err) = rpc.get("error").filter(|e| !e.is_null()) {
            let msg = err.get("message").and_then(Value::as_str).unwrap_or("MCP error");
            return Err(msg.replace(&token, "<token>"));
        }
        let result = rpc.get("result").cloned().unwrap_or(Value::Null);
        let is_err = result.get("isError").and_then(Value::as_bool).unwrap_or(false);
        let text = result
            .get("content")
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
            .and_then(|c| c.get("text"))
            .and_then(Value::as_str)
            .unwrap_or("");
        if is_err {
            return Err(text.replace(&token, "<token>"));
        }
        if let Ok(parsed) = serde_json::from_str::<Value>(text) {
            return Ok(parsed);
        }
        Ok(json!({ "text": text }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn parses_sse_and_plain_jsonrpc() {
        let sse = "event: message\ndata: {\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{\"content\":[{\"type\":\"text\",\"text\":\"{\\\"output\\\":\\\"a.wav\\\"}\"}]}}\n\n";
        let v = extract_jsonrpc_value(sse).unwrap();
        assert_eq!(v["id"], 2);
    }

    #[test]
    fn rejects_crlf_injection_in_token_and_session() {
        assert!(validate_header_token("good_token-123").is_ok());
        assert!(validate_header_token("bad\r\nX-Evil: 1").is_err());
        assert!(validate_header_token("has space").is_err());
        assert!(validate_header_value("sess-1", "Mcp-Session-Id").is_ok());
        assert!(validate_header_value("sess\r\ninject", "Mcp-Session-Id").is_err());
    }

    #[test]
    fn read_line_bounded_rejects_oversized_lines() {
        let long = "a".repeat(200);
        let mut cursor = std::io::Cursor::new(long.as_bytes());
        assert!(read_line_bounded(&mut cursor, 64).is_err());
    }

    #[test]
    fn loopback_mcp_handshake_and_tool_call() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in listener.incoming().take(3) {
                let Ok(mut s) = stream else { break };
                let mut r = BufReader::new(s.try_clone().unwrap());
                let mut head = String::new();
                let mut cl = 0usize;
                loop {
                    let mut line = String::new();
                    if r.read_line(&mut line).unwrap_or(0) == 0 { break; }
                    if line.to_ascii_lowercase().starts_with("content-length:") {
                        cl = line[15..].trim().parse().unwrap_or(0);
                    }
                    head.push_str(&line);
                    if line == "\r\n" || line == "\n" { break; }
                }
                let mut body = vec![0u8; cl];
                if cl > 0 { let _ = r.read_exact(&mut body); }
                let body_s = String::from_utf8_lossy(&body);
                let (code, resp_body) = if body_s.contains("\"initialize\"") {
                    ("200 OK", json!({"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2025-06-18"}}).to_string())
                } else if body_s.contains("notifications/initialized") {
                    ("204 No Content", String::new())
                } else {
                    ("200 OK", json!({"jsonrpc":"2.0","id":2,"result":{"content":[{"type":"text","text":"{\"output\":\"music/intro.wav\"}"}]}}).to_string())
                };
                let reply = format!(
                    "HTTP/1.1 {code}\r\nContent-Type: application/json\r\nMcp-Session-Id: sess-1\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{resp_body}",
                    resp_body.len()
                );
                let _ = s.write_all(reply.as_bytes());
            }
        });

        let backend = LoopbackMcpBackend::with_port_and_token(port, "test-tok-123".into());
        let spec = crate::domain::build_generate_music("lofi", "music/intro.wav", false).unwrap();
        let res = backend.call_tool(&spec).unwrap();
        assert_eq!(res["output"], "music/intro.wav");
    }
}
