//! `ramen mcp`: a Model Context Protocol server over stdio, so an AI agent can
//! find components, read how to use them, and copy one into the project.
//!
//! The transport is JSON-RPC 2.0, one message per line on stdin/stdout.
// ponytail: tools only, written by hand. Move to the official SDK (rmcp) if
// resources, prompts or the HTTP transport are ever needed.

use std::{
    io::{self, BufRead, Write},
    path::{Component as PathPart, Path},
};

use serde_json::{Value, json};

use crate::{Component, add, find};

const GUIDE: &str = include_str!("../../docs/Agent-Guide.md");
/// The stateless revision: no handshake, every request names its version in `_meta`.
const MODERN: &str = "2026-07-28";
/// Handshake revisions (`initialize`), newest first. The client's version is used
/// when we know it, the newest otherwise.
const LEGACY: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const VERSION_KEY: &str = "io.modelcontextprotocol/protocolVersion";
const INSTRUCTIONS: &str = "Components and templating rules for ramen (Rust, actix-web). \
    Call get_guide before writing a template, and get_component before using a component.";
/// The tool list and the guide only change with a new build of this binary.
const TTL_MS: u32 = 3_600_000;

pub fn serve(registry: &[Component]) -> io::Result<()> {
    let project = std::env::current_dir()?;
    let mut out = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = handle(registry, &project, &line) {
            writeln!(out, "{reply}")?;
            out.flush()?;
        }
    }
    Ok(())
}

/// One incoming message -> at most one reply. Notifications get none.
///
/// Both protocol eras are served by the same process, told apart per request: a
/// request that names its version in `_meta` is a modern (stateless) one, anything
/// else follows the older handshake rules.
fn handle(registry: &[Component], project: &Path, line: &str) -> Option<Value> {
    let msg: Value = match serde_json::from_str(line) {
        Ok(msg) => msg,
        Err(e) => return Some(error(Value::Null, -32700, format!("parse error: {e}"))),
    };
    let id = msg.get("id").cloned()?;
    let method = msg.get("method")?.as_str()?;

    let asked = msg["params"]["_meta"][VERSION_KEY].as_str();
    if let Some(asked) = asked.filter(|v| *v != MODERN) {
        let mut supported = vec![MODERN];
        supported.extend(LEGACY);
        return Some(json!({ "jsonrpc": "2.0", "id": id, "error": {
            "code": -32022,
            "message": "Unsupported protocol version",
            "data": { "supported": supported, "requested": asked },
        }}));
    }
    let modern = asked.is_some();
    let server_info = json!({ "name": "ramen", "version": env!("CARGO_PKG_VERSION") });

    let result = match method {
        "server/discover" => Ok(json!({
            "supportedVersions": [MODERN],
            "capabilities": { "tools": {} },
            "_meta": { "io.modelcontextprotocol/serverInfo": server_info },
            "instructions": INSTRUCTIONS,
            "ttlMs": TTL_MS,
            "cacheScope": "public",
        })),
        "initialize" => {
            let asked = msg["params"]["protocolVersion"]
                .as_str()
                .unwrap_or_default();
            let version = LEGACY.iter().find(|v| **v == asked).unwrap_or(&LEGACY[0]);
            Ok(json!({
                "protocolVersion": version,
                "capabilities": { "tools": {} },
                "serverInfo": server_info,
                "instructions": INSTRUCTIONS,
            }))
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools(), "ttlMs": TTL_MS, "cacheScope": "public" })),
        "tools/call" => call(registry, project, &msg["params"]),
        other => Err((-32601, format!("method not found: {other}"))),
    };
    Some(match result {
        Ok(mut result) => {
            if modern || method == "server/discover" {
                result["resultType"] = json!("complete");
            }
            json!({ "jsonrpc": "2.0", "id": id, "result": result })
        }
        Err((code, message)) => error(id, code, message),
    })
}

