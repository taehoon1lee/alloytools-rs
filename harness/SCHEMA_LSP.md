# LSP harness protocol (TASKS_GUI G5.4)

The judge is the Java language server inside the Alloy 6.2.0 jar
(`org.alloytools.alloy.lsp.provider.AlloyLanguageServer`, stdio). Source for reading (master, may differ slightly
from the jar — **the jar's transcripts win**):
`reference/alloy-java/org.alloytools.alloy.lsp/src/main/java/org/alloytools/alloy/lsp/provider/`
(`AlloyTextDocumentService.java` is the service; `AlloyLanguageServerUtil.java` has the Pos/Range/URI helpers).

## What Rust must provide
`alloy-rs lsp` — an LSP server on stdin/stdout (JSON-RPC 2.0, `Content-Length` framing), crate `crates/alloy-lsp`.
It must answer exactly like the Java server: same results, same notifications, sent **before** the response of the
request that triggers them (Java calls `client.publishDiagnostics` / `showMessage` synchronously inside the handler).

| method | Java | category |
|---|---|---|
| `initialize` | capabilities; `rootUri` -> `directory` (canonical path) | init |
| `textDocument/didOpen/didChange/didSave/didClose` | full-text sync into `fileContents`; didChange/didSave drop the cached module | - |
| `textDocument/documentSymbol` | `moduleSymbols(getCompModuleForFileUri(uri))`: commands, sigs, fields, funcs, assertions, macros | symbols |
| `textDocument/codeLens`, `textDocument/documentLink` | `getCommands(uri)` | commands |
| `ListAlloyCommands` (param: uri string) | result null + notification `alloy/commandsListResult` | commands |
| `textDocument/hover` | `module.find(pos)` -> `referenced().explain()` in a markdown code block | hover |
| `textDocument/definition` | `module.find(word at pos)` -> `referenced().pos()` | definition |
| `textDocument/references` | `findAllReferencesGlobally` over every `.als` (and Alloy `.md`) in `directory` | references |
| `textDocument/rename` | references + the declaration's name position -> `WorkspaceEdit.changes` | rename |
| `workspace/symbol` | `folderSymbols(directory)` filtered by `name.toLowerCase().contains(query)` | workspace |
| `ExecuteAlloyCommand` ([uri, index, line, char]) | result null, then `alloy/showExecutionOutput` messages from a background run, `RunCompleted`, then `publishDiagnostics` | execute |
| unknown request method | error `-32601` (`Unsupported request method: X`) | (the harness uses `alloy/harnessSync` as a barrier) |

Side effects are part of the transcript: `getCompModuleForFileUri` publishes diagnostics on a parse/type error,
clears them after a syntax error is fixed, caches one module (`cachedCompModuleForFileUri*`, including Java's
habit of keeping a failed parse cached under the previous uri), `references`/`rename` show
`window/showMessage` warnings when there are errors. Port these as they are.

Positions: LSP `Position{line, character}` (0-based, UTF-16) <-> Java `Pos(x = character + 1, y = line + 1)`;
`createRangeFromPos(pos)` = start (y-1, x-1), end (y2-1, x2) — Java `Pos` spans (x2, y2) come from the parser
(`Pos.merge` in `Alloy.cup` actions), so Rust needs the same spans.

## Sessions and goldens (do not edit)
- `harness/lsp/sessions.json` — one session per corpus model: scripted steps with placeholders `<ROOT>` (repo root
  URI), `<URI>`, `<TEXT>`, `{"$text": "append"|"splice", ...}` (edited copies of the model). Built by
  `harness/gen_golden_lsp.py` (environment builder only).
- `harness/golden_lsp/<session>.json` — Java transcript: per request step `{k, cat, response{result|error}, notes[]}`.
- `harness/lsp/quick.txt` — smoke subset.

## Scoring (`python harness/check_lsp.py`)
A step passes when `response` and `notes` equal Java's after normalization:
- repo-root URIs/paths -> `<root>`; library modules -> `<lib>/<path>`: Java writes them as `\$alloy4$\models\util\x.als`
  (in-jar names, e.g. in hover text) or as `file:` URIs into its alloy home (definition/references). Rust may use
  either form, or any `file:` URI outside the repo whose path contains `/models/<path>.als` (e.g. a cache directory
  where it writes the embedded library, which lets an editor open the definition).
- error responses compare only the error code;
- `references`, `workspace` results and each file's `rename` edits are compared as multisets (order-free);
  notifications of a step are compared as a multiset, except `execute` (in order);
- `alloy/showExecutionOutput`: `N vars. N primary vars. N clauses.`, `Nms`, `Solver=X` and links are masked;
- syntax errors: the token list of CUP's message (`There are N possible tokens that can appear here:\n...`) is masked
  everywhere except category `diag_exact`, which re-scores the diagnostics steps with the exact text.
Only notifications `textDocument/publishDiagnostics`, `window/showMessage`, `alloy/showExecutionOutput`,
`alloy/commandsListResult` are compared (`window/logMessage` etc. are ignored).

Gate: `python harness/check_lsp.py --gate` fails when a step key (`<session>#<k>` per category) in
`harness/results/lsp_best.json` no longer passes.
