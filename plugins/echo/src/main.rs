use std::io::{self, BufRead, Write};
use std::time::Duration;
use serde_json::{json, Value};

fn main() {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut stored_options = Value::Object(Default::default());

    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let msg: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(_) => continue,
        };

        let id = msg.get("id").cloned();
        let method = msg.get("method").and_then(|m| m.as_str()).unwrap_or("");
        let params = msg.get("params").cloned().unwrap_or(Value::Null);

        match method {
            "initialize" => {
                if let Some(opts) = params.get("options") {
                    stored_options = opts.clone();
                }
                if stored_options.get("simulate_init_timeout").and_then(|v| v.as_bool()).unwrap_or(false) {
                    std::thread::sleep(Duration::from_millis(5000));
                }
                let api_ver = stored_options.get("simulate_api_version").and_then(|v| v.as_i64()).unwrap_or(1);
                if let Some(id) = id {
                    let resp = json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": { "api": api_ver }
                    });
                    send_json(&stdout, &resp);
                }
            }
            "echo" => {
                if let Some(id) = id {
                    let resp = json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": params
                    });
                    send_json(&stdout, &resp);
                }
            }
            "sleep" => {
                let ms = params.get("ms").and_then(|v| v.as_u64()).unwrap_or(0);
                std::thread::sleep(Duration::from_millis(ms));
                if let Some(id) = id {
                    let resp = json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": null
                    });
                    send_json(&stdout, &resp);
                }
            }
            "crash" => {
                std::process::exit(1);
            }
            "notify" => {
                let notif_method = params.get("method").and_then(|m| m.as_str()).unwrap_or("notice");
                let notif_params = params.get("params").cloned().unwrap_or(Value::Null);
                let notif = json!({
                    "jsonrpc": "2.0",
                    "method": notif_method,
                    "params": notif_params
                });
                send_json(&stdout, &notif);
                if let Some(id) = id {
                    let resp = json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": null
                    });
                    send_json(&stdout, &resp);
                }
            }
            "stderr" => {
                let text = params.get("text").and_then(|t| t.as_str()).unwrap_or("");
                eprintln!("{text}");
                if let Some(id) = id {
                    let resp = json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": null
                    });
                    send_json(&stdout, &resp);
                }
            }
            "options" => {
                if let Some(id) = id {
                    let resp = json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": stored_options
                    });
                    send_json(&stdout, &resp);
                }
            }
            "options/apply" => {
                let new_opts = params.get("options").cloned().unwrap_or(Value::Null);
                let pwd = new_opts.get("password").and_then(|p| p.as_str()).unwrap_or("");
                if pwd == "wrong" {
                    if let Some(id) = id {
                        let resp = json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "error": {
                                "code": -32000,
                                "message": "Wrong password"
                            }
                        });
                        send_json(&stdout, &resp);
                    }
                } else {
                    stored_options = new_opts;
                    if let Some(id) = id {
                        let resp = json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "result": null
                        });
                        send_json(&stdout, &resp);
                    }
                }
            }
            "shutdown" => {
                if let Some(id) = id {
                    let resp = json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": null
                    });
                    send_json(&stdout, &resp);
                }
                break;
            }
            _ => {
                if let Some(id) = id {
                    let resp = json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "error": {
                            "code": -32601,
                            "message": format!("Method not found: {method}")
                        }
                    });
                    send_json(&stdout, &resp);
                }
            }
        }
    }
}

fn send_json(stdout: &io::Stdout, val: &Value) {
    let mut lock = stdout.lock();
    let s = serde_json::to_string(val).expect("serialize response");
    let _ = writeln!(lock, "{s}");
    let _ = lock.flush();
}