fn error(id: Value, code: i32, message: String) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn tools() -> Value {
    let read_only = json!({ "readOnlyHint": true });
    json!([
        {
            "name": "list_components",
            "description": "List the ramen UI components, with what each one is for. \
                Pass `query` to filter by name, category or description.",
            "inputSchema": {
                "type": "object",
                "properties": { "query": { "type": "string", "description": "Optional keyword, e.g. \"form\" or \"modal\"." } },
            },
            "annotations": read_only,
        },
        {
            "name": "get_component",
            "description": "Everything about one component: when to use it, a usage example, \
                its props, and its full Rust source. Call this before using a component.",
            "inputSchema": {
                "type": "object",
                "properties": { "name": { "type": "string", "description": "Component name from list_components, e.g. \"button\"." } },
                "required": ["name"],
            },
            "annotations": read_only,
        },
        {
            "name": "get_guide",
            "description": "How to write ramen templates: syntax, what the compiler refuses \
                (inline event handlers, values in scripts) and what to write instead, how \
                components and the actix middleware are used. Call this before writing a template.",
            "inputSchema": { "type": "object", "properties": {} },
            "annotations": read_only,
        },
        {
            "name": "add_component",
            "description": "Copy components into the project so they can be customised \
                (same as `ramen add`). Only needed to change a component: every component is \
                already usable from `ramen::ui`. Existing files are kept unless `force` is true.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "names": { "type": "array", "items": { "type": "string" }, "description": "Component names." },
                    "dir": { "type": "string", "description": "Target folder, relative to the project root. Default: src/components." },
                    "force": { "type": "boolean", "description": "Overwrite component files that already exist, discarding local edits. Default: false." },
                },
                "required": ["names"],
            },
            "annotations": { "readOnlyHint": false, "destructiveHint": true },
        },
    ])
}

/// Protocol mistakes (unknown tool) are JSON-RPC errors; a tool that ran and
/// failed returns a normal result with `isError`, so the agent can read why.
fn call(registry: &[Component], project: &Path, params: &Value) -> Result<Value, (i32, String)> {
    let args = &params["arguments"];
    let outcome = match params["name"].as_str().unwrap_or_default() {
        "list_components" => {
            let query = args["query"].as_str().unwrap_or_default().to_lowercase();
            let lines: Vec<String> = registry
                .iter()
                .filter(|c| {
                    [&c.name, &c.category, &c.description]
                        .iter()
                        .any(|f| f.to_lowercase().contains(&query))
                })
                .map(|c| format!("- {} ({}): {}", c.name, c.category, c.description))
                .collect();
            if lines.is_empty() {
                Ok(format!(
                    "No component matches \"{query}\". Call list_components without a query to see all of them."
                ))
            } else {
                Ok(lines.join("\n"))
            }
        }
        "get_component" => find(registry, args["name"].as_str().unwrap_or_default())
            .map(|c| format!("{}\n## Source\n\n```rust\n{}```\n", c.doc, c.source)),
        "get_guide" => Ok(GUIDE.to_string()),
        "add_component" => add_component(registry, project, args),
        other => return Err((-32602, format!("unknown tool: {other}"))),
    };
    let (text, is_error) = match outcome {
        Ok(text) => (text, false),
        Err(text) => (text, true),
    };
    Ok(json!({ "content": [{ "type": "text", "text": text }], "isError": is_error }))
}

