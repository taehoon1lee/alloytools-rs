//! The request loop and the server state.
//! Port of `org.alloytools.alloy.lsp.provider.{AlloyLanguageServer, AlloyTextDocumentService}` (6.2.0 jar).
//!
//! Status (TASKS_GUI G5.4, scored by `python harness/check_lsp.py`, protocol in harness/SCHEMA_LSP.md):
//! the protocol skeleton is ported (framing, `initialize` capabilities, document sync, shutdown/exit,
//! lsp4j's -32601 for unknown methods). Every Alloy-specific request still answers like a Java handler
//! that found nothing; each is a `TODO(G5.4x)` pointing at the task that ports it.

use std::collections::HashMap;
use std::io::BufRead;

use serde_json::{json, Value};

use crate::rpc::{read_message, Out, METHOD_NOT_FOUND};
use crate::uri::uri_to_path;

/// `AlloyTextDocumentService` state.
pub struct Server {
    pub out: Out,
    /// `directory`: the workspace root (`initialize.rootUri` as a canonical path), if any.
    pub directory: Option<String>,
    /// `fileContents`: uri -> text of every open document (didOpen/didChange/didSave; didClose removes).
    pub file_contents: HashMap<String, String>,
    shutdown: bool,
}

/// What the loop should do after a message.
pub enum Flow {
    Continue,
    Exit(i32),
}

impl Server {
    pub fn new(out: Out) -> Self {
        Server { out, directory: None, file_contents: HashMap::new(), shutdown: false }
    }

    /// Handles one incoming message: a request gets exactly one response (after any notifications it
    /// triggers); a notification gets none.
    pub fn handle(&mut self, msg: &Value) -> Flow {
        let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
        let params = msg.get("params").cloned().unwrap_or(Value::Null);
        match msg.get("id") {
            Some(id) if !method.is_empty() => {
                let id = id.clone();
                match self.request(method, &params) {
                    Ok(result) => self.out.respond(&id, result),
                    Err((code, message)) => self.out.respond_error(&id, code, &message),
                }
                Flow::Continue
            }
            _ => self.notification(method, &params),
        }
    }

    fn request(&mut self, method: &str, params: &Value) -> Result<Value, (i64, String)> {
        match method {
            "initialize" => Ok(self.initialize(params)),
            "shutdown" => {
                self.shutdown = true;
                Ok(Value::Null)
            }
            // Java: documentSymbol -> moduleSymbols(getCompModuleForFileUri(uri)); any failure answers null
            "textDocument/documentSymbol" => Ok(self.document_symbol(params)),
            // Java: codeLens / documentLink over getCommands(uri)
            "textDocument/codeLens" => Ok(self.code_lens(params)),
            "textDocument/documentLink" => Ok(self.document_link(params)),
            // Java: ListAlloyCommands(uri) -> notification alloy/commandsListResult, then null
            "ListAlloyCommands" => Ok(self.list_alloy_commands(params)),
            // TODO(G5.4d) module.find(pos) -> referenced().explain()
            "textDocument/hover" => Ok(Value::Null),
            // TODO(G5.4d) module.find(word at pos) -> referenced().pos()
            "textDocument/definition" => Ok(json!([])),
            // TODO(G5.4e) findAllReferencesGlobally / rename
            "textDocument/references" => Ok(json!([])),
            "textDocument/rename" => Ok(Value::Null),
            // TODO(G5.4e) folderSymbols(directory) filtered by the query
            "workspace/symbol" => Ok(if self.directory.is_some() { json!([]) } else { Value::Null }),
            // TODO(G5.4f) doRun on a background thread -> alloy/showExecutionOutput
            "ExecuteAlloyCommand" => Ok(Value::Null),
            "StopExecution" | "OpenModel" => Ok(Value::Null),
            // AlloyTextDocumentService stubs that answer null
            "textDocument/completion" | "textDocument/signatureHelp" | "textDocument/codeAction"
            | "textDocument/formatting" | "textDocument/rangeFormatting" | "textDocument/onTypeFormatting" => {
                Ok(Value::Null)
            }
            "completionItem/resolve" | "codeLens/resolve" => Ok(params.clone()),
            _ => Err((METHOD_NOT_FOUND, format!("Unsupported request method: {method}"))),
        }
    }

    fn notification(&mut self, method: &str, params: &Value) -> Flow {
        let uri = params.pointer("/textDocument/uri").and_then(Value::as_str).map(str::to_string);
        match method {
            "exit" => return Flow::Exit(0),
            // Java: didOpen stores the text (no parse, no diagnostics)
            "textDocument/didOpen" => {
                if let (Some(u), Some(t)) = (uri, params.pointer("/textDocument/text").and_then(Value::as_str)) {
                    self.file_contents.insert(u, t.to_string());
                }
            }
            // Java: full sync, contentChanges[0].text; drops the cached module
            "textDocument/didChange" => {
                if let (Some(u), Some(t)) = (uri, params.pointer("/contentChanges/0/text").and_then(Value::as_str)) {
                    self.file_contents.insert(u, t.to_string());
                }
            }
            "textDocument/didSave" => {
                if let (Some(u), Some(t)) = (uri, params.get("text").and_then(Value::as_str)) {
                    self.file_contents.insert(u, t.to_string());
                }
            }
            "textDocument/didClose" => {
                if let Some(u) = uri {
                    self.file_contents.remove(&u);
                }
            }
            _ => {}
        }
        Flow::Continue
    }

