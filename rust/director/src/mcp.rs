//! The same tools over the Model Context Protocol, both ways round: this app
//! as a server for other assistants, and as a client of Rustudio's own MCP
//! server (`rustudio` with its server switched on), whose tools NIM can then
//! use next to ours.

use serde_json::{json, Value};

use crate::{
    net::Http,
    tools::{offered, Studio},
};

const PROTOCOL: &str = "2025-03-26";

/// Answers one JSON-RPC message; None for notifications.
pub fn handle(studio: &mut Studio, msg: &Value) -> Option<Value> {
    let id = msg.get("id")?.clone();
    let result = match msg["method"].as_str().unwrap_or("") {
        "initialize" => Ok(json!({
            "protocolVersion": PROTOCOL,
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "robloxcreator", "version": env!("CARGO_PKG_VERSION") }
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({
            "tools": offered(&studio.permissions).map(|t| json!({ "name": t.name, "description": t.about, "inputSchema": t.schema() })).collect::<Vec<_>>()
        })),
        "tools/call" => {
            let empty = json!({});
            let args = msg["params"].get("arguments").unwrap_or(&empty);
            Ok(match studio.call(msg["params"]["name"].as_str().unwrap_or(""), args) {
                Ok(o) => {
                    let mut content = vec![json!({ "type": "text", "text": o.value.to_string() })];
                    if let Some(png) = o.png {
                        use base64::Engine;
                        content.push(json!({ "type": "image", "mimeType": "image/png", "data": base64::engine::general_purpose::STANDARD.encode(png) }));
                    }
                    json!({ "content": content, "isError": false })
                }
                Err(e) => json!({ "content": [{ "type": "text", "text": e }], "isError": true }),
            })
        }
        other => Err(json!({ "code": -32601, "message": format!("no method '{other}'") })),
    };
    Some(match result {
        Ok(r) => json!({ "jsonrpc": "2.0", "id": id, "result": r }),
        Err(e) => json!({ "jsonrpc": "2.0", "id": id, "error": e }),
    })
}

/// A Rustudio editor's MCP server.
pub struct Rustudio {
    pub url: String,
    pub token: String,
}

/// Marks its tools among ours.
pub const PREFIX: &str = "rustudio_";

impl Rustudio {
    fn rpc(&self, http: &dyn Http, method: &str, params: Value) -> Result<Value, String> {
        let auth = format!("Bearer {}", self.token);
        let r = http.post(
            &self.url,
            &[("Authorization", &auth), ("Accept", "application/json, text/event-stream"), ("MCP-Protocol-Version", PROTOCOL)],
            &json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }),
        )?;
        if r.status == 401 {
            return Err("Rustudio refused the token".into());
        }
        let text = String::from_utf8_lossy(&r.body);
        // A streamable-HTTP server may answer with one server-sent event.
        let body = text.lines().find_map(|l| l.strip_prefix("data:")).unwrap_or(&text);
        let v: Value = serde_json::from_str(body.trim()).map_err(|_| format!("Rustudio answered HTTP {} without JSON", r.status))?;
        match v.get("error") {
            Some(e) => Err(e["message"].as_str().unwrap_or("Rustudio refused the call").into()),
            None => Ok(v["result"].clone()),
        }
    }

    /// Its tools as a model's function list, with our prefix.
    pub fn tools(&self, http: &dyn Http) -> Result<Vec<Value>, String> {
        self.rpc(http, "initialize", json!({ "protocolVersion": PROTOCOL, "capabilities": {}, "clientInfo": { "name": "robloxcreator", "version": env!("CARGO_PKG_VERSION") } }))?;
        let list = self.rpc(http, "tools/list", json!({}))?;
        Ok(list["tools"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|t| {
                json!({ "type": "function", "function": {
                    "name": format!("{PREFIX}{}", t["name"].as_str().unwrap_or("")),
                    "description": t["description"],
                    "parameters": t["inputSchema"]
                } })
            })
            .collect())
    }

    pub fn call(&self, http: &dyn Http, name: &str, args: &Value) -> Result<String, String> {
        let r = self.rpc(http, "tools/call", json!({ "name": name.strip_prefix(PREFIX).unwrap_or(name), "arguments": args }))?;
        let text = r["content"].as_array().into_iter().flatten().filter_map(|c| c["text"].as_str()).collect::<Vec<_>>().join("\n");
        if r["isError"] == json!(true) { Err(text) } else { Ok(text) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{compile::tests::project, tools::tests::studio};

    #[test]
    fn a_client_can_list_and_call() {
        let mut s = studio(project());
        let ask = |s: &mut Studio, m: &str, p: Value| handle(s, &json!({ "jsonrpc": "2.0", "id": 7, "method": m, "params": p })).unwrap();
        assert_eq!(ask(&mut s, "initialize", json!({}))["result"]["serverInfo"]["name"], "robloxcreator");
        let list = ask(&mut s, "tools/list", json!({}));
        assert!(list["result"]["tools"].as_array().unwrap().iter().any(|t| t["name"] == "apply_animation" && t["inputSchema"]["type"] == "object"));
        let r = ask(&mut s, "tools/call", json!({ "name": "search_animations", "arguments": { "query": "laugh", "rig": "R6" } }));
        assert!(r["result"]["content"][0]["text"].as_str().unwrap().contains("129423131"));
        let r = ask(&mut s, "tools/call", json!({ "name": "search_animations", "arguments": {} }));
        assert_eq!(r["result"]["isError"], true);
        assert!(ask(&mut s, "nope", json!({}))["error"]["code"] == -32601);
        assert!(handle(&mut s, &json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).is_none());
    }
}
