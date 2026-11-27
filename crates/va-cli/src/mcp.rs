//! Built-in JSON-RPC 2.0 Model Context Protocol (MCP) server over stdio.
//!
//! Exposes Vibe Assembly's native tools to external agents (Hermes Agent, Claude Code, etc.):
//! * `vibe_assembly_list_blocks`: returns hash-anchored code blocks for a file.
//! * `vibe_assembly_patch_block`: applies deterministic hash-anchored edits with 1-hop recovery.
//! * `vibe_assembly_judge_diff`: evaluates a unified diff against anti-slop and minimalism rules.
//! * `vibe_assembly_session_dag`: queries DAG state, forks branches, or triggers rollback.
//! * `vibe_assembly_auto_combo`: returns optimal 6-role allocations from models or router.
//! * `vibe_assembly_computer_use_dry_run`: read-only pre-flight + dry-run of a
//!   Computer Use action batch against the fail-closed safety policy.

use std::collections::BTreeMap;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use va_core::knowledge::auto_combo;
use va_core::router_client::fetch_default;
use va_core::runtime::AtomicStateSync;
use va_harness::computer_use::{
    ComputerAction, ComputerUseRunner, DryRunDriver, PolicyDecision, SafetyPolicy, ScreenRect,
    ScreenshotScale, TargetContext,
};
use va_harness::diagnostics::{DiagnosticPinpointer, PinnedDiagnostic};
use va_harness::judge::{Judge, Verdict};
use va_harness::patcher::{apply_patch, segment_blocks, short_hash, PatchOp};
use va_harness::repomap::RepoMap;
use va_harness::review::parse_unified_diff;
use va_harness::session::{NodeKind, Session};
use va_harness::tournament::{CandidatePatch, SpeculativeTournament};

#[derive(Debug, Deserialize)]
pub struct JsonRpcRequest {
    #[allow(dead_code)]
    pub jsonrpc: String,
    pub id: Option<Value>,
    pub method: String,
    #[serde(default)]
    pub params: Option<Value>,
}

#[derive(Debug, Serialize)]
pub struct JsonRpcResponse {
    pub jsonrpc: &'static str,
    pub id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<Value>,
}

/// Run the stdio MCP server loop.
pub fn run_mcp_server(workspace_root: Option<&Path>) -> std::io::Result<()> {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    let mut handle = stdin.lock();
    let mut line = String::new();

    while handle.read_line(&mut line)? > 0 {
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            if let Some(resp) = handle_mcp_request(trimmed, workspace_root) {
                stdout.write_all(resp.as_bytes())?;
                stdout.write_all(b"\n")?;
                stdout.flush()?;
            }
        }
        line.clear();
    }
    Ok(())
}

