// Scripted stand-in for the Rust backend, used by the UI tests (gui/tests) through the dev server (`/?mock`).
// Tests set `window.__alloyMockScript` before the page loads (Playwright `addInitScript`) and read
// `window.__alloyMock.calls` afterwards. Never part of a production build (see main.ts).
import type { Analysis, Backend, CommandDto, InstanceDto, LspReply, RunDto, VizDto } from "../backend";

export interface MockScript {
  /** path -> file text for readText (writeText updates it) */
  files?: Record<string, string>;
  /** answers of the dialogs, consumed in order (default: null / true) */
  pickOpen?: (string | null)[];
  pickSave?: (string | null)[];
  confirm?: boolean[];
  /** answers of the theme dialog, consumed in order (default null) */
  pickTheme?: (string | null)[];
  /** delay (ms) per execute call, consumed in order */
  executeDelays?: number[];
  /** analyze throws when the text contains this marker */
  failAnalyzeOn?: string;
  smokeModel?: string | null;
  /** the language server fails every call (the editor must work without it) */
  noLsp?: boolean;
  /** the model named on the command line (Backend.startupFile) */
  startupFile?: string | null;
}

export interface MockState {
  calls: { name: string; args: unknown[] }[];
  /** the text of the last execute (what the mock's Next continues) */
  lastExecuted?: string;
  files: Record<string, string>;
  closeHandler: (() => Promise<boolean>) | null;
}

/**
 * The default analyzer understands just enough Alloy for UI tests: every line `run|check [label]` is a command
 * (anonymous ones are `run$N`/`check$N`), `expect 0|1` sets `expects`, a line containing `SYNTAX_ERROR` is a
 * syntax error at that line. Execute: `run` is SAT with a one-state instance, `check` is UNSAT, a label ending in
 * `trace` is SAT with a 3-state trace looping to state 1, a label containing `boom` returns an execution error.
 */
export function analyzeText(text: string): Analysis {
  const lines = text.split("\n");
  const commands: CommandDto[] = [];
  for (let i = 0; i < lines.length; i++) {
    if (lines[i].includes("SYNTAX_ERROR")) {
      return {
        commands: [],
        error: { kind: "syntax_error", msg: "There are 1 possible tokens that can appear here", file: "", line: i + 1, col: lines[i].indexOf("SYNTAX_ERROR") + 1 },
      };
    }
    const m = /^\s*(run|check)\b\s*([A-Za-z_][\w$]*)?.*?(?:expect\s+([01]))?\s*$/.exec(lines[i]);
    if (!m) continue;
    const kind = m[1] as "run" | "check";
    const label = m[2] && m[2] !== "for" ? m[2] : `${kind}$${commands.length + 1}`;
    commands.push({ index: commands.length, label, kind, expects: m[3] === undefined ? -1 : Number(m[3]), scope: `${kind === "run" ? "Run" : "Check"} ${label} for 3` });
  }
  return { commands, error: null };
}

/**
 * A tiny language server for the editor tests. Declarations: `sig A, B` (kind 5; `one sig` 19), `pred p` (17),
 * `fun f` (12), `assert a` (7), and the commands of `analyzeText` (24), listed commands first like the Java server.
 * hover/definition/rename work on a declared name under the position; rename also edits the other mock files of
 * the same folder that contain the name. A text with `SYNTAX_ERROR` does not parse: documentSymbol answers null and
 * publishes a diagnostic on that word.
 */
interface Decl {
  name: string;
  kind: number;
  line: number;
  col: number;
}