    /// `getCompModuleForFileUri` (without its cache and diagnostics yet): parse the open text, or the file on
    /// disk when the editor does not have it open; `None` where Java's call throws.
    fn parse_uri(&self, uri: &str) -> Option<alloy_core::World> {
        let path = uri_to_path(uri)?;
        let text = match self.file_contents.get(uri) {
            Some(t) => t.clone(),
            None => std::fs::read_to_string(&path).ok()?,
        };
        alloy_core::parse_everything_from_text(std::path::Path::new(&path), &text).ok()
    }

    /// Java: `AlloyTextDocumentService.documentSymbol`.
    fn document_symbol(&self, params: &Value) -> Value {
        let Some(uri) = params.pointer("/textDocument/uri").and_then(Value::as_str) else {
            return Value::Null;
        };
        match self.parse_uri(uri) {
            Some(world) => Value::Array(crate::symbols::module_symbols(&world, uri)),
            None => Value::Null,
        }
    }

    /// Java: `getCommands(uri)`; a failed parse gives no commands (Java's catch).
    fn commands_of(&self, uri: &str) -> Vec<crate::commands::FileCommand> {
        match self.parse_uri(uri) {
            Some(world) => crate::commands::get_commands(&world, uri),
            None => Vec::new(),
        }
    }

    /// Java: `AlloyTextDocumentService.codeLens`.
    fn code_lens(&self, params: &Value) -> Value {
        match params.pointer("/textDocument/uri").and_then(Value::as_str) {
            Some(uri) => crate::commands::code_lenses(&self.commands_of(uri)),
            None => json!([]),
        }
    }

    /// Java: `AlloyTextDocumentService.documentLink`.
    fn document_link(&self, params: &Value) -> Value {
        match params.pointer("/textDocument/uri").and_then(Value::as_str) {
            Some(uri) => crate::commands::document_links(&self.commands_of(uri)),
            None => json!([]),
        }
    }

    /// Java: `AlloyTextDocumentService.ListAlloyCommands(JsonPrimitive documentUri)`.
    fn list_alloy_commands(&self, params: &Value) -> Value {
        let uri = params.as_str().unwrap_or("");
        let cmds = self.commands_of(uri);
        self.out.notify("alloy/commandsListResult", crate::commands::commands_list_result(&cmds));
        Value::Null
    }

    /// Java: `AlloyLanguageServer.initialize`.
    fn initialize(&mut self, params: &Value) -> Value {
        self.directory = params.get("rootUri").and_then(Value::as_str).and_then(uri_to_path);
        json!({"capabilities": {
            "textDocumentSync": 1,
            "hoverProvider": true,
            "definitionProvider": true,
            "referencesProvider": true,
            "documentSymbolProvider": true,
            "workspaceSymbolProvider": true,
            "codeLensProvider": {"resolveProvider": false},
            "renameProvider": true,
            "documentLinkProvider": {}
        }})
    }
}

/// Serves LSP on stdin/stdout until `exit` (exit code 0) or end of input.
pub fn serve_stdio() -> i32 {
    let out = Out::new(Box::new(std::io::stdout()));
    let mut server = Server::new(out);
    let stdin = std::io::stdin();
    let mut input = stdin.lock();
    serve(&mut server, &mut input)
}

pub fn serve<R: BufRead>(server: &mut Server, input: &mut R) -> i32 {
    loop {
        match read_message(input) {
            Ok(Some(msg)) => {
                if let Flow::Exit(code) = server.handle(&msg) {
                    return code;
                }
            }
            Ok(None) | Err(_) => return if server.shutdown { 0 } else { 1 },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct Sink(Arc<Mutex<Vec<u8>>>);
    impl std::io::Write for Sink {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    fn frame(v: &Value) -> String {
        let s = v.to_string();
        format!("Content-Length: {}\r\n\r\n{}", s.len(), s)
    }

    #[test]
    fn initialize_and_unknown_method() {
        let sink = Sink::default();
        let mut server = Server::new(Out::new(Box::new(sink.clone())));
        let input = [
            json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"rootUri": null}}),
            json!({"jsonrpc": "2.0", "id": 2, "method": "alloy/nothing", "params": null}),
            json!({"jsonrpc": "2.0", "method": "exit"}),
        ]
        .iter()
        .map(frame)
        .collect::<String>();
        let code = serve(&mut server, &mut std::io::BufReader::new(input.as_bytes()));
        assert_eq!(code, 0);
        let written = String::from_utf8(sink.0.lock().unwrap().clone()).unwrap();
        assert!(written.contains("\"renameProvider\":true"));
        assert!(written.contains("Unsupported request method: alloy/nothing"));
    }
}
