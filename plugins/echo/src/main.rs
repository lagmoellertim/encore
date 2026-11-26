use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

fn send_json(stdout: &Arc<Mutex<io::Stdout>>, val: &Value) {
    let lock = stdout.lock().unwrap();
    let mut out = lock;
    let s = serde_json::to_string(val).expect("serialize response");
    let _ = writeln!(out, "{s}");
    let _ = out.flush();
}

fn main() {
    if std::env::args().any(|a| a == "--setup") {
        std::process::exit(0);
    }

    let stdout = Arc::new(Mutex::new(io::stdout()));
    let (tx, rx) = mpsc::channel::<Value>();

    // Spawn reader thread for non-blocking stdin processing
    std::thread::spawn(move || {
        let stdin = io::stdin();
        for line in stdin.lock().lines() {
            let line = match line {
                Ok(l) => l,
                Err(_) => break,
            };
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
                if tx.send(v).is_err() {
                    break;
                }
            }
        }
    });

    let mut stored_options = Value::Object(Default::default());
    let mut stored_init_params = Value::Null;
    let active_sleeps: Arc<Mutex<HashMap<String, Arc<AtomicBool>>>> =
        Arc::new(Mutex::new(HashMap::new()));

    while let Ok(msg) = rx.recv() {
        let id = msg.get("id").cloned();
        let method = msg.get("method").and_then(|m| m.as_str()).unwrap_or("");
        let params = msg.get("params").cloned().unwrap_or(Value::Null);

        match method {
            "initialize" => {
                stored_init_params = params.clone();
                if let Some(opts) = params.get("options") {
                    stored_options = opts.clone();
                }
                if stored_options
                    .get("simulate_init_timeout")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false)
                {
                    std::thread::sleep(Duration::from_millis(5000));
                }
                let api_ver = stored_options
                    .get("simulate_api_version")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(1);
                let simulate_readiness = if let Some(r) = stored_options.get("simulate_readiness") {
                    if let Some(s) = r.as_str() {
                        if s == "not_ready" {
                            Some(json!({
                                "ready": false,
                                "message": "Getting the song list",
                                "progress": 0.2
                            }))
                        } else if let Ok(parsed) = serde_json::from_str::<Value>(s) {
                            Some(parsed)
                        } else {
                            None
                        }
                    } else if r.is_object() {
                        Some(r.clone())
                    } else {
                        None
                    }
                } else {
                    None
                };
                if let Some(id) = id {
                    let mut result = json!({ "api": api_ver });
                    if let Some(r) = simulate_readiness {
                        result["readiness"] = r;
                    }
                    let resp = json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": result
                    });
                    send_json(&stdout, &resp);
                }
            }
            "readiness" => {
                // Scripted readiness/changed sequence
                let notif1 = json!({
                    "jsonrpc": "2.0",
                    "method": "readiness/changed",
                    "params": {
                        "ready": false,
                        "message": "Getting the song list",
                        "progress": 0.5
                    }
                });
                send_json(&stdout, &notif1);

                std::thread::sleep(Duration::from_millis(50));

                let notif2 = json!({
                    "jsonrpc": "2.0",
                    "method": "readiness/changed",
                    "params": {
                        "ready": true
                    }
                });
                send_json(&stdout, &notif2);

                if let Some(id) = id {
                    let resp = json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": null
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
                if let Some(req_id) = id {
                    let id_key = match &req_id {
                        Value::Number(n) => n.to_string(),
                        Value::String(s) => s.clone(),
                        other => other.to_string(),
                    };
                    let cancel_flag = Arc::new(AtomicBool::new(false));
                    active_sleeps
                        .lock()
                        .unwrap()
                        .insert(id_key.clone(), cancel_flag.clone());

                    let stdout_clone = Arc::clone(&stdout);
                    let active_sleeps_clone = Arc::clone(&active_sleeps);
                    std::thread::spawn(move || {
                        let step = Duration::from_millis(20);
                        let total = Duration::from_millis(ms);
                        let mut elapsed = Duration::from_millis(0);

                        while elapsed < total {
                            if cancel_flag.load(Ordering::SeqCst) {
                                return;
                            }
                            let next_sleep = std::cmp::min(step, total - elapsed);
                            std::thread::sleep(next_sleep);
                            elapsed += next_sleep;
                        }

                        if !cancel_flag.load(Ordering::SeqCst) {
                            active_sleeps_clone.lock().unwrap().remove(&id_key);
                            let resp = json!({
                                "jsonrpc": "2.0",
                                "id": req_id,
                                "result": null
                            });
                            send_json(&stdout_clone, &resp);
                        }
                    });
                }
            }
            "$/cancel" => {
                let cancel_id = params.get("id").cloned();
                if let Some(target_id) = cancel_id {
                    let id_key = match &target_id {
                        Value::Number(n) => n.to_string(),
                        Value::String(s) => s.clone(),
                        other => other.to_string(),
                    };
                    let token = active_sleeps.lock().unwrap().remove(&id_key);
                    if let Some(flag) = token {
                        flag.store(true, Ordering::SeqCst);
                        let resp = json!({
                            "jsonrpc": "2.0",
                            "id": target_id,
                            "error": {
                                "code": -32800,
                                "message": "Cancelled"
                            }
                        });
                        send_json(&stdout, &resp);
                    }
                }
            }
            "crash" => {
                std::process::exit(1);
            }
            "notify" => {
                let notif_method = params
                    .get("method")
                    .and_then(|m| m.as_str())
                    .unwrap_or("notice");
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
            "init_params" => {
                if let Some(id) = id {
                    let resp = json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": stored_init_params
                    });
                    send_json(&stdout, &resp);
                }
            }
            "options/apply" => {
                let new_opts = params.get("options").cloned().unwrap_or(Value::Null);
                let pwd = new_opts
                    .get("password")
                    .and_then(|p| p.as_str())
                    .unwrap_or("");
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
