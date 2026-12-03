// IPC contract with the Rust side (gui/src-tauri/src/backend.rs + main.rs). The UI talks to the analyzer only
// through the `Backend` interface, so UI tests can swap in a mock implementation (TASKS_GUI G5.3).
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { ask, open, save } from "@tauri-apps/plugin-dialog";

export interface ErrorDto {
  kind: "syntax_error" | "type_error" | "error" | "unsupported" | "internal" | "stopped";
  msg: string;
  file: string;
  line: number; // 1-based, -1 if unknown
  col: number;
}

export interface CommandDto {
  index: number;
  label: string;
  kind: "run" | "check";
  expects: number; // -1 none, 0 expect unsat, 1 expect sat (Java Command.expects)
  scope: string; // Java Command.toString()
}

export interface Analysis {
  commands: CommandDto[];
  error: ErrorDto | null;
}

export interface InstanceDto {
  trace_length: number;
  loop_state: number;
  states: Record<string, string[][]>[];
}

export interface RunDto {
  /** handle for visualize(); 0 when there is no instance */
  run_id: number;
  /** 1 for the first answer, 2.. for Next's answers, 0 when there is none */
  answer: number;
  /** Next can ask for another instance (static SAT answers) */
  can_next: boolean;
  /** temporal SAT answers: which of Java VizGUI's New Config / New Trace are enabled (New Init / New Fork always) */
  temporal_next: { config: boolean; trace: boolean } | null;
  command: CommandDto | null;
  sat: boolean | null;
  temporal: boolean;
  translate_ms: number;
  solve_ms: number;
  instance: InstanceDto | null;
  error: ErrorDto | null;
}

/** Java VizGUI's buttons for a temporal instance (A4Solution.fork): New Config, New Trace, New Init, New Fork. */
export type TemporalOp = "config" | "trace" | "init" | "fork";

/** Font measurements of the webview (src/metrics.ts) that the Rust layout uses. */
export interface MetricsDto {
  ascent: number;
  descent: number;
  plain: Record<string, number>;
  bold: Record<string, number>;
  fallback_plain: number;
  fallback_bold: number;
}

/** The graph view of one trace state: paint ops shaped like the harness `draw` section (harness/SCHEMA_VIZ.md). */
export interface VizDto {
  width: number;
  height: number;
  scale: number;
  ops: import("./drawSvg").DrawOp[];
  projectable: string[];
  projected: string[];
  error: ErrorDto | null;
}

/** One message to the in-process language server (crates/alloy-lsp, a port of the Java Alloy LSP). */
export interface LspReply {
  /** the response's result (null for a notification) */
  result: unknown;
  /** the response's error, e.g. {code: -32601, message} */
  error: { code: number; message: string } | null;
  /** notifications the server sent while handling the message (e.g. textDocument/publishDiagnostics) */
  notes: { method: string; params: any }[];
}

export interface Backend {
  readText(path: string): Promise<string>;
  writeText(path: string, text: string): Promise<void>;
  analyze(path: string, text: string): Promise<Analysis>;
  execute(path: string, text: string, index: number): Promise<RunDto>;
  /** Stop button: the running execute() ends with an error of kind "stopped" */
  stopExecution(): Promise<void>;
  /** Java's Next on the latest answer `runId`: another instance, or sat === false when there are no more */
  nextInstance(runId: number): Promise<RunDto>;
  /** VizGUI's temporal buttons on the latest answer `runId`; forkState: the state New Fork changes (shown + 1) */
  nextTemporal(runId: number, op: TemporalOp, forkState: number): Promise<RunDto>;
  pickOpen(): Promise<string | null>;
  pickSave(defaultPath?: string): Promise<string | null>;
  confirm(message: string): Promise<boolean>;
  pickTheme(): Promise<string | null>;
  setTextMetrics(metrics: MetricsDto): Promise<void>;
  /** theme: "default" | "magic" | "thm:<path>"; project: type names (Java VizState.project) */
  visualize(runId: number, traceState: number, theme: string, project: string[]): Promise<VizDto>;
  /** Calls `allow` when the user closes the window; the window closes only if it resolves to true. */
  onCloseRequested(allow: () => Promise<boolean>): Promise<void>;
  /** request === false sends a notification; `initialize` starts a fresh server (new workspace root) */
  lsp(method: string, params: unknown, request: boolean): Promise<LspReply>;
  ready(userAgent: string): Promise<string>;
  /** a model named on the command line, opened at start (null if none) */
  startupFile(): Promise<string | null>;
  smokeModel(): Promise<string | null>;
  smokeReport(report: Record<string, unknown>): Promise<void>;
}

const alloyFilter = [{ name: "Alloy models", extensions: ["als"] }];

export const tauriBackend: Backend = {
  readText: (path) => invoke<string>("read_text", { path }),
  writeText: (path, text) => invoke<void>("write_text", { path, text }),
  analyze: (path, text) => invoke<Analysis>("analyze", { path, text }),
  execute: (path, text, index) => invoke<RunDto>("execute", { path, text, index }),
  stopExecution: () => invoke<void>("stop_execution"),
  nextInstance: (runId) => invoke<RunDto>("next_instance", { runId }),
  nextTemporal: (runId, op, forkState) => invoke<RunDto>("next_temporal", { runId, op, forkState }),
  pickOpen: async () => {
    const p = await open({ multiple: false, directory: false, filters: alloyFilter });
    return typeof p === "string" ? p : null;
  },
  pickSave: async (defaultPath) => (await save({ defaultPath, filters: alloyFilter })) ?? null,
  confirm: (message) => ask(message, { title: "Alloy (Rust)", kind: "warning" }),
  pickTheme: async () => {
    const p = await open({ multiple: false, directory: false, filters: [{ name: "Alloy themes", extensions: ["thm"] }] });
    return typeof p === "string" ? p : null;
  },
  setTextMetrics: (metrics) => invoke<void>("set_text_metrics", { metrics }),
  visualize: (runId, traceState, theme, project) => invoke<VizDto>("visualize", { runId, traceState, theme, project }),
  onCloseRequested: async (allow) => {
    // Not preventing lets Tauri's handler destroy the window (needs core:window:allow-destroy).
    await getCurrentWindow().onCloseRequested(async (event) => {
      if (!(await allow())) event.preventDefault();
    });
  },
  lsp: (method, params, request) => invoke<LspReply>("lsp_call", { method, params, request }),
  ready: (userAgent) => invoke<string>("ready", { userAgent }),
  startupFile: () => invoke<string | null>("startup_file"),
  smokeModel: () => invoke<string | null>("smoke_model"),
  smokeReport: (report) => invoke<void>("smoke_report", { report }),
};
