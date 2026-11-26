use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::oneshot;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Id {
    Number(i64),
    String(String),
}

impl From<i64> for Id {
    fn from(n: i64) -> Self {
        Id::Number(n)
    }
}

impl From<&str> for Id {
    fn from(s: &str) -> Self {
        Id::String(s.to_string())
    }
}

impl From<String> for Id {
    fn from(s: String) -> Self {
        Id::String(s)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RpcError {
    pub code: i64,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JsonRpcRequest {
    pub jsonrpc: String,
    pub id: Id,
    pub method: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JsonRpcResponse {
    pub jsonrpc: String,
    pub id: Id,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<RpcError>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JsonRpcNotification {
    pub jsonrpc: String,
    pub method: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum IncomingMessage {
    Response(JsonRpcResponse),
    Notification(JsonRpcNotification),
    Request(JsonRpcRequest),
}

#[derive(Debug, Clone, PartialEq)]
pub enum HandledMessage {
    Response(Id),
    Notification(JsonRpcNotification),
    Request(JsonRpcRequest),
}

/// Encode any serializable message into a newline-terminated JSON string.
pub fn encode_message<T: Serialize>(msg: &T) -> Result<String, serde_json::Error> {
    let mut s = serde_json::to_string(msg)?;
    s.push('\n');
    Ok(s)
}

/// Helper to encode a JSON-RPC 2.0 request.
pub fn encode_request(
    id: Id,
    method: &str,
    params: Option<Value>,
) -> Result<String, serde_json::Error> {
    let req = JsonRpcRequest {
        jsonrpc: "2.0".to_string(),
        id,
        method: method.to_string(),
        params,
    };
    encode_message(&req)
}

/// Helper to encode a JSON-RPC 2.0 response.
pub fn encode_response(
    id: Id,
    result: Option<Value>,
    error: Option<RpcError>,
) -> Result<String, serde_json::Error> {
    let resp = JsonRpcResponse {
        jsonrpc: "2.0".to_string(),
        id,
        result,
        error,
    };
    encode_message(&resp)
}

/// Helper to encode a JSON-RPC 2.0 notification.
pub fn encode_notification(
    method: &str,
    params: Option<Value>,
) -> Result<String, serde_json::Error> {
    let notif = JsonRpcNotification {
        jsonrpc: "2.0".to_string(),
        method: method.to_string(),
        params,
    };
    encode_message(&notif)
}

/// Decode a single line of JSON-RPC text.
/// If the line is not valid JSON, logs a warning and returns `None`.
pub fn decode_line(line: &str) -> Option<IncomingMessage> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }

    let value: Value = match serde_json::from_str(trimmed) {
        Ok(v) => v,
        Err(e) => {
            tracing::warn!("Plugin sent non-JSON line: '{}' (error: {e})", trimmed);
            return None;
        }
    };

    if !value.is_object() {
        tracing::warn!("Plugin sent non-object JSON line: '{}'", trimmed);
        return None;
    }

    let has_id = value.get("id").is_some_and(|id| !id.is_null());
    let has_method = value.get("method").is_some();

    if has_method && has_id {
        match serde_json::from_value(value) {
            Ok(req) => Some(IncomingMessage::Request(req)),
            Err(e) => {
                tracing::warn!("Malformed JSON-RPC request line: '{}' ({e})", trimmed);
                None
            }
        }
    } else if has_method && !has_id {
        match serde_json::from_value(value) {
            Ok(notif) => Some(IncomingMessage::Notification(notif)),
            Err(e) => {
                tracing::warn!("Malformed JSON-RPC notification line: '{}' ({e})", trimmed);
                None
            }
        }
    } else if has_id {
        match serde_json::from_value(value) {
            Ok(resp) => Some(IncomingMessage::Response(resp)),
            Err(e) => {
                tracing::warn!("Malformed JSON-RPC response line: '{}' ({e})", trimmed);
                None
            }
        }
    } else {
        tracing::warn!(
            "JSON line neither request, response, nor notification: '{}'",
            trimmed
        );
        None
    }
}

type PendingRequests = HashMap<Id, oneshot::Sender<Result<Value, RpcError>>>;

/// RequestMatcher tracks pending requests by `Id` and dispatches responses to their waiting channels.
#[derive(Debug, Clone, Default)]
pub struct RequestMatcher {
    pending: Arc<Mutex<PendingRequests>>,
}

impl RequestMatcher {
    pub fn new() -> Self {
        Self {
            pending: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Register a request ID before sending, returning a receiver for the answer.
    pub fn register(&self, id: Id) -> oneshot::Receiver<Result<Value, RpcError>> {
        let (tx, rx) = oneshot::channel();
        self.pending.lock().unwrap().insert(id, tx);
        rx
    }

    /// Number of requests currently awaiting responses.
    pub fn pending_count(&self) -> usize {
        self.pending.lock().unwrap().len()
    }

    /// Cancel a pending request by ID: fails the registered receiver with -32800 Cancelled immediately.
    /// Returns true if the request was pending and cancelled, false otherwise.
    pub fn cancel(&self, id: &Id) -> bool {
        let tx = self.pending.lock().unwrap().remove(id);
        if let Some(tx) = tx {
            let _ = tx.send(Err(RpcError {
                code: -32800,
                message: "Cancelled".to_string(),
                data: None,
            }));
            true
        } else {
            false
        }
    }

    /// Cancel/fail all pending requests (e.g. on child process crash).
    pub fn fail_all(&self, error: &RpcError) {
        let mut map = self.pending.lock().unwrap();
        for (_, tx) in map.drain() {
            let _ = tx.send(Err(error.clone()));
        }
    }

    /// Handle an incoming line from the plugin:
    /// - If non-JSON: logs warning and returns None (skipped).
    /// - If Response: matches to registered request by id, sends result, returns HandledMessage::Response(id).
    /// - If Notification: passes notification through.
    /// - If Request: passes request through.
    pub fn handle_line(&self, line: &str) -> Option<HandledMessage> {
        let msg = decode_line(line)?;
        match msg {
            IncomingMessage::Response(resp) => {
                let id = resp.id.clone();
                let tx = self.pending.lock().unwrap().remove(&id);
                if let Some(tx) = tx {
                    let result = match resp.error {
                        Some(err) => Err(err),
                        None => Ok(resp.result.unwrap_or(Value::Null)),
                    };
                    let _ = tx.send(result);
                } else {
                    tracing::warn!("Received response for untracked request id: {:?}", id);
                }
                Some(HandledMessage::Response(id))
            }
            IncomingMessage::Notification(notif) => Some(HandledMessage::Notification(notif)),
            IncomingMessage::Request(req) => Some(HandledMessage::Request(req)),
        }
    }
}
