// Editor features from the Alloy language server (crates/alloy-lsp, a port of the Java org.alloytools.alloy.lsp),
// spoken to in LSP terms through Backend.lsp: diagnostics, hover, go to definition, outline and rename.
// The server is the Java one's port, so it behaves like the VS Code extension's server: it parses on demand and
// reports problems as publishDiagnostics notifications attached to the request that parsed.
import { setDiagnostics, type Diagnostic } from "@codemirror/lint";
import type { Text } from "@codemirror/state";
import { EditorView, hoverTooltip, keymap, type Tooltip } from "@codemirror/view";
import type { Backend, LspReply } from "./backend";

export interface LspPosition {
  line: number;
  character: number;
}
export interface LspRange {
  start: LspPosition;
  end: LspPosition;
}
export interface LspLocation {
  uri: string;
  range: LspRange;
}
export interface LspSymbol {
  name: string;
  kind: number;
  containerName?: string;
  location: LspLocation;
}
export interface LspTextEdit {
  range: LspRange;
  newText: string;
}
interface LspDiagnostic {
  range: LspRange;
  severity?: number;
  message: string;
}

/** The SymbolKind values the Alloy server uses (AlloyTextDocumentService.moduleSymbols). */
export const SYMBOL_KIND: Record<number, string> = {
  5: "sig",
  7: "assert",
  8: "field",
  9: "macro",
  10: "enum",
  12: "fun",
  17: "pred",
  19: "sig",
  22: "enum value",
  24: "command",
};

