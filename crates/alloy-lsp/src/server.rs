//! The request loop and the server state.
//! Port of `org.alloytools.alloy.lsp.provider.{AlloyLanguageServer, AlloyTextDocumentService}` (6.2.0 jar).
//!
//! Scored by `python harness/check_lsp.py` (protocol in harness/SCHEMA_LSP.md; tasks TASKS_GUI G5.4, G5.9).
//! Requests are handled one at a time on the caller's thread, except a command run: `ExecuteAlloyCommand` answers at
//! once and solves on its own thread (Java `CompletableFuture.runAsync` + `WorkerEngine`), which `StopExecution` cuts
//! off. Both threads write through the shared [`Out`].

use std::collections::{HashMap, HashSet};
use std::io::BufRead;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use alloy_core::error::{AlloyError, ErrorKind, Pos};
use alloy_core::syntax::{Loc, Span};
use alloy_core::World;
use serde_json::{json, Value};

use crate::rpc::{read_message, Out, METHOD_NOT_FOUND};
use crate::references::{als_files_in_dir, location, module_key, occurrences, open_occurrences, pos_uri, target_of};
use crate::uri::{file_to_uri, path_to_uri, uri_to_path};

/// `AlloyTextDocumentService` state.
pub struct Server {
    pub out: Out,
    /// `directory`: the workspace root (`initialize.rootUri` as a canonical path), if any.
    pub directory: Option<String>,
    /// `fileContents`: uri -> text of every open document (didOpen/didChange/didSave; didClose removes).
    pub file_contents: HashMap<String, String>,
    /// `cachedCompModuleForFileUri_Uri`: the uri `cache` was last set for (kept when a parse fails).
    cache_uri: Option<String>,
    /// `cachedCompModuleForFileUri`: the module or the error of the last parse (Java `Either`).
    cache: Option<Result<Arc<World>, AlloyError>>,
    /// `latestFileUrisWithSyntaxError`: uris whose last parse failed with a syntax error.
    syntax_error_uris: HashSet<String>,
    /// `fileUrisOfLastPublishedDiagnostics`: uris that got diagnostics; the next run clears them (from its thread).
    published_uris: Arc<Mutex<crate::jset::JavaStringSet>>,
    /// The command run started last (Java: `WorkerEngine`'s current subprocess), if any.
    run: Option<Run>,
    shutdown: bool,
}

/// A command run on its own thread (Java: `CompletableFuture.runAsync(doRun)`, which hands the task to the
/// `WorkerEngine` subprocess): the request loop keeps answering while it solves.
struct Run {
    /// Java `WorkerEngine.stop()` happened (`latest_sub != sub`): the run sends nothing more. The run holds this lock
    /// while it writes, so no message of it can follow the "Stopped" output.
    cut_off: Arc<Mutex<bool>>,
    /// The solver's stop flag (`alloy_translate::execute_command_with_stop`).
    stop: Arc<AtomicBool>,
    thread: std::thread::JoinHandle<()>,
}

impl Run {
    /// Java `WorkerEngine.isBusy()`: the current task is still going (a stopped one no longer counts).
    fn busy(&self) -> bool {
        !self.thread.is_finished() && !*lock(&self.cut_off)
    }