fn add_component(registry: &[Component], project: &Path, args: &Value) -> Result<String, String> {
    let names: Vec<&str> = args["names"]
        .as_array()
        .map(|names| names.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    if names.is_empty() {
        return Err("`names` must list at least one component.".into());
    }
    let components = names
        .iter()
        .map(|n| find(registry, n))
        .collect::<Result<Vec<_>, _>>()?;

    // The folder comes from the agent: keep it inside the project.
    let dir = Path::new(args["dir"].as_str().unwrap_or("src/components"));
    if !dir
        .components()
        .all(|part| matches!(part, PathPart::Normal(_) | PathPart::CurDir))
    {
        return Err(format!(
            "`dir` must be a path inside the project, got \"{}\".",
            dir.display()
        ));
    }
    let force = args["force"].as_bool().unwrap_or(false);
    add(&project.join(dir), force, &components)
        .map(|log| log.join("\n"))
        .map_err(|e| format!("{}: {e}", dir.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;

    fn ask(project: &Path, msg: Value) -> Value {
        handle(&registry(), project, &msg.to_string()).expect("a request gets a reply")
    }

    fn tool(project: &Path, name: &str, arguments: Value) -> (String, bool) {
        let reply = ask(
            project,
            json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": arguments } }),
        );
        let result = &reply["result"];
        (
            result["content"][0]["text"].as_str().unwrap().to_string(),
            result["isError"].as_bool().unwrap(),
        )
    }

    #[test]
    fn protocol_basics() {
        let here = Path::new(".");
        let init = ask(
            here,
            json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "2025-03-26" } }),
        );
        assert_eq!(init["result"]["protocolVersion"], "2025-03-26");
        assert_eq!(init["id"], 0);
        let init = ask(
            here,
            json!({ "jsonrpc": "2.0", "id": "a", "method": "initialize", "params": { "protocolVersion": "2099-01-01" } }),
        );
        assert_eq!(init["result"]["protocolVersion"], LEGACY[0]);
        assert!(
            init["result"].get("resultType").is_none(),
            "legacy results stay as they were"
        );

        // Notifications are never answered.
        let note = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }).to_string();
        assert!(handle(&registry(), here, &note).is_none());

        let list = ask(
            here,
            json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
        );
        let names: Vec<_> = list["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            [
                "list_components",
                "get_component",
                "get_guide",
                "add_component"
            ]
        );

        assert_eq!(
            ask(here, json!({ "jsonrpc": "2.0", "id": 3, "method": "nope" }))["error"]["code"],
            -32601
        );
        assert_eq!(
            handle(&registry(), here, "{not json").unwrap()["error"]["code"],
            -32700
        );
        let unknown = ask(
            here,
            json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": { "name": "nope" } }),
        );
        assert_eq!(unknown["error"]["code"], -32602);
    }

    #[test]
    fn stateless_revision() {
        let here = Path::new(".");
        let meta = |version: &str| json!({ "_meta": { VERSION_KEY: version } });

        let found = ask(
            here,
            json!({ "jsonrpc": "2.0", "id": "d", "method": "server/discover", "params": meta(MODERN) }),
        );
        let result = &found["result"];
        assert_eq!(result["resultType"], "complete");
        assert_eq!(result["supportedVersions"], json!([MODERN]));
        assert!(result["capabilities"]["tools"].is_object() && result["ttlMs"].is_number());
        assert_eq!(
            result["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
            "ramen"
        );

        // No handshake: a tool call works as the very first message.
        let mut params = meta(MODERN);
        params["name"] = json!("get_guide");
        params["arguments"] = json!({});
        let called = ask(
            here,
            json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": params }),
        );
        assert_eq!(called["result"]["resultType"], "complete");
        assert_eq!(called["result"]["isError"], false);
        let listed = ask(
            here,
            json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": meta(MODERN) }),
        );
        assert_eq!(listed["result"]["resultType"], "complete");
        assert_eq!(listed["result"]["cacheScope"], "public");

        let refused = ask(
            here,
            json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/list", "params": meta("1900-01-01") }),
        );
        assert_eq!(refused["error"]["code"], -32022);
        assert_eq!(refused["error"]["data"]["requested"], "1900-01-01");
        assert_eq!(refused["error"]["data"]["supported"][0], MODERN);
    }

    #[test]
    fn read_tools() {
        let here = Path::new(".");
        let (all, err) = tool(here, "list_components", json!({}));
        assert!(!err && all.lines().count() == registry().len(), "{all}");
        let (modal, _) = tool(here, "list_components", json!({ "query": "MODAL" }));
        assert!(
            modal.starts_with("- dialog") && modal.lines().count() == 1,
            "{modal}"
        );
        let (none, err) = tool(here, "list_components", json!({ "query": "zzz" }));
        assert!(!err && none.contains("No component matches"), "{none}");

        let (button, err) = tool(here, "get_component", json!({ "name": "button" }));
        assert!(
            !err && button.contains("## Props") && button.contains("pub struct Button"),
            "{button}"
        );
        let (missing, err) = tool(here, "get_component", json!({ "name": "buton" }));
        assert!(err && missing.contains("Available:"), "{missing}");

        let (guide, err) = tool(here, "get_guide", json!({}));
        assert!(!err && guide.contains("addEventListener"), "{guide}");
    }

    #[test]
    fn add_component_stays_inside_the_project() {
        let project = std::env::temp_dir().join(format!("ramen-mcp-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&project);
        std::fs::create_dir_all(&project).unwrap();

        let (log, err) = tool(&project, "add_component", json!({ "names": ["card"] }));
        assert!(
            !err && project.join("src/components/card.rs").exists(),
            "{log}"
        );

        for dir in ["../outside", "/tmp/outside", "src/../../outside"] {
            let (msg, err) = tool(
                &project,
                "add_component",
                json!({ "names": ["card"], "dir": dir }),
            );
            assert!(err && msg.contains("inside the project"), "{dir}: {msg}");
        }
        let (msg, err) = tool(
            &project,
            "add_component",
            json!({ "names": ["card", "nope"] }),
        );
        assert!(err && msg.contains("unknown component"), "{msg}");
        let (msg, err) = tool(&project, "add_component", json!({ "names": [] }));
        assert!(err, "{msg}");
        assert!(!project.parent().unwrap().join("outside").exists());
        std::fs::remove_dir_all(&project).unwrap();
    }
}
