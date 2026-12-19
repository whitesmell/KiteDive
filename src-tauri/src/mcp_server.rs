//! Local JSON-RPC 2.0 stdio MCP Server (`kitedive --mcp`).
//!
//! Exposes four tools over newline-delimited JSON-RPC 2.0:
//! - `kitedive_doctor`: read-only offline diagnostics (0 credentials).
//! - `kitedive_list_windows`: redacted list of visible windows.
//! - `kitedive_observe`: SecureInput-checked window observation issuing a 30s single-use UUID.
//! - `kitedive_act`: guarded desktop action enforcing ObserveFirstGuard, V0.4.5 high-risk hard
//!   floor, SecureInput fail-closed, and strict action-kind validation.

use crate::doctor;
use crate::input_ledger;
use crate::mcp_guard::{GuardError, ObserveFirstGuard, DEFAULT_OBSERVE_TTL};
use crate::model;
use crate::platform::{default_platform, DesktopPlatform};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{self, BufRead, Write};
use std::sync::Mutex;
use std::time::Duration;

const MCP_PROTOCOL_VERSION: &str = "2024-11-05";
const MAX_REDACT_CHARS: usize = 512;

/// Local MCP server operating over newline-delimited JSON-RPC 2.0 stdio.
pub struct McpServer<'a> {
    platform: &'a dyn DesktopPlatform,
    guard: ObserveFirstGuard,
    ttl: Duration,
    versions: Mutex<HashMap<String, u64>>,
    targets: Mutex<HashMap<String, Value>>,
}

impl<'a> McpServer<'a> {
    /// Creates a new MCP server with the default 30-second observation TTL.
    pub fn new(platform: &'a dyn DesktopPlatform) -> Self {
        Self::with_ttl(platform, DEFAULT_OBSERVE_TTL)
    }

    /// Creates a new MCP server with a custom observation TTL.
    pub fn with_ttl(platform: &'a dyn DesktopPlatform, ttl: Duration) -> Self {
        Self {
            platform,
            guard: ObserveFirstGuard::with_ttl(ttl),
            ttl,
            versions: Mutex::new(HashMap::new()),
            targets: Mutex::new(HashMap::new()),
        }
    }

    /// Processes a single newline-delimited JSON-RPC 2.0 request line.
    ///
    /// Returns `None` for blank lines and notifications (messages without an `id` or
    /// `notifications/initialized`).
    pub fn handle_line(&self, line: &str) -> Option<Value> {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return None;
        }