    /// Java `WorkerEngine.stop()`.
    fn cut_off(&self) {
        *lock(&self.cut_off) = true;
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// The analyzer's deep recursion needs the same stack as the CLI's solver threads (reserved, not committed).
const RUN_STACK: usize = 1024 * 1024 * 1024;

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn execution_output(msg: &crate::execute::ExecMsg) -> Value {
    json!({"jsonrpc": "2.0", "method": "alloy/showExecutionOutput", "params": msg.to_params()})
}

/// What the loop should do after a message.
pub enum Flow {
    Continue,
    Exit(i32),
}

impl Server {
    pub fn new(out: Out) -> Self {
        Server {
            out,
            directory: None,
            file_contents: HashMap::new(),
            cache_uri: None,
            cache: None,
            syntax_error_uris: HashSet::new(),
            published_uris: Arc::new(Mutex::new(crate::jset::JavaStringSet::default())),
            run: None,
            shutdown: false,
        }
    }

    /// Handles one incoming message: a request gets exactly one response (after any notifications it
    /// triggers); a notification gets none.
    pub fn handle(&mut self, msg: &Value) -> Flow {
        let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
        let params = msg.get("params").cloned().unwrap_or(Value::Null);
        match msg.get("id") {
            Some(id) if !method.is_empty() => {
                let id = id.clone();
                if method == "ExecuteAlloyCommand" {
                    // Java: returns completedFuture(null) at once; the run's notifications follow the response
                    self.out.respond(&id, Value::Null);
                    self.execute_alloy_command(&params);
                    return Flow::Continue;
                }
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
            // Java: hover/definition/references/rename call getCompModuleForFileUri first (its parse side effects:
            // diagnostics, cache). findAllReferencesGlobally is still TODO (G5.4g).
            "textDocument/hover" => Ok(self.hover(params)),
            "textDocument/definition" => Ok(self.definition(params)),
            "textDocument/references" => Ok(self.references(params)),
            "textDocument/rename" => self.rename(params),
            "workspace/symbol" => Ok(self.workspace_symbol(params)),
            // ExecuteAlloyCommand is answered in `handle` (response first, then the run's notifications)
            "ExecuteAlloyCommand" => Ok(Value::Null),
            "StopExecution" => Ok(self.stop_execution()),
            "OpenModel" => Ok(Value::Null),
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
            "exit" => {
                if let Some(run) = &self.run {
                    run.cut_off();
                }
                return Flow::Exit(0);
            }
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
                self.cache_uri = None;
                self.cache = None;
            }
            "textDocument/didSave" => {
                // Java: only a save that carries the text drops the cached module
                if let (Some(u), Some(t)) = (uri, params.get("text").and_then(Value::as_str)) {
                    self.file_contents.insert(u, t.to_string());
                    self.cache_uri = None;
                    self.cache = None;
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

    /// Java: `AlloyTextDocumentService.getCompModuleForFileUri(uri)`. `None` where Java's call throws (a parse
    /// error, or a cached error for this uri, or a uri/file that cannot be read): handlers then answer like Java's
    /// catch blocks. Keeps Java's one-module cache: a failed parse is cached without moving `cache_uri`, so a later
    /// request for the previous uri rethrows the stored error without publishing again.
    fn comp_module(&mut self, uri: &str) -> Option<Arc<World>> {
        if self.cache_uri.as_deref() == Some(uri) {
            return match &self.cache {
                Some(Ok(w)) => Some(Arc::clone(w)),
                _ => None,
            };
        }
        let path = uri_to_path(uri)?;
        let text = match self.file_contents.get(uri).or_else(|| self.file_contents.get(&path_to_uri(&path))) {
            Some(t) => t.clone(),
            None => std::fs::read_to_string(&path).ok()?,
        };
        // Java: `CompUtil.parseEverything_fromFile` ends with `CompModule.resolveAll`, which type-checks the
        // declarations, facts and assertions, so unresolved names fail the load here (not only at execute time).
        match load_checked(Path::new(&path), &text, 2) {
            Ok(world) => {
                if self.syntax_error_uris.remove(uri) {
                    // Java: publish an empty list once the syntax error is fixed
                    self.out.notify(
                        "textDocument/publishDiagnostics",
                        json!({"uri": uri, "diagnostics": []}),
                    );
                }
                let world = Arc::new(world);
                self.cache_uri = Some(uri.to_string());
                self.cache = Some(Ok(Arc::clone(&world)));
                Some(world)
            }
            Err(err) => {
                // Java: fileUrisOfLastPublishedDiagnostics.add(uri), then publishDiagnostics(err)
                lock(&self.published_uris).add(uri);
                // Java: publishDiagnostics(toPublishDiagnosticsParams(err)); syntax errors are remembered
                // Java: toPublishDiagnosticsParams groups by the error's file (filePathToUri), not by `uri`
                let diag_uri = match err.pos.as_ref().filter(|p| !p.file.is_empty()) {
                    Some(p) => path_to_uri(&p.file),
                    None => path_to_uri(&path),
                };
                let diag = diagnostic(&err, &text);
                self.out.notify("textDocument/publishDiagnostics", json!({"uri": diag_uri, "diagnostics": [diag]}));
                if err.kind == ErrorKind::Syntax {
                    self.syntax_error_uris.insert(uri.to_string());
                }
                self.cache = Some(Err(err));
                None
            }
        }
    }

    /// Java: `AlloyTextDocumentService.hover`: `getCompModuleForFileUri` first, then the explain() answer
    /// (`crate::hover`, sig references only so far). Any failure answers null.
    fn hover(&mut self, params: &Value) -> Value {
        let uri = params.pointer("/textDocument/uri").and_then(Value::as_str).unwrap_or("");
        let line = params.pointer("/position/line").and_then(Value::as_i64).unwrap_or(0);
        let character = params.pointer("/position/character").and_then(Value::as_i64).unwrap_or(0);
        match self.comp_module(uri) {
            Some(world) => crate::hover::hover(&world, line, character),
            None => Value::Null,
        }
    }

    /// Java: `AlloyTextDocumentService.definition`. `getCompModuleForFileUri` runs first (side effects even when
    /// the text is missing); any failure answers [].
    fn definition(&mut self, params: &Value) -> Value {
        let uri = params.pointer("/textDocument/uri").and_then(Value::as_str).unwrap_or("");
        let line = params.pointer("/position/line").and_then(Value::as_i64).unwrap_or(0);
        let character = params.pointer("/position/character").and_then(Value::as_i64).unwrap_or(0);
        let module = self.comp_module(uri);
        match (module, self.file_contents.get(uri)) {
            (Some(world), Some(text)) => crate::definition::definition(&world, uri, text, line, character),
            _ => json!([]),
        }
    }

    /// Java: `AlloyTextDocumentService.references`. A parse error shows the warning and answers null (Java's
    /// `catch (Err)`); otherwise the target declaration first, then every occurrence in the directory.
    fn references(&mut self, params: &Value) -> Value {
        let uri = params.pointer("/textDocument/uri").and_then(Value::as_str).unwrap_or("");
        let line = params.pointer("/position/line").and_then(Value::as_i64).unwrap_or(0);
        let character = params.pointer("/position/character").and_then(Value::as_i64).unwrap_or(0);
        match (self.comp_module(uri), self.file_contents.get(uri).cloned()) {
            (Some(world), Some(text)) => {
                let Some(anchor) = crate::definition::selection_anchor(&text, line, character) else {
                    return json!([]);
                };
                // Java: an `open` path word is a `ModuleReference`: its target is the module file (range 0:0-0:1)
                // and the occurrences are the opens of that file (`crate::references::open_occurrences`).
                let (first, find): (Value, Box<dyn Fn(&World) -> Vec<Span>>) =
                    if let Some(module) = alloy_core::resolve::open_target_at(&world.modules, 0, anchor) {
                        let key = module_key(&world.modules[module].path);
                        let origin = Span { start: Loc { line: 1, col: 1 }, end: Loc { line: 1, col: 2 } };
                        let find_key = key.clone();
                        (location(&pos_uri(uri, &world, module), origin), Box::new(move |w: &World| open_occurrences(w, &find_key)))
                    } else {
                        let Some(target) = target_of(&world, anchor) else {
                            return json!([]);
                        };
                        let first = location(&pos_uri(uri, &world, target.module), target.span());
                        (first, Box::new(move |w: &World| occurrences(w, &target)))
                    };
                let mut out = vec![first];
                // continueOnError = true: a file that fails to parse is skipped
                for (file_uri, span) in self.occurrences_globally(uri, &world, find.as_ref(), true).unwrap_or_default() {
                    out.push(location(&file_uri, span));
                }
                Value::Array(out)
            }
            (Some(_), None) => json!([]),
            (None, _) => {
                self.show_warning("There are errors. Fix them first.");
                Value::Null
            }
        }
    }

    /// Java: `AlloyTextDocumentService.rename`: `getCompModuleForFileUri` failing is the `catch (Err)` warning
    /// (answer null); a position that names nothing is Java's NullPointerException (internal error). A file of the
    /// directory that fails to parse aborts the rename with the same warning (`continueOnError = false`).
    fn rename(&mut self, params: &Value) -> Result<Value, (i64, String)> {
        let uri = params.pointer("/textDocument/uri").and_then(Value::as_str).unwrap_or("");
        let line = params.pointer("/position/line").and_then(Value::as_i64).unwrap_or(0);
        let character = params.pointer("/position/character").and_then(Value::as_i64).unwrap_or(0);
        let new_name = params.get("newName").and_then(Value::as_str).unwrap_or("");
        let internal = || (crate::rpc::INTERNAL_ERROR, "Internal error.".to_string());
        match (self.comp_module(uri), self.file_contents.get(uri).cloned()) {
            (Some(world), Some(text)) => {
                let anchor = crate::definition::selection_anchor(&text, line, character).ok_or_else(internal)?;
                // Java: an `open` path word (`util/ordering`) is a `ModuleReference`; its rename fails inside the
                // `try` (the target module lookup throws `Err`), so Java answers the warning and null (stable_ringlead#59).
                if alloy_core::resolve::open_target_at(&world.modules, 0, anchor).is_some() {
                    self.show_warning("Cannot rename symbol while there are errors. Fix the errors first.");
                    return Ok(Value::Null);
                }
                let target = target_of(&world, anchor).ok_or_else(internal)?;
                // Java: an enum value's `referenced()` gives no rename target (NPE = internal error), though
                // definition answers it (stable_ringlead-style probes: einstein-wikipedia#61, leader_events#61).
                if alloy_core::resolve::is_enum_value(&world.modules, target.module, target.span()) {
                    return Err(internal());
                }
                let Ok(refs) = self.occurrences_globally(uri, &world, &|w: &World| occurrences(w, &target), false) else {
                    self.show_warning("Cannot rename symbol while there are errors. Fix the errors first.");
                    return Ok(Value::Null);
                };
                let label_uri = crate::definition::decl_uri(uri, &world, target.module);
                let label = (label_uri, crate::rename::label_position(&world, &target));
                Ok(crate::rename::changes(&refs, label, new_name))
            }
            (Some(_), None) => Err(internal()),
            (None, _) => {
                self.show_warning("Cannot rename symbol while there are errors. Fix the errors first.");
                Ok(Value::Null)
            }
        }
    }

    /// Java: `findAllReferencesGlobally` after the target is known: the occurrences of `target` in every `.als` /
    /// Alloy `.md` file of the workspace directory (or of the document's folder), as (file uri, span). Each file is
    /// read through `comp_module` (cache and diagnostics side effects); the document itself reuses `world`.
    /// `Err(())` = a file failed to parse while `continue_on_error` is false (Java rethrows the `Err`).
    fn occurrences_globally(
        &mut self,
        uri: &str,
        world: &Arc<World>,
        find: &dyn Fn(&World) -> Vec<Span>,
        continue_on_error: bool,
    ) -> Result<Vec<(String, Span)>, ()> {
        let Some(dir) = self.search_dir(uri) else {
            return Ok(Vec::new());
        };
        let root_key = world.modules.first().map(|m| module_key(&m.path));
        let mut out = Vec::new();
        for path in als_files_in_dir(&dir) {
            // Java: `getCompModuleForFileUri(child.toURI().toString())` (File form); the results keep the
            // `filePathToUri` form of the file.
            let child_uri = path_to_uri(&path);
            let parsed = if root_key.as_deref() == Some(module_key(&path).as_str()) {
                Some((uri.to_string(), Arc::clone(world)))
            } else {
                self.comp_module(&file_to_uri(&path)).map(|w| (child_uri, w))
            };
            match parsed {
                Some((file_uri, w)) => out.extend(find(&w).into_iter().map(|s| (file_uri.clone(), s))),
                None if !continue_on_error => return Err(()),
                None => {}
            }
        }
        Ok(out)
    }

    /// Java: `this.directory != null ? this.directory : new File(path).getParent()`.
    fn search_dir(&self, uri: &str) -> Option<String> {
        self.directory.clone().or_else(|| {
            let path = uri_to_path(uri)?;
            Path::new(&path).parent().map(|p| p.to_string_lossy().into_owned())
        })
    }

    /// Java: `client.showMessage(newMessageParams(text, MessageType.Warning))`.
    fn show_warning(&mut self, text: &str) {
        self.out.notify("window/showMessage", json!({"type": 2, "message": text}));
    }

    /// Java: `AlloyTextDocumentService.symbol` (workspace/symbol): `folderSymbols(directory)` filtered by
    /// `name.toLowerCase().contains(query.toLowerCase())`. No directory = null. `folderSymbols` parses each file
    /// with `parseEverything_fromFile` (no cache, no diagnostics); a file that fails to parse is skipped (Java's catch).
    fn workspace_symbol(&mut self, params: &Value) -> Value {
        let Some(dir) = self.directory.clone() else {
            return Value::Null;
        };
        let query = params.get("query").and_then(Value::as_str).unwrap_or("").to_lowercase();
        // Java `fileContentsPathBased()`: the open documents by file path
        let open: HashMap<String, String> = self
            .file_contents
            .iter()
            .filter_map(|(uri, text)| uri_to_path(uri).map(|p| (module_key(&p), text.clone())))
            .collect();
        let mut out = Vec::new();
        for path in als_files_in_dir(&dir) {
            let text = match open.get(&module_key(&path)) {
                Some(t) => t.clone(),
                None => match std::fs::read_to_string(&path) {
                    Ok(t) => t,
                    Err(_) => continue,
                },
            };
            let Ok(world) = load_checked(Path::new(&path), &text, 1) else {
                continue;
            };
            out.extend(
                crate::symbols::module_symbols(&world, &path_to_uri(&path), true)
                    .into_iter()
                    .filter(|s| s["name"].as_str().unwrap_or("").to_lowercase().contains(&query)),
            );
        }
        Value::Array(out)
    }

    /// Java: `AlloyTextDocumentService.documentSymbol`.
    fn document_symbol(&mut self, params: &Value) -> Value {
        let Some(uri) = params.pointer("/textDocument/uri").and_then(Value::as_str) else {
            return Value::Null;
        };
        match self.comp_module(uri) {
            Some(world) => Value::Array(crate::symbols::module_symbols(&world, uri, false)),
            None => Value::Null,
        }
    }

    /// Java: `ExecuteAlloyCommand(uri, index, line, character)`: the command at the position (or any run with
    /// index -1) is executed in the background; anything else does nothing.
    fn execute_alloy_command(&mut self, params: &Value) {
        let Some(uri) = params.get(0).and_then(Value::as_str).map(str::to_string) else { return };
        let index = params.get(1).and_then(Value::as_i64).unwrap_or(-1);
        let line = params.get(2).and_then(Value::as_i64).unwrap_or(0) as i32;
        let character = params.get(3).and_then(Value::as_i64).unwrap_or(0) as i32;
        // Java: fileContents.get(uri); a missing document logs and returns
        if !self.file_contents.contains_key(&uri) {
            return;
        }
        let at_position = self.commands_of(&uri).iter().any(|c| c.line == line && c.character == character);
        if at_position {
            self.do_run(&uri, index);
        }
    }

    /// Java: `AlloyTextDocumentService.doRun(fileURI, commandIndex)` with the worker's callbacks (`getWorkerCallback`):
    /// the run goes to its own thread (the request loop keeps answering); every message is an
    /// `alloy/showExecutionOutput`, then `RunCompleted` and the diagnostics clean-up. A run asked for while one is
    /// going is dropped (`WorkerEngine.isBusy()`). Warnings and the metamodel/all-commands bundles (index < 0) are not
    /// ported yet.
    fn do_run(&mut self, uri: &str, index: i64) {
        let Some(world) = self.comp_module(uri) else { return };
        if self.run.as_ref().map_or(false, Run::busy) {
            return;
        }
        let count = world.commands().len();
        if count == 0 || index < 0 {
            return;
        }
        let i = (index as usize).min(count - 1);
        let xml_dir = std::env::temp_dir().join("alloy-rs-lsp");
        let cut_off = Arc::new(Mutex::new(false));
        let stop = Arc::new(AtomicBool::new(false));
        let (out, published, gate, flag) = (self.out.clone(), Arc::clone(&self.published_uris), Arc::clone(&cut_off), Arc::clone(&stop));
        let job = move || {
            // every write checks (under the lock) that StopExecution has not cut the run off
            let emit: crate::execute::Emit = {
                let (out, gate) = (out.clone(), Arc::clone(&gate));
                Arc::new(move |m| {
                    let cut = lock(&gate);
                    if !*cut {
                        out.send(&execution_output(&m));
                    }
                })
            };
            let end = crate::execute::run_command(&world, i, &xml_dir, Some(flag), emit);
            if end == crate::execute::RunEnd::Stopped {
                return; // Java: `latest_sub != sub`, no done()/fail()
            }
            // Java: fail() -> RunCompleted "failure"; done() -> RunCompleted ""; then publishDiagnostics(): clear every
            // uri published last (no warnings in this port). One write, so a request that follows RunCompleted is
            // answered after the clean-up (as when the run was synchronous).
            let text = if end == crate::execute::RunEnd::Failed { "failure" } else { "" };
            let mut batch = vec![execution_output(&crate::execute::ExecMsg::new(crate::execute::RUN_COMPLETED, text))];
            let cut = lock(&gate);
            if *cut {
                return;
            }
            let mut uris = lock(&published);
            for uri in uris.iter_java_order() {
                batch.push(json!({"jsonrpc": "2.0", "method": "textDocument/publishDiagnostics",
                                  "params": {"uri": uri, "diagnostics": []}}));
            }
            uris.clear();
            out.send_all(&batch);
            drop(cut);
        };
        if let Ok(thread) = std::thread::Builder::new().name("alloy-lsp-run".into()).stack_size(RUN_STACK).spawn(job) {
            self.run = Some(Run { cut_off, stop, thread });
        }
    }

    /// Java: `StopExecution` -> `doStop(2)` (`WorkerEngine.stop()`: the run is cut off, nothing more of it reaches the
    /// client), then `RunCompleted "Stopped"` (bold), whether or not a run was going.
    fn stop_execution(&mut self) -> Value {
        if let Some(run) = &self.run {
            run.cut_off();
        }
        let mut msg = crate::execute::ExecMsg::new(crate::execute::RUN_COMPLETED, "Stopped");
        msg.bold = true;
        self.out.notify("alloy/showExecutionOutput", msg.to_params());
        Value::Null
    }

    /// Waits until the last run's thread has ended (a stopped run ends at the solver's next stop check).
    pub fn wait_for_run(&mut self) {
        if let Some(run) = self.run.take() {
            let _ = run.thread.join();
        }
    }

    /// Java: `getCommands(uri)`; a failed parse gives no commands (Java's catch).
    fn commands_of(&mut self, uri: &str) -> Vec<crate::commands::FileCommand> {
        match self.comp_module(uri) {
            Some(world) => crate::commands::get_commands(&world, uri),
            None => Vec::new(),
        }
    }

    /// Java: `AlloyTextDocumentService.codeLens`.
    fn code_lens(&mut self, params: &Value) -> Value {
        match params.pointer("/textDocument/uri").and_then(Value::as_str) {
            Some(uri) => crate::commands::code_lenses(&self.commands_of(uri)),
            None => json!([]),
        }
    }

    /// Java: `AlloyTextDocumentService.documentLink`.
    fn document_link(&mut self, params: &Value) -> Value {
        match params.pointer("/textDocument/uri").and_then(Value::as_str) {
            Some(uri) => crate::commands::document_links(&self.commands_of(uri)),
            None => json!([]),
        }
    }

    /// Java: `AlloyTextDocumentService.ListAlloyCommands(JsonPrimitive documentUri)`.
    fn list_alloy_commands(&mut self, params: &Value) -> Value {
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

    fn written(sink: &Sink) -> Vec<Value> {
        let bytes = sink.0.lock().unwrap().clone();
        let mut r = std::io::BufReader::new(&bytes[..]);
        let mut out = Vec::new();
        while let Ok(Some(m)) = read_message(&mut r) {
            out.push(m);
        }
        out
    }

    /// The `alloy/showExecutionOutput` texts among `msgs`.
    fn outputs(msgs: &[Value]) -> Vec<String> {
        msgs.iter()
            .filter(|m| m["method"] == "alloy/showExecutionOutput")
            .map(|m| m["params"]["message"].as_str().unwrap_or("").to_string())
            .collect()
    }

    /// Opens `text` as `path` and returns the ExecuteAlloyCommand arguments of its first code lens (what an editor sends).
    fn open_and_lens(server: &mut Server, path: &Path, text: &str) -> Value {
        let uri = path_to_uri(&path.to_string_lossy());
        server.handle(&json!({"jsonrpc": "2.0", "method": "textDocument/didOpen",
            "params": {"textDocument": {"uri": uri, "languageId": "alloy", "version": 1, "text": text}}}));
        server.code_lens(&json!({"textDocument": {"uri": uri}}))[0]["command"]["arguments"].clone()
    }

    #[test]
    fn execute_answers_at_once_and_reports_the_run_after() {
        let sink = Sink::default();
        let mut server = Server::new(Out::new(Box::new(sink.clone())));
        let path = std::env::temp_dir().join("alloy-rs-lsp-test").join("exec.als");
        let args = open_and_lens(&mut server, &path, "sig A {}\nrun {} for 2\n");
        server.handle(&json!({"jsonrpc": "2.0", "id": 7, "method": "ExecuteAlloyCommand", "params": args}));
        server.wait_for_run();
        let msgs = written(&sink);
        let response = msgs.iter().position(|m| m["id"] == 7).expect("response");
        assert_eq!(msgs[response]["result"], Value::Null);
        let out = outputs(&msgs[response..]);
        assert_eq!(out.len(), outputs(&msgs).len(), "the response comes before the run's output");
        assert_eq!(out[0], "Starting the solver...\n\n");
        assert_eq!(out[1], "Executing \"Run run$1 for 2\"\n");
        assert!(out.iter().any(|t| t.starts_with("   Instance found. Predicate is consistent.")), "{out:?}");
        let last = msgs.iter().rev().find(|m| m["method"] == "alloy/showExecutionOutput").unwrap();
        assert_eq!(last["params"]["messageType"], crate::execute::RUN_COMPLETED);
        assert_eq!(last["params"]["message"], "");
    }

    /// Java 6.2.0 (recorded on the jar's LSP): StopExecution answers `RunCompleted "Stopped"` (bold) then null, idle or
    /// not; a run asked for while one is going is dropped; after the stop nothing more of the run arrives; a new run
    /// starts again.
    #[test]
    fn stop_execution_cuts_the_run_off_like_java() {
        let sink = Sink::default();
        let mut server = Server::new(Out::new(Box::new(sink.clone())));
        let stopped = |m: &Value| {
            m["method"] == "alloy/showExecutionOutput"
                && m["params"]["messageType"] == crate::execute::RUN_COMPLETED
                && m["params"]["message"] == "Stopped"
                && m["params"]["bold"] == true
        };
        server.handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "StopExecution", "params": null}));
        let msgs = written(&sink);
        assert_eq!(msgs.len(), 2);
        assert!(stopped(&msgs[0]));
        assert_eq!(msgs[1]["id"], 1);

        // a check that solves for ~20 s (the app's E2E fixture)
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().parent().unwrap();
        let path = root.join("gui").join("tests-e2e").join("fixtures").join("hotel-slow.als");
        let text = std::fs::read_to_string(&path).unwrap();
        let args = open_and_lens(&mut server, &path, &text);
        let t0 = std::time::Instant::now();
        server.handle(&json!({"jsonrpc": "2.0", "id": 2, "method": "ExecuteAlloyCommand", "params": args}));
        assert!(t0.elapsed() < std::time::Duration::from_secs(5), "ExecuteAlloyCommand must not wait for the run");
        while !outputs(&written(&sink)).iter().any(|t| t.starts_with("Executing")) {
            assert!(t0.elapsed() < std::time::Duration::from_secs(30), "no Executing output");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
        server.handle(&json!({"jsonrpc": "2.0", "id": 3, "method": "ExecuteAlloyCommand", "params": args}));
        server.handle(&json!({"jsonrpc": "2.0", "id": 4, "method": "StopExecution", "params": null}));
        let t1 = std::time::Instant::now();
        server.wait_for_run();
        assert!(t1.elapsed() < std::time::Duration::from_secs(15), "the solver did not stop: {:?}", t1.elapsed());
        let msgs = written(&sink);
        let starts = outputs(&msgs).iter().filter(|t| t.starts_with("Starting the solver")).count();
        assert_eq!(starts, 1, "the run asked for while busy must be dropped");
        let stop_at = msgs.iter().rposition(|m| stopped(m)).unwrap();
        assert_eq!(msgs.len(), stop_at + 2, "nothing of the run after Stopped: {:?}", &msgs[stop_at..]);
        assert_eq!(msgs[stop_at + 1]["id"], 4);
        assert!(!outputs(&msgs).iter().any(|t| t.contains("counterexample")), "the run was not stopped");

        // a new run starts after the stop
        server.handle(&json!({"jsonrpc": "2.0", "id": 5, "method": "ExecuteAlloyCommand", "params": args}));
        let t2 = std::time::Instant::now();
        while outputs(&written(&sink)).iter().filter(|t| t.starts_with("Starting the solver")).count() < 2 {
            assert!(t2.elapsed() < std::time::Duration::from_secs(30), "no second run");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        server.handle(&json!({"jsonrpc": "2.0", "id": 6, "method": "StopExecution", "params": null}));
        server.wait_for_run();
    }
}

/// Java `CompUtil.parseEverything_fromFile` as the LSP calls it: parse, then `CompModule.resolveAll` (the
/// declarations, facts and assertions are type-checked, so an unresolved name fails the load).
/// `resolution`: Java's `CompModule.resolution` of the parse (2 for the editor's module, 1 for `folderSymbols`).
fn load_checked(path: &Path, text: &str, resolution: u8) -> Result<alloy_core::World, AlloyError> {
    alloy_core::parse_everything_from_text(path, text).and_then(|world| match alloy_core::sema::build_with_mode(&world.modules, resolution) {
        Err(e) if e.kind == ErrorKind::Type => Err(e),
        _ => Ok(world),
    })
}

/// `AlloyLanguageServerUtil.createRangeFromPos` + `Lsp4jUtil.newDiagnostic` for a parse error (severity 1).
/// Java's range end is the parser's `Pos` end (x2); the Rust parser keeps only the start, so the end is the end
/// of the lexical token at the start (one character when the position is not a token start).
fn diagnostic(err: &AlloyError, text: &str) -> Value {
    let pos: Pos = err.pos.clone().unwrap_or(Pos { file: String::new(), line: 1, col: 1 });
    let start = Loc { line: pos.line, col: pos.col };
    let end = err
        .end
        .or_else(|| token_end(&pos.file, text, start))
        .unwrap_or(Loc { line: start.line, col: start.col + 1 });
    json!({
        "range": crate::symbols::range(start, end),
        "severity": 1,
        "message": err.msg,
    })
}

/// The exclusive end (1-based) of the lexical token that starts at `start`, if one does.
fn token_end(file: &str, text: &str, start: Loc) -> Option<Loc> {
    let tokens = alloy_core::lexer::lex(file, text).ok()?;
    tokens
        .iter()
        .find(|t| t.line == start.line && t.col == start.col)
        .map(|t| Loc { line: t.end_line, col: t.end_col })
}