function declarations(text: string): Decl[] {
  const out: Decl[] = [];
  text.split("\n").forEach((l, line) => {
    const sig = /^\s*(?:abstract\s+)?(one\s+|lone\s+)?sig\s+([\w\s,]+?)\s*(?:extends\b|\{|$)/.exec(l);
    if (sig) {
      let from = l.indexOf("sig") + 3;
      for (const name of sig[2].split(",").map((x) => x.trim()).filter(Boolean)) {
        const col = l.indexOf(name, from);
        from = col + name.length;
        out.push({ name, kind: sig[1] ? 19 : 5, line, col });
      }
    }
    const f = /^\s*(pred|fun|assert)\s+([A-Za-z_]\w*)/.exec(l);
    if (f) out.push({ name: f[2], kind: f[1] === "pred" ? 17 : f[1] === "fun" ? 12 : 7, line, col: l.indexOf(f[2], l.indexOf(f[1]) + f[1].length) });
  });
  return out;
}

function wordAt(text: string, line: number, character: number): string | null {
  const l = text.split("\n")[line] ?? "";
  let a = character;
  let b = character;
  while (a > 0 && /\w/.test(l[a - 1])) a--;
  while (b < l.length && /\w/.test(l[b])) b++;
  return a < b ? l.slice(a, b) : null;
}

function occurrences(text: string, name: string) {
  const out: { range: { start: { line: number; character: number }; end: { line: number; character: number } }; newText: string }[] = [];
  text.split("\n").forEach((l, line) => {
    for (const m of l.matchAll(new RegExp(`\\b${name}\\b`, "g"))) {
      out.push({ range: { start: { line, character: m.index! }, end: { line, character: m.index! + name.length } }, newText: "" });
    }
  });
  return out;
}

function uriPath(uri: string): string {
  return decodeURIComponent(uri.replace(/^file:\/\/\//, ""));
}

function mockLsp(files: Record<string, string>, docs: Record<string, string>, method: string, params: any): LspReply {
  const reply: LspReply = { result: null, error: null, notes: [] };
  const uri: string = params?.textDocument?.uri ?? "";
  const text = docs[uri] ?? "";
  const range = (d: Decl) => ({ start: { line: d.line, character: d.col }, end: { line: d.line, character: d.col + d.name.length } });
  const declAt = () => {
    const w = wordAt(text, params.position.line, params.position.character);
    return declarations(text).find((d) => d.name === w) ?? null;
  };
  switch (method) {
    case "initialize":
      reply.result = { capabilities: { hoverProvider: true, definitionProvider: true, renameProvider: true, documentSymbolProvider: true } };
      break;
    case "textDocument/didOpen":
      docs[uri] = params.textDocument.text;
      break;
    case "textDocument/didChange":
      docs[uri] = params.contentChanges[0].text;
      break;
    case "textDocument/didClose":
      delete docs[uri];
      break;
    case "textDocument/documentSymbol": {
      const bad = text.split("\n").findIndex((l) => l.includes("SYNTAX_ERROR"));
      if (bad >= 0) {
        const col = text.split("\n")[bad].indexOf("SYNTAX_ERROR");
        reply.notes.push({ method: "textDocument/publishDiagnostics", params: { uri, diagnostics: [{ range: { start: { line: bad, character: col }, end: { line: bad, character: col + 12 } }, severity: 1, message: "There are 1 possible tokens that can appear here:\nNAME " }] } });
        break;
      }
      const cmds = analyzeText(text).commands.map((c) => {
        const line = text.split("\n").findIndex((l) => new RegExp(`^\\s*(run|check)\\s+${c.label.replace("$", "\\$")}\\b`).test(l));
        return { name: c.label, kind: 24, location: { uri, range: { start: { line: Math.max(line, 0), character: 0 }, end: { line: Math.max(line, 0), character: 3 } } } };
      });
      reply.result = [...cmds, ...declarations(text).map((d) => ({ name: d.name, kind: d.kind, location: { uri, range: range(d) } }))];
      break;
    }
    case "textDocument/hover": {
      const d = declAt();
      const word = { 5: "sig", 19: "one sig", 17: "pred", 12: "fun", 7: "assert" }[d?.kind ?? 0];
      if (d) reply.result = { contents: { kind: "markdown", value: "```\n" + `${word} ${d.name}` + "\n```" } };
      break;
    }
    case "textDocument/definition": {
      const d = declAt();
      reply.result = d ? [{ uri, range: range(d) }] : [];
      break;
    }
    case "textDocument/rename": {
      const d = declAt();
      if (!d) {
        reply.notes.push({ method: "window/showMessage", params: { type: 2, message: "Cannot rename symbol while there are errors. Fix the errors first." } });
        break;
      }
      const changes: Record<string, unknown[]> = { [uri]: occurrences(text, d.name).map((e) => ({ ...e, newText: params.newName })) };
      const dir = uriPath(uri).replace(/\/[^/]*$/, "/");
      for (const [p, t] of Object.entries(files)) {
        if (p.startsWith(dir) && p !== uriPath(uri) && occurrences(t, d.name).length > 0) {
          changes["file:///" + p] = occurrences(t, d.name).map((e) => ({ ...e, newText: params.newName }));
        }
      }
      reply.result = { changes };
      break;
    }
    default:
      if (params !== undefined && method.includes("/") && !method.startsWith("textDocument/did") && method !== "initialized") {
        reply.error = { code: -32601, message: `Unsupported request method: ${method}` };
      }
  }
  return reply;
}

function instanceFor(label: string): InstanceDto {
  if (label.endsWith("trace")) {
    return {
      trace_length: 3,
      loop_state: 1,
      states: [0, 1, 2].map((i) => ({ "this/Clock": [[`Clock$0`]], "this/Clock.tick": [[`Clock$0`, `Tick$${i}`]] })),
    };
  }
  return { trace_length: 1, loop_state: 0, states: [{ "this/Book": [["Book$0"]], "this/Book.addr": [["Book$0", "Name$0", "Addr$0"]], "skolem:$show_b": [["Book$0"]] }] };
}

export function executeText(text: string, index: number): RunDto {
  const a = analyzeText(text);
  const command = a.commands[index] ?? null;
  const base: RunDto = { run_id: 0, answer: 0, can_next: false, temporal_next: null, command, sat: null, temporal: false, translate_ms: 1, solve_ms: 2, instance: null, error: null };
  if (a.error) return { ...base, error: a.error };
  if (!command) return { ...base, error: { kind: "internal", msg: `no command #${index}`, file: "", line: -1, col: -1 } };
  if (command.label.includes("boom")) return { ...base, error: { kind: "error", msg: "the solver ran out of memory", file: "", line: -1, col: -1 } };
  const sat = command.kind === "run";
  const temporal = command.label.endsWith("trace");
  const temporal_next = sat && temporal ? { config: true, trace: true } : null;
  return { ...base, run_id: sat ? index + 1 : 0, answer: sat ? 1 : 0, can_next: sat && !temporal, temporal_next, sat, temporal, instance: sat ? instanceFor(command.label) : null };
}

/** A tiny drawing: one box + label per atom of the state, a caption naming theme/projection (for assertions). */
export function visualizeMock(runId: number, state: number, theme: string, project: string[]): VizDto {
  const atoms = ["Book0", "Name0", "Addr0"].filter((a) => !project.some((t) => a.startsWith(t)));
  const ops: VizDto["ops"] = [];
  atoms.forEach((a, i) => {
    const x = 20 + i * 90;
    ops.push({ op: "fill_path", color: "#ffd700", path: [["M", x, 20], ["L", x + 70, 20], ["L", x + 70, 50], ["L", x, 50], ["Z"]] });
    ops.push({ op: "text", color: "#000000", text: a, at: [x + 10, 40], bold: false, size: 12 });
  });
  ops.push({ op: "text", color: "#808080", text: `run ${runId} state ${state} theme ${theme} project ${project.join(",") || "-"}`, at: [20, 80], bold: false, size: 12 });
  return { width: 300, height: 100, scale: 1, ops, projectable: ["Book", "Name"], projected: [...project], error: null };
}

export function createMockBackend(script: MockScript): Backend {
  const state: MockState = { calls: [], files: { ...(script.files ?? {}) }, closeHandler: null };
  (window as unknown as { __alloyMock: MockState }).__alloyMock = state;
  const pickOpen = [...(script.pickOpen ?? [])];
  const pickSave = [...(script.pickSave ?? [])];
  const confirms = [...(script.confirm ?? [])];
  const delays = [...(script.executeDelays ?? [])];
  const themes = [...(script.pickTheme ?? [])];
  const log = (name: string, ...args: unknown[]) => state.calls.push({ name, args });
  const lspDocs: Record<string, string> = {};
  let stopRunning: (() => void) | null = null;
  const nextChains = new Map<number, { index: number; answer: number }>();
  return {
    async readText(path) {
      log("readText", path);
      if (!(path in state.files)) throw new Error(`cannot read ${path}`);
      return state.files[path];
    },
    async writeText(path, text) {
      log("writeText", path, text);
      state.files[path] = text;
    },
    async analyze(path, text) {
      log("analyze", path, text);
      if (script.failAnalyzeOn && text.includes(script.failAnalyzeOn)) throw { kind: "internal", msg: "the analyzer crashed: mock", file: "", line: -1, col: -1 };
      return analyzeText(text);
    },
    async execute(path, text, index) {
      log("execute", path, text, index);
      state.lastExecuted = text;
      const delay = delays.shift() ?? 0;
      let stopped = false;
      if (delay) {
        await new Promise<void>((r) => {
          const t = setTimeout(r, delay);
          stopRunning = () => {
            stopped = true;
            clearTimeout(t);
            r();
          };
        });
        stopRunning = null;
      }
      if (stopped) {
        const r = executeText(text, index);
        return { ...r, run_id: 0, sat: null, instance: null, error: { kind: "stopped", msg: "Solving stopped.", file: "", line: -1, col: -1 } };
      }
      return executeText(text, index);
    },
    async nextInstance(runId) {
      log("nextInstance", runId);
      // a run has 3 answers in the mock: the first, then two more with other atoms, then "no more"
      const chain = nextChains.get(runId) ?? { index: runId - 1, answer: 1 };
      const text = Object.values(state.files)[0] ?? "";
      const first = executeText(state.lastExecuted ?? text, chain.index);
      if (chain.answer >= 3) return { ...first, run_id: 0, answer: 0, can_next: false, sat: false, instance: null };
      const answer = chain.answer + 1;
      const newId = runId * 10 + answer;
      nextChains.set(newId, { index: chain.index, answer });
      const inst = first.instance && {
        ...first.instance,
        states: [{ "this/Book": [["Book$0"]], "this/Book.addr": [["Book$0", `Name$${answer - 1}`, `Addr$${answer - 1}`]] }],
      };
      return { ...first, run_id: newId, answer, instance: inst };
    },
    async nextTemporal(runId, op, forkState) {
      log("nextTemporal", runId, op, forkState);
      // like nextInstance: the first answer, two more (other ticks), then "no more"; New Trace off after Init / Fork
      const chain = nextChains.get(runId) ?? { index: runId - 1, answer: 1 };
      const text = Object.values(state.files)[0] ?? "";
      const first = executeText(state.lastExecuted ?? text, chain.index);
      if (chain.answer >= 3) return { ...first, run_id: 0, answer: 0, temporal_next: null, sat: false, instance: null };
      const answer = chain.answer + 1;
      const newId = runId * 10 + answer;
      nextChains.set(newId, { index: chain.index, answer });
      const inst = first.instance && {
        ...first.instance,
        states: first.instance.states.map((st, i) => ({ ...st, "this/Clock.tick": [["Clock$0", `Tick$${(i + answer) % 3}`]] })),
      };
      return { ...first, run_id: newId, answer, instance: inst, temporal_next: { config: true, trace: op !== "init" && op !== "fork" } };
    },
    async stopExecution() {
      log("stopExecution");
      stopRunning?.();
    },
    async pickOpen() {
      log("pickOpen");
      return pickOpen.length ? pickOpen.shift()! : null;
    },
    async pickSave(defaultPath) {
      log("pickSave", defaultPath);
      return pickSave.length ? pickSave.shift()! : null;
    },
    async confirm(message) {
      log("confirm", message);
      return confirms.length ? confirms.shift()! : true;
    },
    async pickTheme() {
      log("pickTheme");
      return themes.length ? themes.shift()! : null;
    },
    async setTextMetrics(metrics) {
      log("setTextMetrics", Object.keys(metrics.plain).length);
    },
    async visualize(runId, traceState, theme, project) {
      log("visualize", runId, traceState, theme, project);
      return visualizeMock(runId, traceState, theme, project);
    },
    async onCloseRequested(allow) {
      log("onCloseRequested");
      state.closeHandler = allow;
    },
    async lsp(method, params, request) {
      log("lsp", method, request);
      if (script.noLsp) throw { kind: "internal", msg: "no language server", file: "", line: -1, col: -1 };
      return mockLsp(state.files, lspDocs, method, params);
    },
    async ready() {
      log("ready");
      return "alloy-gui (mock backend)";
    },
    async startupFile() {
      log("startupFile");
      return script.startupFile ?? null;
    },
    async smokeModel() {
      return script.smokeModel ?? null;
    },
    async smokeReport(report) {
      log("smokeReport", report);
    },
  };
}