        let parsed: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(_) => return Some(jsonrpc_error(Value::Null, -32700, "Parse error")),
        };

        let Some(obj) = parsed.as_object() else {
            return Some(jsonrpc_error(Value::Null, -32600, "Invalid Request"));
        };

        let id = obj.get("id").cloned();

        let Some(method) = obj.get("method").and_then(Value::as_str).filter(|m| !m.is_empty())
        else {
            return Some(jsonrpc_error(
                id.unwrap_or(Value::Null),
                -32600,
                "Invalid Request",
            ));
        };

        if method == "notifications/initialized" || id.is_none() {
            return None;
        }

        let req_id = id.unwrap();
        let params = obj.get("params");

        match method {
            "initialize" => Some(jsonrpc_result(
                req_id,
                json!({
                    "protocolVersion": MCP_PROTOCOL_VERSION,
                    "capabilities": { "tools": {} },
                    "serverInfo": {
                        "name": "kitedive",
                        "version": env!("CARGO_PKG_VERSION"),
                    }
                }),
            )),
            "ping" => Some(jsonrpc_result(req_id, json!({}))),
            "tools/list" => Some(jsonrpc_result(
                req_id,
                json!({ "tools": tool_definitions() }),
            )),
            "tools/call" => Some(self.handle_tools_call(req_id, params)),
            other => Some(jsonrpc_error(
                req_id,
                -32601,
                format!("Method not found: {}", model::redact_str(other)),
            )),
        }
    }

    /// Runs the JSON-RPC 2.0 stdio loop until EOF.
    pub fn serve_stdio<R: BufRead, W: Write>(&self, reader: R, mut writer: W) -> io::Result<()> {
        for line in reader.lines() {
            let line = line?;
            if let Some(resp) = self.handle_line(&line) {
                let encoded = serde_json::to_string(&resp)
                    .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
                writer.write_all(encoded.as_bytes())?;
                writer.write_all(b"\n")?;
                writer.flush()?;
            }
        }
        Ok(())
    }

    fn handle_tools_call(&self, req_id: Value, params: Option<&Value>) -> Value {
        let Some(params_obj) = params.and_then(Value::as_object) else {
            return jsonrpc_error(req_id, -32602, "Invalid params: expected object");
        };

        let Some(name) = params_obj.get("name").and_then(Value::as_str) else {
            return jsonrpc_error(req_id, -32602, "Invalid params: missing tool name");
        };

        let arguments = match params_obj.get("arguments") {
            None | Some(Value::Null) => json!({}),
            Some(v) if v.is_object() => v.clone(),
            Some(_) => {
                return jsonrpc_error(req_id, -32602, "Invalid params: arguments must be an object");
            }
        };

        let (payload, is_error) = match name {
            "kitedive_doctor" => self.tool_doctor(),
            "kitedive_list_windows" => self.tool_list_windows(),
            "kitedive_observe" => self.tool_observe(&arguments),
            "kitedive_act" => self.tool_act(&arguments),
            unknown => {
                return jsonrpc_error(
                    req_id,
                    -32602,
                    format!("Unknown tool: {}", model::redact_str(unknown)),
                );
            }
        };

        let redacted_payload = model::redact_json(&payload, MAX_REDACT_CHARS);
        let text = serde_json::to_string(&redacted_payload).unwrap_or_else(|_| "{}".to_owned());
        jsonrpc_result(
            req_id,
            json!({
                "content": [{ "type": "text", "text": text }],
                "isError": is_error,
            }),
        )
    }

    fn tool_doctor(&self) -> (Value, bool) {
        let exe_path = std::env::current_exe().ok();
        let native_info = self.platform.info().ok();
        let keychain_present = model::endpoint().ok().and_then(|base| {
            self.platform
                .call(json!({ "op": "key", "base": base }))
                .ok()
                .map(|v| v["key"].as_str().is_some_and(|k| !k.trim().is_empty()))
        });
        let report = doctor::collect_report(exe_path.as_deref(), native_info, keychain_present);
        (report, false)
    }

    fn tool_list_windows(&self) -> (Value, bool) {
        match self.platform.list_windows() {
            Ok(list) => (model::redact_json(&list, MAX_REDACT_CHARS), false),
            Err(err) => tool_error("platform_error", &err),
        }
    }

    fn tool_observe(&self, args: &Value) -> (Value, bool) {
        // Fail-Closed on SecureInput before any window lookup or capture.
        match self.platform.info() {
            Ok(info) if info["secureInput"] == true => {
                return tool_error(
                    "secure_input_active",
                    "检测到安全输入模式 (SecureInput)，已按 Fail-Closed 策略拒绝观测。",
                );
            }
            Ok(_) => {}
            Err(err) => return tool_error("platform_error", &err),
        }

        let token_opt = args
            .get("token")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty());

        let (target, target_id) = if let Some(target_obj) =
            args.get("target").filter(|v| v.is_object())
        {
            let tid = token_opt
                .map(str::to_owned)
                .or_else(|| {
                    target_obj
                        .get("token")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned)
                })
                .or_else(|| {
                    target_obj
                        .get("windowId")
                        .or_else(|| target_obj.get("id"))
                        .and_then(|v| {
                            v.as_str()
                                .map(str::to_owned)
                                .or_else(|| v.as_u64().map(|n| n.to_string()))
                        })
                });
            let Some(tid) = tid else {
                return tool_error("invalid_params", "缺少必填参数 token");
            };
            (target_obj.clone(), tid)
        } else {
            let Some(token) = token_opt else {
                return tool_error("invalid_params", "缺少必填参数 token");
            };
            match self.platform.call(json!({ "op": "find", "token": token })) {
                Ok(found) => (found, token.to_owned()),
                Err(err) => return tool_error("platform_error", &err),
            }
        };

        let capture = match self.platform.capture(&target, 0) {
            Ok(cap) => cap,
            Err(err) => return tool_error("platform_error", &err),
        };

        let version = {
            let mut versions = self.versions.lock().unwrap_or_else(|e| e.into_inner());
            let entry = versions.entry(target_id.clone()).or_insert(0);
            *entry += 1;
            *entry
        };
        {
            let mut targets = self.targets.lock().unwrap_or_else(|e| e.into_inner());
            targets.insert(target_id.clone(), target);
        }

        let obs = self.guard.record_observation(&target_id, version);

        // Omit raw base64 `image` by default to keep observation payloads lightweight & redacted.
        let payload = json!({
            "observation_uuid": obs.uuid,
            "target_id": obs.target_id,
            "version": obs.version,
            "ttl_secs": self.ttl.as_secs(),
            "w": capture.get("w").cloned().unwrap_or(Value::Null),
            "h": capture.get("h").cloned().unwrap_or(Value::Null),
            "controls": capture.get("controls").cloned().unwrap_or_else(|| json!([])),
            "blankEditor": capture.get("blankEditor").cloned().unwrap_or(json!(false)),
        });

        (model::redact_json(&payload, MAX_REDACT_CHARS), false)
    }

    fn tool_act(&self, args: &Value) -> (Value, bool) {
        let obs_uuid = args.get("observation_uuid").and_then(Value::as_str);
        let target_id = args
            .get("target_id")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("");
        let caller_version = args.get("version").and_then(Value::as_u64);

        let current_version = {
            let versions = self.versions.lock().unwrap_or_else(|e| e.into_inner());
            versions.get(target_id).copied()
        };

        // 1. Enforce ObserveFirstGuard FIRST (0 platform calls on failure).
        let guard_check_version = current_version.unwrap_or(0);
        if let Err(err) =
            self.guard
                .verify_and_consume(obs_uuid, target_id, guard_check_version)
        {
            return tool_error(guard_error_code(&err), &err.to_string());
        }

        let Some(cur_ver) = current_version else {
            return tool_error("unknown_target", "未找到对应的已观测目标，请先调用 kitedive_observe");
        };

        let Some(caller_ver) = caller_version else {
            return tool_error("invalid_params", "缺少必填参数 version");
        };

        if caller_ver != cur_ver {
            let err = GuardError::VersionDrift {
                expected: caller_ver,
                actual: cur_ver,
            };
            return tool_error("version_drift", &err.to_string());
        }

        // Validate action payload and dimensions before touching the platform.
        let Some(action) = args.get("action").filter(|v| v.is_object()) else {
            return tool_error("invalid_params", "缺少必填参数 action");
        };

        let Some(kind) = action.get("kind").and_then(Value::as_str) else {
            return tool_error("invalid_params", "缺少必填参数 action.kind");
        };

        if !matches!(kind, "point" | "click" | "scroll" | "type") {
            return tool_error(
                "invalid_action_kind",
                &format!("不支持的动作类型: {}", model::redact_str(kind)),
            );
        }

        let note = action.get("note").and_then(Value::as_str).unwrap_or("");
        let text = action.get("text").and_then(Value::as_str).unwrap_or("");

        // 2. Enforce V0.4.5 High-Risk Hard Floor (0 platform calls on failure).
        if let Some(reason) = crate::high_risk_reason(note).or_else(|| crate::high_risk_reason(text))
        {
            return tool_error(
                "high_risk_blocked",
                &format!("安全硬下限已拦截高危动作：{reason}"),
            );
        }

        let Some(w) = args.get("w").filter(|v| v.is_number()) else {
            return tool_error("invalid_params", "缺少必填参数 w");
        };
        let Some(h) = args.get("h").filter(|v| v.is_number()) else {
            return tool_error("invalid_params", "缺少必填参数 h");
        };

        // 3. Enforce SecureInput Fail-Closed before dispatching any action.
        match self.platform.info() {
            Ok(info) if info["secureInput"] == true => {
                return tool_error(
                    "secure_input_active",
                    "检测到安全输入模式 (SecureInput)，已按 Fail-Closed 策略拒绝执行动作。",
                );
            }
            Ok(_) => {}
            Err(err) => return tool_error("platform_error", &err),
        }

        let target = {
            let targets = self.targets.lock().unwrap_or_else(|e| e.into_inner());
            targets.get(target_id).cloned()
        };
        let Some(target) = target else {
            return tool_error("unknown_target", "未找到对应的已观测目标，请先调用 kitedive_observe");
        };

        let req = json!({
            "op": "act",
            "target": target,
            "action": action,
            "epoch": cur_ver,
            "w": w,
            "h": h,
        });

        match self.platform.act(&req) {
            Ok(result) => (model::redact_json(&result, MAX_REDACT_CHARS), false),
            Err(err) => tool_error("platform_error", &err),
        }
    }
}