/// Process a single JSON-RPC string, returning the serialized response (if not a notification).
pub fn handle_mcp_request(raw: &str, root: Option<&Path>) -> Option<String> {
    let req: JsonRpcRequest = match serde_json::from_str(raw) {
        Ok(r) => r,
        Err(e) => {
            let err_resp = json!({
                "jsonrpc": "2.0",
                "id": Value::Null,
                "error": {
                    "code": -32700,
                    "message": format!("Parse error: {e}")
                }
            });
            return Some(err_resp.to_string());
        }
    };

    let id = match req.id {
        Some(i) => i,
        None => {
            // Notification: no response required
            return None;
        }
    };

    let result = match req.method.as_str() {
        "initialize" => Ok(json!({
            "protocolVersion": "2024-11-05",
            "capabilities": {
                "tools": {}
            },
            "serverInfo": {
                "name": "vibe-assembly",
                "version": env!("CARGO_PKG_VERSION")
            }
        })),
        "notifications/initialized" => return None,
        "tools/list" => Ok(json!({
            "tools": [
                {
                    "name": "vibe_assembly_list_blocks",
                    "description": "List hash-anchored indentation-scoped code blocks for a file.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "file": {
                                "type": "string",
                                "description": "Path to the file to inspect"
                            }
                        },
                        "required": ["file"]
                    }
                },
                {
                    "name": "vibe_assembly_patch_block",
                    "description": "Apply a deterministic hash-anchored patch to a file block with 1-hop recovery.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "file": { "type": "string", "description": "Target file path" },
                            "target_hash": { "type": "string", "description": "Block hash in hex (e.g. '3A7F' or 64-bit)" },
                            "replacement": { "type": "string", "description": "Replacement source text" },
                            "expected_file_hash": { "type": "integer", "description": "Optional whole-file staleness hash" }
                        },
                        "required": ["file", "target_hash", "replacement"]
                    }
                },
                {
                    "name": "vibe_assembly_judge_diff",
                    "description": "Evaluate a unified diff against anti-slop and minimalism rules (blocks unwrap in production, comments, churn).",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "diff": { "type": "string", "description": "Unified diff text" }
                        },
                        "required": ["diff"]
                    }
                },
                {
                    "name": "vibe_assembly_session_dag",
                    "description": "Inspect or mutate the transactional session trajectory DAG (status, fork, rollback, compact).",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "action": { "type": "string", "enum": ["status", "fork", "rollback", "compact"] },
                            "node_id": { "type": "integer", "description": "Target node ID for fork or rollback" },
                            "reason": { "type": "string", "description": "Reason for fork" },
                            "from_id": { "type": "integer", "description": "Start node ID for compaction" },
                            "to_id": { "type": "integer", "description": "End node ID for compaction" },
                            "summary": { "type": "string", "description": "Summary payload for compaction" }
                        },
                        "required": ["action"]
                    }
                },
                {
                    "name": "vibe_assembly_auto_combo",
                    "description": "Compute optimal 6-role model allocation for Boss, Code, Debug, Judge, Chat, Hermes.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "models": {
                                "type": "array",
                                "items": { "type": "string" },
                                "description": "Optional list of model IDs; if omitted queries live router"
                            }
                        }
                    }
                },
                {
                    "name": "vibe_assembly_repomap",
                    "description": "Generate a compact, hash-anchored repository symbol map within a token budget.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "max_tokens": {
                                "type": "integer",
                                "description": "Maximum token budget for repomap (default 2048)"
                            },
                            "priority": {
                                "type": "array",
                                "items": { "type": "string" },
                                "description": "Priority file paths to render first"
                            }
                        }
                    }
                },
                {
                    "name": "vibe_assembly_diagnose_blocks",
                    "description": "Parse compiler errors (JSON or text) and pinpoint exact hash-anchored code blocks and snippets.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "command": {
                                "type": "string",
                                "description": "Optional compiler command (default: `cargo check --message-format=json`)"
                            },
                            "output": {
                                "type": "string",
                                "description": "Optional raw compiler output to pin directly"
                            }
                        }
                    }
                },
                {
                    "name": "vibe_assembly_tournament_step",
                    "description": "Run a speculative multi-branch tournament evaluating competing candidate patches and merge winner.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "candidates": {
                                "type": "array",
                                "items": {
                                    "type": "object",
                                    "properties": {
                                        "id": { "type": "string" },
                                        "description": { "type": "string" },
                                        "patches": {
                                            "type": "array",
                                            "items": {
                                                "type": "object",
                                                "properties": {
                                                    "file": { "type": "string" },
                                                    "target_hash": { "type": "string" },
                                                    "replacement": { "type": "string" }
                                                },
                                                "required": ["file", "target_hash", "replacement"]
                                            }
                                        },
                                        "cost_micros": { "type": "integer" },
                                        "latency_ms": { "type": "integer" }
                                    },
                                    "required": ["id", "description", "patches"]
                                }
                            },
                            "verification_command": {
                                "type": "string",
                                "description": "Optional verification command (e.g. `cargo check`)"
                            }
                        },
                        "required": ["candidates"]
                    }
                },
                {
                    "name": "vibe_assembly_propose_probe_compose",
                    "description": "Run the Harness² Propose -> Probe -> Compose contrastive loop: fast path on first-try success, else fork invariant/domain branches, probe with sandbox+judge, and merge the winner.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "verification_command": {
                                "type": "string",
                                "description": "Verification command (default: language lens command)"
                            },
                            "k": {
                                "type": "integer",
                                "description": "Opt-in probing rounds (0 = fast path only)"
                            }
                        }
                    }
                },
                {
                    "name": "vibe_assembly_query_experience",
                    "description": "Query durable .ai/EXPERIENCE.md lessons, optionally filtered by language/domain.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "language": { "type": "string" },
                            "domain": { "type": "string" }
                        }
                    }
                },
                {
                    "name": "vibe_assembly_computer_use_dry_run",
                    "description": "Read-only: validate a proposed Computer Use action batch against the default fail-closed SafetyPolicy and simulate it with the DryRunDriver (never touches the OS). Returns verdict allowed | needs_approval | takeover_required | denied with reasons.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "actions": {
                                "type": "array",
                                "description": "Ordered action batch, e.g. [{\"type\":\"screenshot\"},{\"type\":\"click\",\"button\":\"left\",\"x\":10,\"y\":20}]"
                            },
                            "target": {
                                "type": "object",
                                "description": "Optional TargetContext {app_name, window_title, domain, field_hint, is_password_or_payment}"
                            },
                            "approved": {
                                "type": "boolean",
                                "description": "Whether a human approved this mutating batch (default false)"
                            },
                            "allowed_apps": {
                                "type": "array",
                                "items": { "type": "string" },
                                "description": "Optional app allowlist for this dry-run simulation only"
                            }
                        },
                        "required": ["actions"]
                    }
                }
            ]
        })),
        "tools/call" => {
            let params = req.params.unwrap_or(Value::Null);
            let tool_name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            execute_tool(tool_name, &args, root)
        }
        other => Err(json!({
            "code": -32601,
            "message": format!("Method not found: {other}")
        })),
    };

    let resp = match result {
        Ok(val) => JsonRpcResponse {
            jsonrpc: "2.0",
            id,
            result: Some(val),
            error: None,
        },
        Err(err) => JsonRpcResponse {
            jsonrpc: "2.0",
            id,
            result: None,
            error: Some(err),
        },
    };

    serde_json::to_string(&resp).ok()
}

