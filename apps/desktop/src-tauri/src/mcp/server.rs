use crate::mcp::protocol::{JsonRpcError, JsonRpcRequest, JsonRpcResponse};
use crate::mcp::tools::{call_tool, list_tools};
use crate::AppState;
use serde_json::json;
use tauri::AppHandle;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

pub async fn handle_json_rpc(
    req: JsonRpcRequest,
    app: &AppHandle,
    state: &AppState,
) -> Option<JsonRpcResponse> {
    match req.method.as_str() {
        "initialize" => {
            let result = json!({
                "protocolVersion": "2024-11-05",
                "capabilities": {
                    "tools": {}
                },
                "serverInfo": {
                    "name": "aurakaraoke",
                    "version": "0.1.0"
                }
            });
            Some(JsonRpcResponse {
                jsonrpc: "2.0".into(),
                id: req.id,
                result: Some(result),
                error: None,
            })
        }

        "notifications/initialized" => {
            // Handshake notification: no response required
            None
        }

        "ping" => Some(JsonRpcResponse {
            jsonrpc: "2.0".into(),
            id: req.id,
            result: Some(json!({})),
            error: None,
        }),

        "tools/list" => {
            let tools = list_tools();
            Some(JsonRpcResponse {
                jsonrpc: "2.0".into(),
                id: req.id,
                result: Some(json!({ "tools": tools })),
                error: None,
            })
        }

        "tools/call" => {
            let params = req.params.unwrap_or(json!({}));
            let tool_name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let arguments = params.get("arguments").cloned().unwrap_or(json!({}));

            let result = call_tool(tool_name, arguments, app, state).await;
            Some(JsonRpcResponse {
                jsonrpc: "2.0".into(),
                id: req.id,
                result: Some(serde_json::to_value(result).unwrap_or(json!({}))),
                error: None,
            })
        }

        _ => Some(JsonRpcResponse {
            jsonrpc: "2.0".into(),
            id: req.id,
            result: None,
            error: Some(JsonRpcError {
                code: -32601,
                message: format!("Method not found: '{}'", req.method),
                data: None,
            }),
        }),
    }
}

/// Runs the standard input/output MCP server for OpenCode / Claude Code / Cursor.
pub async fn run_stdio_mcp(app: AppHandle, state: AppState) {
    eprintln!("[AuraKaraoke MCP] Starting Stdio Transport...");
    let stdin = tokio::io::stdin();
    let mut stdout = tokio::io::stdout();
    let mut lines = BufReader::new(stdin).lines();

    while let Ok(Some(line)) = lines.next_line().await {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let req: JsonRpcRequest = match serde_json::from_str(trimmed) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("[AuraKaraoke MCP] JSON parse error: {}", e);
                let err_resp = JsonRpcResponse {
                    jsonrpc: "2.0".into(),
                    id: None,
                    result: None,
                    error: Some(JsonRpcError {
                        code: -32700,
                        message: "Parse error".into(),
                        data: Some(json!(e.to_string())),
                    }),
                };
                if let Ok(serialized) = serde_json::to_string(&err_resp) {
                    let _ = stdout.write_all(serialized.as_bytes()).await;
                    let _ = stdout.write_all(b"\n").await;
                    let _ = stdout.flush().await;
                }
                continue;
            }
        };

        if let Some(resp) = handle_json_rpc(req, &app, &state).await {
            if let Ok(serialized) = serde_json::to_string(&resp) {
                let _ = stdout.write_all(serialized.as_bytes()).await;
                let _ = stdout.write_all(b"\n").await;
                let _ = stdout.flush().await;
            }
        }
    }
}

/// Runs a local loopback HTTP/SSE server on port 4000 for attaching to a live running session.
pub async fn run_http_mcp(app: AppHandle, state: AppState, port: u16) {
    let addr = format!("127.0.0.1:{}", port);
    let listener = match TcpListener::bind(&addr).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("[AuraKaraoke MCP] Could not bind HTTP port {}: {}", port, e);
            return;
        }
    };
    eprintln!("[AuraKaraoke MCP] HTTP/JSON-RPC loopback active on http://{}/mcp", addr);

    loop {
        let (mut socket, _) = match listener.accept().await {
            Ok(s) => s,
            Err(_) => continue,
        };

        let app_clone = app.clone();
        let state_clone = state.clone();

        tokio::spawn(async move {
            let mut buf = vec![0u8; 65536];
            let n = match socket.read(&mut buf).await {
                Ok(n) if n > 0 => n,
                _ => return,
            };

            let req_str = String::from_utf8_lossy(&buf[..n]);
            if req_str.starts_with("OPTIONS") {
                let resp = "HTTP/1.1 200 OK\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: *\r\nAccess-Control-Allow-Methods: POST, GET, OPTIONS\r\nContent-Length: 0\r\n\r\n";
                let _ = socket.write_all(resp.as_bytes()).await;
                return;
            }

            // Extract JSON body
            if let Some(body_start) = req_str.find("\r\n\r\n") {
                let body = &req_str[body_start + 4..];
                if let Ok(json_req) = serde_json::from_str::<JsonRpcRequest>(body) {
                    if let Some(resp) = handle_json_rpc(json_req, &app_clone, &state_clone).await {
                        let resp_json = serde_json::to_string(&resp).unwrap_or_default();
                        let http_resp = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\n\r\n{}",
                            resp_json.len(),
                            resp_json
                        );
                        let _ = socket.write_all(http_resp.as_bytes()).await;
                        return;
                    }
                }
            }

            let not_found = "HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\n\r\n";
            let _ = socket.write_all(not_found.as_bytes()).await;
        });
    }
}