/// Entrypoint for `kitedive --mcp`.
pub fn run() {
    input_ledger::set_global_releaser(|keys| {
        let names: Vec<&str> = keys.iter().map(|k| k.as_str()).collect();
        let _ = default_platform().release_keys(&names);
    });
    input_ledger::install_panic_release_hook();

    let server = McpServer::new(default_platform());
    let stdin = io::stdin();
    let stdout = io::stdout();
    let _ = server.serve_stdio(stdin.lock(), stdout.lock());
    let _ = input_ledger::release_all_global();
}

fn jsonrpc_result(id: Value, result: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result,
    })
}

fn jsonrpc_error(id: Value, code: i64, message: impl AsRef<str>) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {
            "code": code,
            "message": model::redact_str(message.as_ref()),
        }
    })
}

fn tool_error(code: &str, message: &str) -> (Value, bool) {
    (
        json!({
            "error": code,
            "message": model::redact_str(message),
        }),
        true,
    )
}

fn guard_error_code(err: &GuardError) -> &'static str {
    match err {
        GuardError::MissingObservation => "missing_observation",
        GuardError::UnknownOrReused => "unknown_or_reused",
        GuardError::Expired => "expired",
        GuardError::TargetMismatch { .. } => "target_mismatch",
        GuardError::VersionDrift { .. } => "version_drift",
    }
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "kitedive_doctor",
            "description": "Read-only offline diagnostics covering OS permissions, local voice models, and redacted gateway configuration (0 credentials).",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }
        },
        {
            "name": "kitedive_list_windows",
            "description": "List visible non-sensitive desktop windows with secrets redacted.",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }
        },
        {
            "name": "kitedive_observe",
            "description": "Observe a target window and issue a 30-second single-use observation_uuid bound to target_id and state version. Fails closed if SecureInput is active.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "token": {
                        "type": "string",
                        "description": "Window token returned by kitedive_list_windows."
                    },
                    "target": {
                        "type": "object",
                        "description": "Optional pre-resolved window target object."
                    }
                },
                "required": ["token"],
                "additionalProperties": false
            }
        },
        {
            "name": "kitedive_act",
            "description": "Execute a guarded desktop action (point, click, scroll, or type) requiring a fresh single-use observation_uuid and matching version.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "observation_uuid": {
                        "type": "string",
                        "description": "Single-use observation UUID issued by kitedive_observe."
                    },
                    "target_id": {
                        "type": "string",
                        "description": "Target identifier returned by kitedive_observe."
                    },
                    "version": {
                        "type": "integer",
                        "minimum": 1,
                        "description": "Observed monotonic state version for optimistic locking."
                    },
                    "w": {
                        "type": "number",
                        "description": "Observed window width."
                    },
                    "h": {
                        "type": "number",
                        "description": "Observed window height."
                    },
                    "action": {
                        "type": "object",
                        "properties": {
                            "kind": {
                                "type": "string",
                                "enum": ["point", "click", "scroll", "type"]
                            },
                            "note": { "type": "string" },
                            "x": { "type": "number" },
                            "y": { "type": "number" },
                            "text": { "type": "string" },
                            "lines": { "type": "integer" }
                        },
                        "required": ["kind", "note"],
                        "additionalProperties": false
                    }
                },
                "required": ["observation_uuid", "target_id", "version", "action", "w", "h"],
                "additionalProperties": false
            }
        }
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::thread;

    struct MockPlatform {
        secure_input: AtomicBool,
        windows: Mutex<Value>,
        capture: Mutex<Value>,
        act_calls: AtomicUsize,
        capture_calls: AtomicUsize,
    }

    impl MockPlatform {
        fn new() -> Self {
            Self {
                secure_input: AtomicBool::new(false),
                windows: Mutex::new(json!({
                    "windows": [
                        {
                            "token": "win-1",
                            "bundle": "com.apple.TextEdit",
                            "title": "Notes sk-live-secret999"
                        }
                    ]
                })),
                capture: Mutex::new(json!({
                    "w": 800,
                    "h": 600,
                    "controls": [
                        { "role": "AXTextArea", "title": "Draft sk-live-secret999" }
                    ],
                    "blankEditor": false,
                    "image": "BASE64_SHOULD_NOT_BE_RETURNED"
                })),
                act_calls: AtomicUsize::new(0),
                capture_calls: AtomicUsize::new(0),
            }
        }

        fn set_secure_input(&self, active: bool) {
            self.secure_input.store(active, Ordering::SeqCst);
        }

        fn act_call_count(&self) -> usize {
            self.act_calls.load(Ordering::SeqCst)
        }

        fn capture_call_count(&self) -> usize {
            self.capture_calls.load(Ordering::SeqCst)
        }
    }

    impl DesktopPlatform for MockPlatform {
        fn name(&self) -> &'static str {
            "mock"
        }

        fn call(&self, arg: Value) -> Result<Value, String> {
            match arg["op"].as_str() {
                Some("info") => Ok(json!({
                    "screen": true,
                    "ax": true,
                    "mic": true,
                    "secureInput": self.secure_input.load(Ordering::SeqCst),
                })),
                Some("key") => Ok(json!({ "key": "sk-live-keychain-secret-123456" })),
                Some("list") => Ok(self.windows.lock().unwrap().clone()),
                Some("find") => Ok(json!({
                    "token": arg["token"],
                    "windowId": 101,
                    "bundle": "com.apple.TextEdit",
                })),
                Some("capture") => {
                    self.capture_calls.fetch_add(1, Ordering::SeqCst);
                    Ok(self.capture.lock().unwrap().clone())
                }
                Some("act") => {
                    self.act_calls.fetch_add(1, Ordering::SeqCst);
                    Ok(json!({ "ok": true, "verified": true }))
                }
                Some("releaseKeys") => Ok(json!({ "ok": true })),
                other => Err(format!("unexpected op: {other:?}")),
            }
        }
    }

    fn call_tool(server: &McpServer<'_>, id: u64, name: &str, arguments: Value) -> (Value, bool) {
        let req = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": {
                "name": name,
                "arguments": arguments,
            }
        });
        let resp = server
            .handle_line(&req.to_string())
            .expect("tools/call must return response");
        assert!(resp.get("error").is_none(), "unexpected rpc error: {resp}");
        let result = &resp["result"];
        let is_error = result["isError"].as_bool().expect("isError must be bool");
        let text = result["content"][0]["text"]
            .as_str()
            .expect("content[0].text must be string");
        let payload: Value = serde_json::from_str(text).expect("tool text must be valid JSON");
        (payload, is_error)
    }

    fn safe_click_args(uuid: Option<&str>, target_id: &str, version: u64) -> Value {
        let mut args = json!({
            "target_id": target_id,
            "version": version,
            "w": 800,
            "h": 600,
            "action": {
                "kind": "click",
                "note": "点击保存草稿按钮",
                "x": 120,
                "y": 240
            }
        });
        if let Some(u) = uuid {
            args["observation_uuid"] = json!(u);
        }
        args
    }

    #[test]
    fn handshake_ping_and_tools_list() {
        let mock = MockPlatform::new();
        let server = McpServer::new(&mock);

        // initialize
        let init_resp = server
            .handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#)
            .expect("initialize returns response");
        assert_eq!(init_resp["jsonrpc"], "2.0");
        assert_eq!(init_resp["id"], 1);
        assert_eq!(init_resp["result"]["protocolVersion"], "2024-11-05");
        assert_eq!(init_resp["result"]["serverInfo"]["name"], "kitedive");
        assert!(init_resp["result"]["capabilities"]["tools"].is_object());

        // notifications/initialized -> None
        assert!(server
            .handle_line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#)
            .is_none());

        // blank line -> None
        assert!(server.handle_line("   \t  ").is_none());

        // ping
        let ping_resp = server
            .handle_line(r#"{"jsonrpc":"2.0","id":2,"method":"ping"}"#)
            .expect("ping returns response");
        assert_eq!(ping_resp["id"], 2);
        assert_eq!(ping_resp["result"], json!({}));

        // tools/list returns all 4 tools
        let list_resp = server
            .handle_line(r#"{"jsonrpc":"2.0","id":3,"method":"tools/list"}"#)
            .expect("tools/list returns response");
        let tools = list_resp["result"]["tools"]
            .as_array()
            .expect("tools array");
        let names: Vec<&str> = tools
            .iter()
            .filter_map(|t| t["name"].as_str())
            .collect();
        assert_eq!(
            names,
            vec![
                "kitedive_doctor",
                "kitedive_list_windows",
                "kitedive_observe",
                "kitedive_act",
            ]
        );

        // Unknown method -> -32601
        let unknown_method = server
            .handle_line(r#"{"jsonrpc":"2.0","id":4,"method":"does/not/exist"}"#)
            .expect("unknown method returns error");
        assert_eq!(unknown_method["error"]["code"], -32601);

        // Unknown tool -> -32602
        let unknown_tool = server
            .handle_line(
                r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"nope","arguments":{}}}"#,
            )
            .expect("unknown tool returns error");
        assert_eq!(unknown_tool["error"]["code"], -32602);
    }

    #[test]
    fn doctor_and_list_windows_redact_secrets() {
        let mock = MockPlatform::new();
        let server = McpServer::new(&mock);

        let (doc, is_err) = call_tool(&server, 1, "kitedive_doctor", json!({}));
        assert!(!is_err);
        assert_eq!(doc["mode"], "read-only-offline");
        assert_eq!(doc["permissions"]["screen"], true);
        assert_eq!(doc["gateway"]["keychainKeyConfigured"], true);
        let doc_str = doc.to_string();
        assert!(!doc_str.contains("sk-live-keychain-secret-123456"));

        let (wins, is_err) = call_tool(&server, 2, "kitedive_list_windows", json!({}));
        assert!(!is_err);
        let title = wins["windows"][0]["title"].as_str().unwrap();
        assert!(!title.contains("sk-live-secret999"), "leaked secret: {title}");
        assert!(title.contains("[REDACTED]"), "expected redaction: {title}");
    }

    #[test]
    fn blind_action_without_observation_uuid_is_rejected_with_zero_platform_calls() {
        let mock = MockPlatform::new();
        let server = McpServer::new(&mock);

        // Missing observation_uuid
        let (payload, is_err) =
            call_tool(&server, 1, "kitedive_act", safe_click_args(None, "win-1", 1));
        assert!(is_err);
        assert_eq!(payload["error"], "missing_observation");
        assert_eq!(mock.act_call_count(), 0);

        // Empty observation_uuid
        let (payload2, is_err2) = call_tool(
            &server,
            2,
            "kitedive_act",
            safe_click_args(Some("   "), "win-1", 1),
        );
        assert!(is_err2);
        assert_eq!(payload2["error"], "missing_observation");
        assert_eq!(mock.act_call_count(), 0);
    }

    #[test]
    fn observe_then_act_succeeds_once_and_rejects_replay() {
        let mock = MockPlatform::new();
        let server = McpServer::new(&mock);

        let (obs, is_err) = call_tool(&server, 1, "kitedive_observe", json!({ "token": "win-1" }));
        assert!(!is_err);
        let uuid = obs["observation_uuid"].as_str().unwrap().to_owned();
        assert_eq!(obs["target_id"], "win-1");
        assert_eq!(obs["version"], 1);
        assert_eq!(obs["ttl_secs"], 30);
        assert!(obs.get("image").is_none(), "raw image should be omitted");
        assert!(!obs.to_string().contains("sk-live-secret999"));

        // 1st act succeeds
        let (act1, is_err1) = call_tool(
            &server,
            2,
            "kitedive_act",
            safe_click_args(Some(&uuid), "win-1", 1),
        );
        assert!(!is_err1, "first act should succeed: {act1}");
        assert_eq!(act1["ok"], true);
        assert_eq!(mock.act_call_count(), 1);

        // 2nd act with same UUID is rejected as replay
        let (act2, is_err2) = call_tool(
            &server,
            3,
            "kitedive_act",
            safe_click_args(Some(&uuid), "win-1", 1),
        );
        assert!(is_err2);
        assert_eq!(act2["error"], "unknown_or_reused");
        assert_eq!(mock.act_call_count(), 1);
    }

    #[test]
    fn expired_observation_uuid_is_rejected() {
        let mock = MockPlatform::new();
        let server = McpServer::with_ttl(&mock, Duration::from_millis(20));

        let (obs, is_err) = call_tool(&server, 1, "kitedive_observe", json!({ "token": "win-1" }));
        assert!(!is_err);
        let uuid = obs["observation_uuid"].as_str().unwrap().to_owned();

        thread::sleep(Duration::from_millis(35));

        let (act, is_err) = call_tool(
            &server,
            2,
            "kitedive_act",
            safe_click_args(Some(&uuid), "win-1", 1),
        );
        assert!(is_err);
        assert_eq!(act["error"], "expired");
        assert_eq!(mock.act_call_count(), 0);
    }

    #[test]
    fn version_drift_rejects_stale_observation() {
        let mock = MockPlatform::new();
        let server = McpServer::new(&mock);

        // Observe #1 -> version 1
        let (obs1, is_err1) =
            call_tool(&server, 1, "kitedive_observe", json!({ "token": "win-1" }));
        assert!(!is_err1);
        let uuid1 = obs1["observation_uuid"].as_str().unwrap().to_owned();
        assert_eq!(obs1["version"], 1);

        // Observe #2 -> version 2
        let (obs2, is_err2) =
            call_tool(&server, 2, "kitedive_observe", json!({ "token": "win-1" }));
        assert!(!is_err2);
        assert_eq!(obs2["version"], 2);

        // Act with #1's UUID -> VersionDrift
        let (act, is_err) = call_tool(
            &server,
            3,
            "kitedive_act",
            safe_click_args(Some(&uuid1), "win-1", 1),
        );
        assert!(is_err);
        assert_eq!(act["error"], "version_drift");
        assert!(act["message"].as_str().unwrap().contains("VersionDrift"));
        assert_eq!(mock.act_call_count(), 0);
    }

    #[test]
    fn high_risk_action_is_blocked_even_with_valid_observation() {
        let mock = MockPlatform::new();
        let server = McpServer::new(&mock);

        let high_risk_cases = [
            ("click", "按下 Cmd+Q 退出", ""),
            ("click", "Click delete button", ""),
            ("type", "输入命令", "sudo rm -rf /tmp/demo"),
            ("click", "点击立即支付", ""),
        ];

        for (idx, (kind, note, text)) in high_risk_cases.iter().enumerate() {
            let id_base = (idx as u64) * 2 + 1;
            let (obs, is_err) =
                call_tool(&server, id_base, "kitedive_observe", json!({ "token": "win-1" }));
            assert!(!is_err);
            let uuid = obs["observation_uuid"].as_str().unwrap().to_owned();
            let version = obs["version"].as_u64().unwrap();

            let (act, is_err) = call_tool(
                &server,
                id_base + 1,
                "kitedive_act",
                json!({
                    "observation_uuid": uuid,
                    "target_id": "win-1",
                    "version": version,
                    "w": 800,
                    "h": 600,
                    "action": {
                        "kind": kind,
                        "note": note,
                        "text": text,
                        "x": 100,
                        "y": 100
                    }
                }),
            );
            assert!(is_err, "case {idx} ({note} / {text}) must be blocked");
            assert_eq!(act["error"], "high_risk_blocked");
        }

        assert_eq!(mock.act_call_count(), 0);
    }

    #[test]
    fn secure_input_blocks_both_observe_and_act_fail_closed() {
        let mock = MockPlatform::new();
        let server = McpServer::new(&mock);

        // First obtain a valid observation while SecureInput is inactive.
        let (obs, is_err) = call_tool(&server, 1, "kitedive_observe", json!({ "token": "win-1" }));
        assert!(!is_err);
        let uuid = obs["observation_uuid"].as_str().unwrap().to_owned();
        assert_eq!(mock.capture_call_count(), 1);

        // Enable SecureInput -> both observe and act must fail closed.
        mock.set_secure_input(true);

        let (obs_blocked, obs_err) =
            call_tool(&server, 2, "kitedive_observe", json!({ "token": "win-1" }));
        assert!(obs_err);
        assert_eq!(obs_blocked["error"], "secure_input_active");
        assert_eq!(mock.capture_call_count(), 1, "must not capture under SecureInput");

        let (act_blocked, act_err) = call_tool(
            &server,
            3,
            "kitedive_act",
            safe_click_args(Some(&uuid), "win-1", 1),
        );
        assert!(act_err);
        assert_eq!(act_blocked["error"], "secure_input_active");
        assert_eq!(mock.act_call_count(), 0);
    }

    #[test]
    fn serve_stdio_roundtrip_handles_multiple_requests_and_parse_error() {
        let mock = MockPlatform::new();
        let server = McpServer::new(&mock);

        let input = concat!(
            "\n",
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{}}\n",
            "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n",
            "{not-valid-json\n",
            "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"ping\"}\n",
            "{\"jsonrpc\":\"2.0\",\"id\":3}\n",
        );

        let mut output = Vec::new();
        server
            .serve_stdio(Cursor::new(input.as_bytes()), &mut output)
            .expect("serve_stdio should succeed");

        let out_str = String::from_utf8(output).expect("valid utf-8 output");
        let lines: Vec<Value> = out_str
            .lines()
            .map(|l| serde_json::from_str(l).expect("each line must be valid JSON"))
            .collect();

        // Expect 4 responses (blank line and notification produce no output).
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[0]["id"], 1);
        assert_eq!(lines[0]["result"]["protocolVersion"], "2024-11-05");
        assert_eq!(lines[1]["error"]["code"], -32700);
        assert_eq!(lines[2]["id"], 2);
        assert_eq!(lines[2]["result"], json!({}));
        assert_eq!(lines[3]["id"], 3);
        assert_eq!(lines[3]["error"]["code"], -32600);
    }
}
