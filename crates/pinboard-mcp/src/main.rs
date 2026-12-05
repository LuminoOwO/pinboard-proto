//! MCP server (stdio) for pinboard-proto: Claude can read boards, pin, unpin,
//! move, connect and fold. New pins from Claude wait in the board's
//! "From Claude" tray unless Claude gives a spot or a folder.
//!
//! Claude Code:     claude mcp add pinboard -- pinboard-mcp
//! Claude Desktop:  { "mcpServers": { "pinboard": { "command": "pinboard-mcp" } } }

mod tools;

use serde_json::{json, Value};
use std::io::{BufRead, Write};

const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

fn main() {
    // A person typing `pinboard-mcp --help` gets an answer instead of a silent, waiting server.
    if let Some(a) = std::env::args().nth(1) {
        match a.as_str() {
            "-h" | "--help" => {
                let folder = pinboard_core::Store::default_root().map(|p| p.display().to_string()).unwrap_or_else(|e| e.to_string());
                println!(
                    "pinboard-mcp {}: the Pinboard MCP server for AI assistants (Claude Code, Claude Desktop, ...).\n\n\
                     AI apps start it themselves and talk to it over stdin/stdout; you don't run it by hand.\n\
                     Claude Code:  claude mcp add --scope user pinboard -- pinboard-mcp\n\
                     Board folder: {folder}\n\
                     Only boards shared with AI in Pinboard (AI button next to the board name) are visible.\n\
                     More: docs/connect-ai.md in the Pinboard repository.",
                    env!("CARGO_PKG_VERSION")
                );
                return;
            }
            "-V" | "--version" => {
                println!("pinboard-mcp {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            other => {
                eprintln!("pinboard-mcp: unknown option '{other}' (try --help)");
                std::process::exit(2);
            }
        }
    }
    let store = match pinboard_core::Store::open_default() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("pinboard-mcp: {e}");
            std::process::exit(1);
        }
    };
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(Value::Array(batch)) => {
                let r: Vec<Value> = batch.iter().filter_map(|m| handle(&store, m)).collect();
                if r.is_empty() {
                    None
                } else {
                    Some(Value::Array(r))
                }
            }
            Ok(msg) => handle(&store, &msg),
            Err(e) => Some(json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": format!("parse error: {e}")}})),
        };
        if let Some(r) = reply {
            let _ = writeln!(out, "{r}");
            let _ = out.flush();
        }
    }
}

/// One JSON-RPC message; notifications get no reply.
pub fn handle(store: &pinboard_core::Store, msg: &Value) -> Option<Value> {
    let id = msg.get("id").cloned();
    let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
    let params = msg.get("params").cloned().unwrap_or(json!({}));
    let id = id?; // notifications (no id): nothing to answer
    let result = match method {
        "initialize" => {
            let asked = params.get("protocolVersion").and_then(Value::as_str).unwrap_or(VERSIONS[1]);
            let version = if VERSIONS.contains(&asked) { asked } else { VERSIONS[1] };
            Ok(json!({
                "protocolVersion": version,
                "capabilities": {"tools": {"listChanged": false}},
                "serverInfo": {"name": "pinboard", "title": "Pinboard", "version": env!("CARGO_PKG_VERSION")},
                "instructions": tools::INSTRUCTIONS,
            }))
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({"tools": tools::list()})),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            Ok(match tools::call(store, name, &args) {
                Ok(v) => json!({
                    "content": [{"type": "text", "text": serde_json::to_string_pretty(&v).unwrap_or_default()}],
                    "structuredContent": v,
                }),
                Err(e) => json!({"content": [{"type": "text", "text": e}], "isError": true}),
            })
        }
        "resources/list" => Ok(json!({"resources": []})),
        "prompts/list" => Ok(json!({"prompts": []})),
        _ => Err(json!({"code": -32601, "message": format!("method not found: {method}")})),
    };
    Some(match result {
        Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}),
        Err(e) => json!({"jsonrpc": "2.0", "id": id, "error": e}),
    })
}