/** `Paths.get(p).toUri()` as the Java server writes it: file:///C:/dir/a%20b.als */
export function pathToUri(path: string): string {
  const p = path.replace(/\\/g, "/");
  const enc = p
    .split("/")
    .map((seg) => seg.replace(/[^A-Za-z0-9\-_.!~*'();:@&=+$,\u0080-\uffff]/g, (c) => encodeURIComponent(c)))
    .join("/");
  return "file://" + (enc.startsWith("/") ? "" : "/") + enc;
}

/** The path of a file: URI (forward slashes), or null for another scheme. */
export function uriToPath(uri: string): string | null {
  if (!uri.startsWith("file:")) return null;
  let rest = uri.slice(5).replace(/^\/+/, "");
  try {
    rest = decodeURIComponent(rest);
  } catch {
    /* keep it encoded */
  }
  return /^[A-Za-z]:/.test(rest) ? rest : "/" + rest;
}

export function samePath(a: string, b: string): boolean {
  const norm = (s: string) => s.replace(/\\/g, "/").toLowerCase();
  return norm(a) === norm(b);
}

export function toOffset(doc: Text, p: LspPosition): number {
  const line = doc.line(Math.min(Math.max(p.line + 1, 1), doc.lines));
  return Math.min(line.from + Math.max(p.character, 0), line.to);
}

export function toPosition(doc: Text, offset: number): LspPosition {
  const line = doc.lineAt(offset);
  return { line: line.number - 1, character: offset - line.from };
}

/** The text of a hover: the server wraps it in a markdown code block. */
export function hoverText(result: unknown): string | null {
  const c = (result as { contents?: unknown } | null)?.contents;
  const value = typeof c === "string" ? c : (c as { value?: string } | undefined)?.value;
  if (!value) return null;
  return value.replace(/^```[^\n]*\n/, "").replace(/\n?```\s*$/, "");
}

export interface LspEvents {
  /** diagnostics of the open document (already filtered to it) */
  diagnostics(diags: LspDiagnostic[]): void;
  /** window/showMessage */
  message(text: string, warning: boolean): void;
}

/**
 * One open document at a time. Messages go out strictly in order (didChange before the request that reads the
 * new text), so every call is chained on `queue`.
 */
export class LspClient {
  private root: string | null = null;
  private uri: string | null = null;
  private version = 0;
  private queue: Promise<unknown> = Promise.resolve();

  constructor(
    private readonly backend: () => Backend,
    private readonly events: LspEvents,
  ) {}

  get documentUri(): string | null {
    return this.uri;
  }

  private enqueue<T>(f: () => Promise<T>): Promise<T> {
    const next = this.queue.then(f, f);
    this.queue = next.catch(() => undefined);
    return next;
  }

  private route(reply: LspReply): void {
    for (const n of reply.notes) {
      if (n.method === "textDocument/publishDiagnostics" && this.uri !== null) {
        const p = uriToPath(n.params?.uri ?? "");
        const mine = uriToPath(this.uri);
        if (p !== null && mine !== null && samePath(p, mine)) this.events.diagnostics(n.params.diagnostics ?? []);
      } else if (n.method === "window/showMessage") {
        this.events.message(String(n.params?.message ?? ""), (n.params?.type ?? 3) <= 2);
      }
    }
  }

  private async send(method: string, params: unknown, request: boolean): Promise<LspReply | null> {
    try {
      const reply = await this.backend().lsp(method, params, request);
      this.route(reply);
      return reply;
    } catch {
      return null; // no server (or it failed): the editor works without these features
    }
  }

  /** Opens `path` (a new workspace root restarts the server, like reopening a folder in an editor). */
  open(path: string, text: string): Promise<void> {
    return this.enqueue(async () => {
      const dir = path.replace(/[\\/][^\\/]*$/, "");
      if (this.root === null || !samePath(this.root, dir)) {
        this.root = dir;
        this.uri = null;
        await this.send("initialize", { processId: null, rootUri: pathToUri(dir), capabilities: {} }, true);
        await this.send("initialized", {}, false);
      }
      if (this.uri !== null) await this.send("textDocument/didClose", { textDocument: { uri: this.uri } }, false);
      this.uri = pathToUri(path);
      this.version = 1;
      await this.send("textDocument/didOpen", { textDocument: { uri: this.uri, languageId: "alloy", version: 1, text } }, false);
    });
  }

  change(text: string): Promise<void> {
    return this.enqueue(async () => {
      if (this.uri === null) return;
      this.version++;
      await this.send("textDocument/didChange", { textDocument: { uri: this.uri, version: this.version }, contentChanges: [{ text }] }, false);
    });
  }

  private request<T>(method: string, params: (uri: string) => unknown): Promise<{ result: T | null; diagnosed: boolean } | null> {
    return this.enqueue(async () => {
      if (this.uri === null) return null;
      const reply = await this.send(method, params(this.uri), true);
      if (reply === null || reply.error) return null;
      const diagnosed = reply.notes.some((n) => n.method === "textDocument/publishDiagnostics");
      return { result: (reply.result ?? null) as T | null, diagnosed };
    });
  }

  /** documentSymbol; `ok` = the model parsed (the server answers null when it does not). */
  async symbols(): Promise<{ symbols: LspSymbol[]; ok: boolean; diagnosed: boolean } | null> {
    const r = await this.request<LspSymbol[]>("textDocument/documentSymbol", (uri) => ({ textDocument: { uri } }));
    if (r === null) return null;
    return { symbols: r.result ?? [], ok: r.result !== null, diagnosed: r.diagnosed };
  }

  async hover(p: LspPosition): Promise<string | null> {
    const r = await this.request<unknown>("textDocument/hover", (uri) => ({ textDocument: { uri }, position: p }));
    return r ? hoverText(r.result) : null;
  }

  async definition(p: LspPosition): Promise<LspLocation | null> {
    const r = await this.request<LspLocation[]>("textDocument/definition", (uri) => ({ textDocument: { uri }, position: p }));
    return r?.result?.[0] ?? null;
  }

  async rename(p: LspPosition, newName: string): Promise<Record<string, LspTextEdit[]> | null> {
    const r = await this.request<{ changes?: Record<string, LspTextEdit[]> }>("textDocument/rename", (uri) => ({
      textDocument: { uri },
      position: p,
      newName,
    }));
    return r?.result?.changes ?? null;
  }
}

/** CodeMirror diagnostics from LSP ones (ranges clamped to the current text). */
export function toCmDiagnostics(doc: Text, diags: LspDiagnostic[]): Diagnostic[] {
  return diags.map((d) => {
    const from = toOffset(doc, d.range.start);
    let to = toOffset(doc, d.range.end);
    if (to < from) to = from;
    return { from, to, severity: d.severity === 2 ? "warning" : d.severity === 3 || d.severity === 4 ? "info" : "error", message: d.message };
  });
}

export function showDiagnostics(view: EditorView, diags: LspDiagnostic[]): void {
  view.dispatch(setDiagnostics(view.state, toCmDiagnostics(view.state.doc, diags)));
}

/** The edits of one document as offset spans, ascending, each range once (Java's rename may list a range twice). */
export function editSpans(edits: LspTextEdit[], toOff: (p: LspPosition) => number): { from: number; to: number; insert: string }[] {
  const seen = new Set<string>();
  return edits
    .map((e) => ({ from: toOff(e.range.start), to: toOff(e.range.end), insert: e.newText }))
    .filter((e) => {
      const k = `${e.from}:${e.to}`;
      if (seen.has(k)) return false;
      seen.add(k);
      return true;
    })
    .sort((a, b) => a.from - b.from);
}

/** The edits of one document applied to its text. */
export function applyEdits(text: string, edits: LspTextEdit[], toOff: (p: LspPosition) => number): string {
  let out = text;
  for (const e of editSpans(edits, toOff).reverse()) out = out.slice(0, e.from) + e.insert + out.slice(e.to);
  return out;
}

/** Offsets of LSP positions in a plain string (for files that are not in the editor). */
export function offsetIn(text: string, p: LspPosition): number {
  let off = 0;
  for (let line = 0; line < p.line; line++) {
    const nl = text.indexOf("\n", off);
    if (nl < 0) return text.length;
    off = nl + 1;
  }
  const end = text.indexOf("\n", off);
  const lineEnd = end < 0 ? text.length : end;
  return Math.min(off + p.character, lineEnd);
}

export interface EditorHooks {
  client: LspClient;
  /** go to a definition (same file: select; another file: the app opens it) */
  goTo(loc: LspLocation): void;
  /** ask for a new name and rename the symbol at `pos` */
  rename(view: EditorView, pos: number): void;
}

/** Hover tooltips, F12 / Ctrl+click go-to-definition and F2 rename. */
export function lspExtensions(h: EditorHooks) {
  const definitionAt = async (view: EditorView, pos: number) => {
    const loc = await h.client.definition(toPosition(view.state.doc, pos));
    if (loc) h.goTo(loc);
  };
  return [
    hoverTooltip(async (view, pos): Promise<Tooltip | null> => {
      const text = await h.client.hover(toPosition(view.state.doc, pos));
      if (!text) return null;
      return {
        pos,
        above: true,
        create() {
          const dom = document.createElement("div");
          dom.className = "lsp-hover";
          const pre = document.createElement("pre");
          pre.textContent = text;
          dom.append(pre);
          return { dom };
        },
      };
    }),
    keymap.of([
      { key: "F12", run: (view) => (void definitionAt(view, view.state.selection.main.head), true) },
      { key: "F2", run: (view) => (h.rename(view, view.state.selection.main.head), true) },
    ]),
    EditorView.domEventHandlers({
      mousedown(e, view) {
        if (!(e.ctrlKey || e.metaKey) || e.button !== 0) return false;
        const pos = view.posAtCoords({ x: e.clientX, y: e.clientY });
        if (pos === null) return false;
        e.preventDefault();
        void definitionAt(view, pos);
        return true;
      },
    }),
  ];
}