fn execute_tool(name: &str, args: &Value, root: Option<&Path>) -> Result<Value, Value> {
    match name {
        "vibe_assembly_list_blocks" => {
            let file_str = args.get("file").and_then(|v| v.as_str()).ok_or_else(
                || json!({"code": -32602, "message": "Missing required argument `file`"}),
            )?;
            let path = resolve_path(file_str, root)?;
            let content = std::fs::read_to_string(&path).map_err(|e| {
                json!({"code": -32000, "message": format!("Cannot read file {}: {e}", path.display())})
            })?;
            let blocks = segment_blocks(&content);
            let items: Vec<Value> = blocks
                .iter()
                .map(|b| {
                    json!({
                        "start_line": b.start_line,
                        "end_line": b.end_line,
                        "short_hash": short_hash(b.hash),
                        "full_hash": b.hash,
                        "signature": b.signature
                    })
                })
                .collect();

            Ok(json!({
                "content": [{
                    "type": "text",
                    "text": serde_json::to_string_pretty(&items).unwrap_or_default()
                }],
                "isError": false
            }))
        }
        "vibe_assembly_patch_block" => {
            let file_str = args.get("file").and_then(|v| v.as_str()).ok_or_else(
                || json!({"code": -32602, "message": "Missing required argument `file`"}),
            )?;
            let target_str = args.get("target_hash").and_then(|v| v.as_str()).ok_or_else(|| {
                json!({"code": -32602, "message": "Missing required argument `target_hash`"})
            })?;
            let replacement = args.get("replacement").and_then(|v| v.as_str()).ok_or_else(|| {
                json!({"code": -32602, "message": "Missing required argument `replacement`"})
            })?;
            let expected_file_hash = args.get("expected_file_hash").and_then(|v| v.as_u64());

            let path = resolve_path(file_str, root)?;
            let content = std::fs::read_to_string(&path).map_err(|e| {
                json!({"code": -32000, "message": format!("Cannot read file {}: {e}", path.display())})
            })?;

            let target_hash = parse_hash_val(target_str, &content).ok_or_else(
                || json!({"code": -32602, "message": format!("Invalid or ambiguous target hash: {target_str}")}),
            )?;

            let mut op = PatchOp::new(target_hash, replacement);
            if let Some(efh) = expected_file_hash {
                op = op.with_expected_file_hash(efh);
            }

            match apply_patch(&content, &op) {
                Ok(updated) => {
                    AtomicStateSync::write_atomic(&path, updated.as_bytes()).map_err(|e| {
                        json!({"code": -32000, "message": format!("Cannot write file {}: {e}", path.display())})
                    })?;
                    Ok(json!({
                        "content": [{
                            "type": "text",
                            "text": format!("Successfully patched {} ({} bytes)", path.display(), updated.len())
                        }],
                        "isError": false
                    }))
                }
                Err(e) => Ok(json!({
                    "content": [{
                        "type": "text",
                        "text": format!("Patch rejected: {e}")
                    }],
                    "isError": true
                })),
            }
        }
        "vibe_assembly_judge_diff" => {
            let diff = args.get("diff").and_then(|v| v.as_str()).ok_or_else(
                || json!({"code": -32602, "message": "Missing required argument `diff`"}),
            )?;

            let (lines, numbers) = parse_unified_diff(diff);
            let judge = Judge::with_defaults();
            let verdict = judge.review(&lines, &numbers);

            let result_json = match verdict {
                Verdict::Pass => json!({
                    "verdict": "pass",
                    "findings": []
                }),
                Verdict::Reject(findings) => {
                    let feedback = Judge::feedback(&findings);
                    json!({
                        "verdict": "reject",
                        "feedback": feedback,
                        "findings": findings.iter().map(|f| format!("{f}")).collect::<Vec<_>>()
                    })
                }
            };

            Ok(json!({
                "content": [{
                    "type": "text",
                    "text": serde_json::to_string_pretty(&result_json).unwrap_or_default()
                }],
                "isError": false
            }))
        }
        "vibe_assembly_session_dag" => {
            let action = args
                .get("action")
                .and_then(|v| v.as_str())
                .unwrap_or("status");
            let session_path = root
                .map(|r| r.join(".ai").join("session.jsonl"))
                .unwrap_or_else(|| PathBuf::from(".ai/session.jsonl"));

            let mut session = if session_path.exists() {
                let raw = std::fs::read_to_string(&session_path).unwrap_or_default();
                Session::from_jsonl(&raw).unwrap_or_default()
            } else {
                Session::new()
            };

            match action {
                "status" => {
                    let path = session.current_path().unwrap_or_default();
                    let labels = session.kind_labels();
                    let cost = session.total_cost_micros();
                    let latency = session.total_latency_ms();

                    let status_val = json!({
                        "len": session.len(),
                        "head": session.head(),
                        "current_path": path,
                        "labels": labels,
                        "total_cost_micros": cost,
                        "total_latency_ms": latency
                    });

                    Ok(json!({
                        "content": [{
                            "type": "text",
                            "text": serde_json::to_string_pretty(&status_val).unwrap_or_default()
                        }],
                        "isError": false
                    }))
                }
                "fork" => {
                    let node_id = args.get("node_id").and_then(|v| v.as_u64()).ok_or_else(
                        || json!({"code": -32602, "message": "Missing `node_id` for fork"}),
                    )?;
                    let reason = args
                        .get("reason")
                        .and_then(|v| v.as_str())
                        .unwrap_or("agent fork");
                    let fork_id = session.fork(node_id, reason).map_err(
                        |e| json!({"code": -32000, "message": format!("Fork error: {e}")}),
                    )?;
                    let _ =
                        AtomicStateSync::write_atomic(&session_path, session.to_jsonl().as_bytes());

                    Ok(json!({
                        "content": [{
                            "type": "text",
                            "text": format!("Forked at node {node_id} -> new fork node {fork_id}")
                        }],
                        "isError": false
                    }))
                }
                "rollback" => {
                    let to_id = args.get("node_id").and_then(|v| v.as_u64());
                    if let Some(id) = to_id {
                        session.rollback(id).map_err(
                            |e| json!({"code": -32000, "message": format!("Rollback error: {e}")}),
                        )?;
                    } else {
                        session.rollback_to_last_verified().map_err(|e| {
                            json!({"code": -32000, "message": format!("Rollback to verified error: {e}")})
                        })?;
                    }
                    let _ =
                        AtomicStateSync::write_atomic(&session_path, session.to_jsonl().as_bytes());

                    Ok(json!({
                        "content": [{
                            "type": "text",
                            "text": format!("Rolled back; new head is {:?}", session.head())
                        }],
                        "isError": false
                    }))
                }
                "compact" => {
                    let from_id = args.get("from_id").and_then(|v| v.as_u64()).ok_or_else(
                        || json!({"code": -32602, "message": "Missing `from_id` for compact"}),
                    )?;
                    let to_id = args.get("to_id").and_then(|v| v.as_u64()).ok_or_else(
                        || json!({"code": -32602, "message": "Missing `to_id` for compact"}),
                    )?;
                    let summary = args.get("summary").and_then(|v| v.as_str()).ok_or_else(
                        || json!({"code": -32602, "message": "Missing `summary` for compact"}),
                    )?;

                    let mut surface = session.context_surface().map_err(|e| {
                        json!({"code": -32000, "message": format!("Context surface error: {e}")})
                    })?;
                    surface.compact_range(from_id, to_id, summary).map_err(
                        |e| json!({"code": -32000, "message": format!("Compaction error: {e}")}),
                    )?;
                    // Persist the compaction as a DAG node, exactly like the
                    // CLI; a surface-only compact was a silent no-op.
                    session.push(NodeKind::Compacted {
                        start: from_id,
                        end: to_id,
                        summary: summary.to_string(),
                    });
                    let _ = session.commit();
                    let _ =
                        AtomicStateSync::write_atomic(&session_path, session.to_jsonl().as_bytes());

                    Ok(json!({
                        "content": [{
                            "type": "text",
                            "text": format!("Compacted nodes {from_id}..{to_id}; surface now has {} items", surface.len())
                        }],
                        "isError": false
                    }))
                }
                other => Err(json!({
                    "code": -32602,
                    "message": format!("Unknown DAG action: {other}")
                })),
            }
        }
        "vibe_assembly_auto_combo" => {
            let models: Vec<String> =
                if let Some(arr) = args.get("models").and_then(|v| v.as_array()) {
                    arr.iter()
                        .filter_map(|x| x.as_str().map(String::from))
                        .collect()
                } else {
                    let gw = fetch_default();
                    if gw.is_live() {
                        gw.model_names()
                    } else {
                        vec![
                            "claude-opus".into(),
                            "qwen3-coder".into(),
                            "deepseek-r1".into(),
                            "gemini-2.0-flash".into(),
                        ]
                    }
                };

            let assignments = auto_combo(&models, 0.5);
            let mut out_map = BTreeMap::new();
            for a in assignments {
                out_map.insert(
                    a.role.as_str().to_string(),
                    json!({
                        "model": a.model,
                        "score": a.score
                    }),
                );
            }

            Ok(json!({
                "content": [{
                    "type": "text",
                    "text": serde_json::to_string_pretty(&out_map).unwrap_or_default()
                }],
                "isError": false
            }))
        }
        "vibe_assembly_repomap" => {
            let budget = args
                .get("max_tokens")
                .and_then(|v| v.as_u64())
                .unwrap_or(2048) as usize;
            let priority_files: Vec<PathBuf> = args
                .get("priority")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|s| s.as_str().map(PathBuf::from))
                        .collect()
                })
                .unwrap_or_default();

            let r = root.unwrap_or_else(|| Path::new("."));
            let repomap = RepoMap::scan(r);
            let rendered = repomap.render_within_budget(budget, &priority_files);

            Ok(json!({
                "content": [{
                    "type": "text",
                    "text": rendered
                }],
                "isError": false
            }))
        }
        "vibe_assembly_diagnose_blocks" => {
            let r = root.unwrap_or_else(|| Path::new("."));
            let output_text = if let Some(raw) = args.get("output").and_then(|v| v.as_str()) {
                raw.to_string()
            } else {
                let cmd = args
                    .get("command")
                    .and_then(|v| v.as_str())
                    .unwrap_or("cargo check --message-format=json");
                let (prog, arg) = if cfg!(windows) {
                    ("cmd", "/C")
                } else {
                    ("sh", "-c")
                };
                let out = std::process::Command::new(prog)
                    .arg(arg)
                    .arg(cmd)
                    .current_dir(r)
                    .output()
                    .map_err(|e| json!({"code": -32000, "message": format!("Command execution failed: {e}")}))?;
                format!(
                    "{}\n{}",
                    String::from_utf8_lossy(&out.stdout),
                    String::from_utf8_lossy(&out.stderr)
                )
            };

            let pinned = DiagnosticPinpointer::pin_from_output(r, &output_text);
            let feedback = PinnedDiagnostic::format_feedback(&pinned);

            Ok(json!({
                "content": [{
                    "type": "text",
                    "text": if feedback.is_empty() {
                        "No compiler diagnostics found on code blocks.".to_string()
                    } else {
                        feedback
                    }
                }],
                "isError": false
            }))
        }
        "vibe_assembly_tournament_step" => {
            let r = root.unwrap_or_else(|| Path::new("."));
            let candidates_val = args
                .get("candidates")
                .and_then(|v| v.as_array())
                .ok_or_else(
                    || json!({"code": -32602, "message": "Missing required argument `candidates`"}),
                )?;

            let mut candidates = Vec::new();
            for c_val in candidates_val {
                let id = c_val
                    .get("id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("cand")
                    .to_string();
                let description = c_val
                    .get("description")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let patches_val = c_val.get("patches").and_then(|v| v.as_array()).ok_or_else(
                    || json!({"code": -32602, "message": "Candidate missing `patches` array"}),
                )?;

                let mut patches = Vec::new();
                for p_val in patches_val {
                    let file_str = p_val.get("file").and_then(|v| v.as_str()).ok_or_else(
                        || json!({"code": -32602, "message": "Patch missing `file`"}),
                    )?;
                    let target_str = p_val
                        .get("target_hash")
                        .and_then(|v| v.as_str())
                        .ok_or_else(
                            || json!({"code": -32602, "message": "Patch missing `target_hash`"}),
                        )?;
                    let replacement = p_val
                        .get("replacement")
                        .and_then(|v| v.as_str())
                        .ok_or_else(
                            || json!({"code": -32602, "message": "Patch missing `replacement`"}),
                        )?;

                    let file_path = PathBuf::from(file_str);
                    let full = r.join(&file_path);
                    let content = std::fs::read_to_string(&full).unwrap_or_default();
                    let target_hash = parse_hash_val(target_str, &content).unwrap_or(0);
                    let op = PatchOp::new(target_hash, replacement);
                    patches.push((file_path, op));
                }

                candidates.push(CandidatePatch {
                    id,
                    description,
                    patches,
                    cost_micros: c_val
                        .get("cost_micros")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0),
                    latency_ms: c_val
                        .get("latency_ms")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0),
                });
            }

            let session_path = r.join(".ai").join("session.jsonl");
            let mut session = if session_path.exists() {
                let raw = std::fs::read_to_string(&session_path).unwrap_or_default();
                Session::from_jsonl(&raw).unwrap_or_default()
            } else {
                Session::new()
            };

            let mut tournament = SpeculativeTournament::new(r);
            if let Some(cmd) = args.get("verification_command").and_then(|v| v.as_str()) {
                tournament = tournament.with_verification_command(cmd);
            }

            let outcome = tournament.run(&mut session, &candidates).map_err(
                |e| json!({"code": -32000, "message": format!("Tournament failed: {e}")}),
            )?;

            let _ = std::fs::write(&session_path, session.to_jsonl());

            Ok(json!({
                "content": [{
                    "type": "text",
                    "text": serde_json::to_string_pretty(&outcome).unwrap_or_default()
                }],
                "isError": false
            }))
        }
        "vibe_assembly_propose_probe_compose" => {
            let r = root.unwrap_or_else(|| Path::new("."));
            let k = args.get("k").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let command = args
                .get("verification_command")
                .and_then(|v| v.as_str())
                .unwrap_or("cargo check")
                .to_string();

            let session_path = r.join(".ai").join("session.jsonl");
            let mut session = if session_path.exists() {
                let raw = std::fs::read_to_string(&session_path).unwrap_or_default();
                Session::from_jsonl(&raw).unwrap_or_default()
            } else {
                Session::new()
            };

            let mut verifier = va_harness::recursive::SandboxJudgeVerifier::new(r);
            let recursive = va_harness::recursive::RecursiveLoop::new(
                r,
                va_harness::recursive::RecursiveConfig { k },
            );
            let outcome = recursive.execute_step(&mut session, &mut verifier, &command, &[], None);
            let _ = std::fs::write(&session_path, session.to_jsonl());

            Ok(json!({
                "content": [{
                    "type": "text",
                    "text": serde_json::to_string_pretty(&json!({
                        "fast_path": outcome.fast_path,
                        "passed": outcome.passed,
                        "probes": outcome.probes,
                        "winner": outcome.winner.map(|w| format!("{w:?}")),
                        "merged_node": outcome.merged_node,
                        "lesson_recorded": outcome.lesson_recorded
                    })).unwrap_or_default()
                }],
                "isError": false
            }))
        }
        "vibe_assembly_query_experience" => {
            let r = root.unwrap_or_else(|| Path::new("."));
            let language = args.get("language").and_then(|v| v.as_str()).unwrap_or("");
            let domain = args.get("domain").and_then(|v| v.as_str()).unwrap_or("");
            let store = va_harness::experience::ExperienceStore::load(r);
            let lessons = store.lessons_for(language, domain);
            Ok(json!({
                "content": [{
                    "type": "text",
                    "text": serde_json::to_string_pretty(&json!({
                        "count": lessons.len(),
                        "lessons": lessons
                    })).unwrap_or_default()
                }],
                "isError": false
            }))
        }
        "vibe_assembly_computer_use_dry_run" => {
            let actions_value = args.get("actions").cloned().ok_or_else(
                || json!({"code": -32602, "message": "Missing required argument `actions`"}),
            )?;
            let actions: Vec<ComputerAction> = serde_json::from_value(actions_value).map_err(
                |e| json!({"code": -32602, "message": format!("Invalid `actions`: {e}")}),
            )?;
            let target: TargetContext = match args.get("target") {
                Some(t) => serde_json::from_value(t.clone()).map_err(
                    |e| json!({"code": -32602, "message": format!("Invalid `target`: {e}")}),
                )?,
                None => TargetContext::default(),
            };
            let approved = args
                .get("approved")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let mut policy = SafetyPolicy::default();
            if let Some(apps) = args.get("allowed_apps") {
                policy.allowed_apps = serde_json::from_value(apps.clone()).map_err(
                    |e| json!({"code": -32602, "message": format!("Invalid `allowed_apps`: {e}")}),
                )?;
            }
            let preflight = policy.preflight(&actions, &target);
            let aborted = std::sync::atomic::AtomicBool::new(false);
            let mut driver = DryRunDriver::new(target.clone());
            let result = ComputerUseRunner::new().run_batch(
                &mut driver,
                &policy,
                &actions,
                &target,
                approved,
                Some("mcp"),
                &aborted,
                &ScreenshotScale::uniform(1.0),
                &ScreenRect {
                    x: 0.0,
                    y: 0.0,
                    width: 1920.0,
                    height: 1080.0,
                },
            );
            let (verdict, executed, audit_entries, stopped_reason) = match &result {
                Ok(report) => {
                    let verdict = match report.stopped_reason.as_deref() {
                        Some("takeover_required") => PolicyDecision::RequireTakeover.as_str(),
                        Some("needs_approval") => PolicyDecision::NeedsApproval.as_str(),
                        _ => PolicyDecision::Allowed.as_str(),
                    };
                    (
                        verdict,
                        report.executed,
                        report.audit.len(),
                        report.stopped_reason.clone(),
                    )
                }
                Err(e) => (PolicyDecision::Denied.as_str(), 0, 0, Some(e.to_string())),
            };
            let payload = json!({
                "verdict": verdict,
                "reasons": preflight.reasons,
                "executed": executed,
                "audit_entries": audit_entries,
                "stopped_reason": stopped_reason,
                "dry_run": true
            });
            Ok(json!({
                "content": [{
                    "type": "text",
                    "text": serde_json::to_string_pretty(&payload).unwrap_or_default()
                }],
                "isError": false
            }))
        }
        unknown => Err(json!({
            "code": -32601,
            "message": format!("Unknown tool: {unknown}")
        })),
    }
}

