//! The editor's language server: `alloy_lsp::Server` (port of the Java `org.alloytools.alloy.lsp`) hosted in the
//! app process. The UI sends one LSP message at a time through the `lsp_call` IPC command and gets back the
//! response plus every notification the server sent while handling it (e.g. `textDocument/publishDiagnostics`),
//! the same "notifications before the response" order an editor sees on the wire.

use std::io::Write;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use serde_json::{json, Value};

/// Collects the framed messages the server writes.
#[derive(Clone, Default)]
struct Capture(Arc<Mutex<Vec<u8>>>);

impl Write for Capture {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().map_err(|_| std::io::Error::other("capture lock poisoned"))?.extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Capture {
    /// Takes the complete frames written so far.
    fn take_messages(&self) -> Vec<Value> {
        let bytes = match self.0.lock() {
            Ok(mut g) => std::mem::take(&mut *g),
            Err(_) => return Vec::new(),
        };
        let mut r = std::io::BufReader::new(bytes.as_slice());
        let mut out = Vec::new();
        while let Ok(Some(m)) = alloy_lsp::rpc::read_message(&mut r) {
            out.push(m);
        }
        out
    }
}

/// What one `lsp_call` returns to the UI.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct LspReply {
    /// the response's `result` (null for notifications)
    pub result: Value,
    /// the response's `error` (`{code, message}`), if any
    pub error: Option<Value>,
    /// notifications the server sent while handling the message, in order
    pub notes: Vec<Value>,
}

pub struct LspHost {
    server: alloy_lsp::Server,
    capture: Capture,
    next_id: i64,
}

impl Default for LspHost {
    fn default() -> Self {
        let capture = Capture::default();
        let server = alloy_lsp::Server::new(alloy_lsp::rpc::Out::new(Box::new(capture.clone())));
        LspHost { server, capture, next_id: 1 }
    }
}

impl LspHost {
    /// Sends one request (`request == true`) or notification. `initialize` starts a fresh server first (a new
    /// workspace root: the Java server reads `rootUri` only once).
    pub fn call(&mut self, method: &str, params: Value, request: bool) -> LspReply {
        if method == "initialize" {
            *self = LspHost::default();
        }
        let msg = if request {
            let id = self.next_id;
            self.next_id += 1;
            json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
        } else {
            json!({"jsonrpc": "2.0", "method": method, "params": params})
        };
        let id = msg.get("id").cloned();
        let _ = self.server.handle(&msg);
        let mut reply = LspReply { result: Value::Null, error: None, notes: Vec::new() };
        for m in self.capture.take_messages() {
            if m.get("method").is_some() {
                reply.notes.push(m);
            } else if id.is_some() && m.get("id") == id.as_ref() {
                reply.result = m.get("result").cloned().unwrap_or(Value::Null);
                reply.error = m.get("error").cloned();
            }
        }
        reply
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialize_then_unknown_request() {
        let mut h = LspHost::default();
        let r = h.call("initialize", json!({"processId": null, "rootUri": null, "capabilities": {}}), true);
        assert_eq!(r.result["capabilities"]["hoverProvider"], json!(true));
        assert!(r.error.is_none());
        let r = h.call("alloy/nothing", Value::Null, true);
        assert_eq!(r.error.as_ref().and_then(|e| e.get("code")).cloned(), Some(json!(-32601)));
        let r = h.call("textDocument/didOpen", json!({"textDocument": {"uri": "file:///C:/x.als", "text": "sig A {}"}}), false);
        assert_eq!(r.result, Value::Null);
        assert!(r.error.is_none());
    }
}
