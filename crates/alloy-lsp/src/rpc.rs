//! JSON-RPC 2.0 over a byte stream with LSP `Content-Length` framing (what lsp4j's `Launcher` speaks).
//!
//! [`Out`] is the shared, thread-safe writer: the request loop writes responses and the notifications a
//! request triggers (in the order Java sends them: notifications first, then the response), and
//! background work (command execution) writes `alloy/showExecutionOutput` notifications through a clone.

use std::io::{BufRead, Write};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

/// Reads one framed message. `Ok(None)` at end of input.
pub fn read_message<R: BufRead>(r: &mut R) -> std::io::Result<Option<Value>> {
    let mut len: Option<usize> = None;
    loop {
        let mut line = String::new();
        if r.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        let line = line.trim_end_matches(['\r', '\n']);
        if line.is_empty() {
            if len.is_some() {
                break;
            }
            continue;
        }
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                len = v.trim().parse().ok();
            }
        }
    }
    let n = len.unwrap_or(0);
    let mut body = vec![0u8; n];
    r.read_exact(&mut body)?;
    Ok(Some(serde_json::from_slice(&body).unwrap_or_else(|e| {
        json!({"jsonrpc": "2.0", "method": "$/parseError", "params": e.to_string()})
    })))
}

/// The output side, shared between the request loop and background tasks.
#[derive(Clone)]
pub struct Out {
    w: Arc<Mutex<Box<dyn Write + Send>>>,
}

impl Out {
    pub fn new(w: Box<dyn Write + Send>) -> Self {
        Out { w: Arc::new(Mutex::new(w)) }
    }

    pub fn send(&self, msg: &Value) {
        self.send_all(std::slice::from_ref(msg));
    }

    /// Writes `msgs` back to back: no message of another thread comes between them.
    pub fn send_all(&self, msgs: &[Value]) {
        let mut w = self.w.lock().unwrap_or_else(|e| e.into_inner());
        for msg in msgs {
            let body = msg.to_string();
            let _ = write!(w, "Content-Length: {}\r\n\r\n{}", body.len(), body);
        }
        let _ = w.flush();
    }

    pub fn notify(&self, method: &str, params: Value) {
        self.send(&json!({"jsonrpc": "2.0", "method": method, "params": params}));
    }

    pub fn respond(&self, id: &Value, result: Value) {
        self.send(&json!({"jsonrpc": "2.0", "id": id, "result": result}));
    }

    pub fn respond_error(&self, id: &Value, code: i64, message: &str) {
        self.send(&json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}}));
    }
}

/// lsp4j's answer to a request method no service declares.
pub const METHOD_NOT_FOUND: i64 = -32601;
/// lsp4j's answer when a request handler throws (`ResponseErrorCode.InternalError`).
pub const INTERNAL_ERROR: i64 = -32603;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_framed_messages() {
        let a = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#;
        let b = r#"{"jsonrpc":"2.0","method":"exit"}"#;
        let data = format!("Content-Length: {}\r\n\r\n{}Content-Length: {}\r\nContent-Type: x\r\n\r\n{}", a.len(), a, b.len(), b);
        let mut r = std::io::BufReader::new(data.as_bytes());
        assert_eq!(read_message(&mut r).unwrap().unwrap()["method"], "initialize");
        assert_eq!(read_message(&mut r).unwrap().unwrap()["method"], "exit");
        assert!(read_message(&mut r).unwrap().is_none());
    }
}
