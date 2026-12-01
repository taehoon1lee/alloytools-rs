// IPC contract with the Rust side (gui/src-tauri/src/backend.rs + main.rs). The UI talks to the analyzer only
// through the `Backend` interface, so UI tests can swap in a mock implementation (TASKS_GUI G5.3).
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { ask, open, save } from "@tauri-apps/plugin-dialog";

export interface ErrorDto {
  kind: "syntax_error" | "type_error" | "error" | "unsupported" | "internal";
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
  command: CommandDto | null;
  sat: boolean | null;
  temporal: boolean;
  translate_ms: number;
  solve_ms: number;
  instance: InstanceDto | null;
  error: ErrorDto | null;
}

export interface Backend {
  readText(path: string): Promise<string>;
  writeText(path: string, text: string): Promise<void>;
  analyze(path: string, text: string): Promise<Analysis>;
  execute(path: string, text: string, index: number): Promise<RunDto>;
  pickOpen(): Promise<string | null>;
  pickSave(defaultPath?: string): Promise<string | null>;
  confirm(message: string): Promise<boolean>;
  /** Calls `allow` when the user closes the window; the window closes only if it resolves to true. */
  onCloseRequested(allow: () => Promise<boolean>): Promise<void>;
  ready(userAgent: string): Promise<string>;
  smokeModel(): Promise<string | null>;
  smokeReport(report: Record<string, unknown>): Promise<void>;
}

const alloyFilter = [{ name: "Alloy models", extensions: ["als"] }];

export const tauriBackend: Backend = {
  readText: (path) => invoke<string>("read_text", { path }),
  writeText: (path, text) => invoke<void>("write_text", { path, text }),
  analyze: (path, text) => invoke<Analysis>("analyze", { path, text }),
  execute: (path, text, index) => invoke<RunDto>("execute", { path, text, index }),
  pickOpen: async () => {
    const p = await open({ multiple: false, directory: false, filters: alloyFilter });
    return typeof p === "string" ? p : null;
  },
  pickSave: async (defaultPath) => (await save({ defaultPath, filters: alloyFilter })) ?? null,
  confirm: (message) => ask(message, { title: "Alloy (Rust)", kind: "warning" }),
  onCloseRequested: async (allow) => {
    // Not preventing lets Tauri's handler destroy the window (needs core:window:allow-destroy).
    await getCurrentWindow().onCloseRequested(async (event) => {
      if (!(await allow())) event.preventDefault();
    });
  },
  ready: (userAgent) => invoke<string>("ready", { userAgent }),
  smokeModel: () => invoke<string | null>("smoke_model"),
  smokeReport: (report) => invoke<void>("smoke_report", { report }),
};