/// Resolve a tool-supplied file path strictly inside the workspace. MCP
/// callers get the same confinement the engine enforces: no `..` traversal,
/// no drive-relative prefixes, no NTFS alternate data streams, and absolute
/// paths only when they already sit under the root.
fn resolve_path(p: &str, root: Option<&Path>) -> Result<PathBuf, Value> {
    let bad =
        || json!({"code": -32602, "message": format!("path must stay inside the workspace: {p}")});
    let base = match root {
        Some(r) => r.to_path_buf(),
        None => std::env::current_dir().map_err(|_| bad())?,
    };
    let path = PathBuf::from(p);
    if path
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(bad());
    }
    if path.is_absolute() {
        if path.starts_with(&base) {
            Ok(path)
        } else {
            Err(bad())
        }
    } else {
        if path
            .components()
            .any(|c| matches!(c, std::path::Component::Prefix(_)))
            || p.contains(':')
        {
            return Err(bad());
        }
        Ok(base.join(path))
    }
}

/// Resolve a full or 4-hex short hash. A short hash matching more than one
/// block is ambiguous and rejected - never silently resolved to the first.
fn parse_hash_val(text: &str, source: &str) -> Option<u64> {
    let t = text.trim().trim_start_matches('#');
    if t.len() <= 4 && !t.is_empty() {
        let blocks = segment_blocks(source);
        let matches: Vec<u64> = blocks
            .iter()
            .filter(|b| short_hash(b.hash).eq_ignore_ascii_case(t))
            .map(|b| b.hash)
            .collect();
        match matches.len() {
            1 => return Some(matches[0]),
            n if n > 1 => return None,
            _ => {}
        }
        return u64::from_str_radix(t, 16).ok().map(|h| h << 48);
    }
    u64::from_str_radix(t, 16).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mcp_initialize() {
        let req = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {}
        })
        .to_string();

        let resp_str = handle_mcp_request(&req, None).expect("must produce response");
        let resp: Value = serde_json::from_str(&resp_str).unwrap();
        assert_eq!(resp["id"], 1);
        assert_eq!(resp["result"]["serverInfo"]["name"], "vibe-assembly");
        assert_eq!(
            resp["result"]["serverInfo"]["version"],
            env!("CARGO_PKG_VERSION")
        );
    }

    #[test]
    fn test_mcp_tools_list() {
        let req = json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/list",
            "params": {}
        })
        .to_string();

        let resp_str = handle_mcp_request(&req, None).expect("must produce response");
        let resp: Value = serde_json::from_str(&resp_str).unwrap();
        let tools = resp["result"]["tools"].as_array().unwrap();
        let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
        assert!(names.contains(&"vibe_assembly_list_blocks"));
        assert!(names.contains(&"vibe_assembly_patch_block"));
        assert!(names.contains(&"vibe_assembly_judge_diff"));
        assert!(names.contains(&"vibe_assembly_session_dag"));
        assert!(names.contains(&"vibe_assembly_auto_combo"));
        assert!(names.contains(&"vibe_assembly_repomap"));
        assert!(names.contains(&"vibe_assembly_diagnose_blocks"));
        assert!(names.contains(&"vibe_assembly_tournament_step"));
        assert!(names.contains(&"vibe_assembly_computer_use_dry_run"));
    }

    #[test]
    fn mcp_computer_use_dry_run_verdicts() {
        let root = mcp_temp_root("cu");
        let target = json!({
            "app_name": "TestApp", "window_title": "Doc",
            "domain": null, "field_hint": null, "is_password_or_payment": false
        });
        let payload = |resp: &Value| -> Value {
            let text = resp["result"]["content"][0]["text"]
                .as_str()
                .expect("text payload");
            serde_json::from_str(text).unwrap()
        };
        // Read-only batch, allowlisted app: allowed and executed in dry-run.
        let resp = call_tool(
            &root,
            "vibe_assembly_computer_use_dry_run",
            json!({
                "actions": [{ "type": "screenshot" }, { "type": "wait", "ms": 5 }],
                "target": target,
                "allowed_apps": ["TestApp"]
            }),
        );
        let body = payload(&resp);
        assert_eq!(body["verdict"], "allowed", "resp: {resp}");
        assert_eq!(body["executed"], 2);
        // Mutating batch without approval: needs_approval, nothing executed.
        let resp = call_tool(
            &root,
            "vibe_assembly_computer_use_dry_run",
            json!({
                "actions": [{ "type": "click", "button": "left", "x": 10, "y": 10 }],
                "target": target,
                "allowed_apps": ["TestApp"]
            }),
        );
        let body = payload(&resp);
        assert_eq!(body["verdict"], "needs_approval", "resp: {resp}");
        assert_eq!(body["executed"], 0);
        // Sensitive target: takeover_required even for a screenshot.
        let mut sensitive = target.clone();
        sensitive["is_password_or_payment"] = json!(true);
        let resp = call_tool(
            &root,
            "vibe_assembly_computer_use_dry_run",
            json!({
                "actions": [{ "type": "screenshot" }],
                "target": sensitive,
                "allowed_apps": ["TestApp"]
            }),
        );
        let body = payload(&resp);
        assert_eq!(body["verdict"], "takeover_required", "resp: {resp}");
        assert_eq!(body["executed"], 0);
        // Unknown app under the default policy: denied.
        let resp = call_tool(
            &root,
            "vibe_assembly_computer_use_dry_run",
            json!({
                "actions": [{ "type": "screenshot" }],
                "target": target
            }),
        );
        let body = payload(&resp);
        assert_eq!(body["verdict"], "denied", "resp: {resp}");
    }

    #[test]
    fn test_mcp_judge_diff_call() {
        let clean_diff = "\
--- a/src/lib.rs
+++ b/src/lib.rs
@@ -1,3 +1,4 @@
 fn test() {
+    let x = 1;
 }
";
        let req = json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "vibe_assembly_judge_diff",
                "arguments": {
                    "diff": clean_diff
                }
            }
        })
        .to_string();

        let resp_str = handle_mcp_request(&req, None).expect("must produce response");
        let resp: Value = serde_json::from_str(&resp_str).unwrap();
        assert_eq!(resp["result"]["isError"], false);
        let text = resp["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("\"verdict\": \"pass\""));
    }

    fn mcp_temp_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("va-mcp-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(".ai")).unwrap();
        std::fs::write(dir.join("lib.rs"), "pub fn a() -> u32 {\n    1\n}\n").unwrap();
        dir
    }

    fn call_tool(root: &Path, name: &str, arguments: Value) -> Value {
        let req = json!({
            "jsonrpc": "2.0",
            "id": 9,
            "method": "tools/call",
            "params": { "name": name, "arguments": arguments }
        })
        .to_string();
        let resp_str = handle_mcp_request(&req, Some(root)).expect("response");
        serde_json::from_str(&resp_str).unwrap()
    }

    #[test]
    fn mcp_paths_are_confined_to_the_workspace() {
        let root = mcp_temp_root("confine");
        for evil in [
            "../outside.rs",
            "lib.rs:stream",
            "C:escape.rs",
            "C:/Windows/system32/config/SAM",
        ] {
            let resp = call_tool(&root, "vibe_assembly_list_blocks", json!({ "file": evil }));
            assert_eq!(
                resp["error"]["code"], -32602,
                "{evil} must be rejected: {resp}"
            );
        }
        let ok = call_tool(
            &root,
            "vibe_assembly_list_blocks",
            json!({ "file": "lib.rs" }),
        );
        assert_eq!(ok["result"]["isError"], false);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn mcp_ambiguous_short_hash_is_rejected_not_first_match() {
        // Birthday-search two distinct blocks whose 16-bit short hashes collide.
        let mut seen: std::collections::HashMap<u16, String> = std::collections::HashMap::new();
        let mut collision: Option<(String, String, u16)> = None;
        for i in 0..20_000u32 {
            let body = format!("pub fn f{i}() -> u32 {{\n    {i}\n}}");
            let lines: Vec<&str> = body.lines().collect();
            let short = (va_harness::patcher::hash_block(&lines) >> 48) as u16;
            if let Some(prev) = seen.get(&short) {
                if prev != &body {
                    collision = Some((prev.clone(), body.clone(), short));
                    break;
                }
            } else {
                seen.insert(short, body);
            }
        }
        let (a, b, short) = collision.expect("a 16-bit collision within 20k samples");
        // No blank separator: each body segments into exactly one block, so
        // the block hashes equal the body hashes searched above.
        let source = format!("{a}\n{b}\n");
        let blocks = segment_blocks(&source);
        assert_eq!(blocks.len(), 2, "premise: two independent blocks");
        let tag = format!("{short:04X}");
        assert_eq!(
            parse_hash_val(&tag, &source),
            None,
            "ambiguous short hash must fail closed"
        );
        let unique_source = format!("{a}\n");
        assert!(parse_hash_val(&tag, &unique_source).is_some());
    }

    #[test]
    fn mcp_compact_persists_a_dag_node() {
        let root = mcp_temp_root("compact");
        let session_path = root.join(".ai").join("session.jsonl");
        let mut session = Session::new();
        // push chains off the committed head, so commit after every node.
        session.push(NodeKind::Prompt {
            role: "user".into(),
            text: "task".into(),
        });
        session.commit().unwrap();
        session.push(NodeKind::Thought {
            text: "plan".into(),
        });
        session.commit().unwrap();
        session.push(NodeKind::Verification {
            passed: true,
            detail: "baseline".into(),
        });
        session.commit().unwrap();
        std::fs::write(&session_path, session.to_jsonl()).unwrap();

        let resp = call_tool(
            &root,
            "vibe_assembly_session_dag",
            json!({ "action": "compact", "from_id": 1, "to_id": 2, "summary": "s" }),
        );
        assert_eq!(resp["result"]["isError"], false, "{resp}");
        let persisted = std::fs::read_to_string(&session_path).unwrap();
        assert!(
            persisted.contains("\"type\":\"compacted\""),
            "compact must persist a DAG node, not just mutate a local surface; file:\n{persisted}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn test_mcp_auto_combo_call() {
        let req = json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": {
                "name": "vibe_assembly_auto_combo",
                "arguments": {
                    "models": ["claude-opus", "qwen3-coder", "deepseek-r1", "gemini-flash"]
                }
            }
        })
        .to_string();

        let resp_str = handle_mcp_request(&req, None).expect("must produce response");
        let resp: Value = serde_json::from_str(&resp_str).unwrap();
        assert_eq!(resp["result"]["isError"], false);
        let text = resp["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("boss"));
        assert!(text.contains("code"));
    }

    #[test]
    fn test_mcp_repomap_call() {
        let req = json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "tools/call",
            "params": {
                "name": "vibe_assembly_repomap",
                "arguments": {
                    "max_tokens": 512
                }
            }
        })
        .to_string();

        let resp_str = handle_mcp_request(&req, None).expect("must produce response");
        let resp: Value = serde_json::from_str(&resp_str).unwrap();
        assert_eq!(resp["result"]["isError"], false);
    }

    #[test]
    fn test_mcp_diagnose_blocks_call() {
        let sample_output = "error[E0432]: unresolved import `foo`\n --> src/sample.rs:10:5\n";
        let req = json!({
            "jsonrpc": "2.0",
            "id": 6,
            "method": "tools/call",
            "params": {
                "name": "vibe_assembly_diagnose_blocks",
                "arguments": {
                    "output": sample_output
                }
            }
        })
        .to_string();

        let resp_str = handle_mcp_request(&req, None).expect("must produce response");
        let resp: Value = serde_json::from_str(&resp_str).unwrap();
        assert_eq!(resp["result"]["isError"], false);
    }
}
