// Scripted stand-in for the Rust backend, used by the UI tests (gui/tests) through the dev server (`/?mock`).
// Tests set `window.__alloyMockScript` before the page loads (Playwright `addInitScript`) and read
// `window.__alloyMock.calls` afterwards. Never part of a production build (see main.ts).
import type { Analysis, Backend, CommandDto, InstanceDto, RunDto } from "../backend";

export interface MockScript {
  /** path -> file text for readText (writeText updates it) */
  files?: Record<string, string>;
  /** answers of the dialogs, consumed in order (default: null / true) */
  pickOpen?: (string | null)[];
  pickSave?: (string | null)[];
  confirm?: boolean[];
  /** delay (ms) per execute call, consumed in order */
  executeDelays?: number[];
  /** analyze throws when the text contains this marker */
  failAnalyzeOn?: string;
  smokeModel?: string | null;
}

export interface MockState {
  calls: { name: string; args: unknown[] }[];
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
  const base: RunDto = { command, sat: null, temporal: false, translate_ms: 1, solve_ms: 2, instance: null, error: null };
  if (a.error) return { ...base, error: a.error };
  if (!command) return { ...base, error: { kind: "internal", msg: `no command #${index}`, file: "", line: -1, col: -1 } };
  if (command.label.includes("boom")) return { ...base, error: { kind: "error", msg: "the solver ran out of memory", file: "", line: -1, col: -1 } };
  const sat = command.kind === "run";
  return { ...base, sat, temporal: command.label.endsWith("trace"), instance: sat ? instanceFor(command.label) : null };
}

export function createMockBackend(script: MockScript): Backend {
  const state: MockState = { calls: [], files: { ...(script.files ?? {}) }, closeHandler: null };
  (window as unknown as { __alloyMock: MockState }).__alloyMock = state;
  const pickOpen = [...(script.pickOpen ?? [])];
  const pickSave = [...(script.pickSave ?? [])];
  const confirms = [...(script.confirm ?? [])];
  const delays = [...(script.executeDelays ?? [])];
  const log = (name: string, ...args: unknown[]) => state.calls.push({ name, args });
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
      const delay = delays.shift() ?? 0;
      if (delay) await new Promise((r) => setTimeout(r, delay));
      return executeText(text, index);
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
    async onCloseRequested(allow) {
      log("onCloseRequested");
      state.closeHandler = allow;
    },
    async ready() {
      log("ready");
      return "alloy-gui (mock backend)";
    },
    async smokeModel() {
      return script.smokeModel ?? null;
    },
    async smokeReport(report) {
      log("smokeReport", report);
    },
  };
}
