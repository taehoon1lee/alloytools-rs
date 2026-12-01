// Alloy (Rust) desktop UI: editor + command list + textual instance view.
// The visualizer graph arrives once crates/alloy-viz exists (TASKS_GUI G1–G3).
import { EditorView, basicSetup } from "codemirror";
import { EditorSelection, type Text } from "@codemirror/state";
import { alloyLanguage } from "./alloyLanguage";
import { tauriBackend, type Analysis, type Backend, type CommandDto, type ErrorDto, type RunDto } from "./backend";
import { stateLabel, stateText, timing, verdict } from "./present";
import "./style.css";

// The UI reaches the analyzer only through `backend`. UI tests (gui/tests, dev server with `?mock`) swap in a
// scripted mock; `import.meta.env.DEV` is false in production builds, so that branch is not bundled.
let backend: Backend = tauriBackend;

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const fileLabel = $<HTMLSpanElement>("file");
const commandList = $<HTMLUListElement>("commands");
const resultBox = $<HTMLDivElement>("result");
const statusBar = $<HTMLDivElement>("status");

let path: string | null = null;
let dirty = false;
let running = false;
let analysis: Analysis = { commands: [], error: null };
let analyzeTimer: number | undefined;
let analyzeSeq = 0; // results of an older analysis must not overwrite a newer one
let fileGen = 0; // bumped when another file is opened: late results of the previous file are dropped

const editor = new EditorView({
  parent: $<HTMLDivElement>("editor"),
  doc: "",
  extensions: [
    basicSetup,
    alloyLanguage,
    EditorView.updateListener.of((u) => {
      if (u.docChanged) {
        setDirty(true);
        scheduleAnalyze();
      }
    }),
  ],
});

function setStatus(text: string, isError = false) {
  statusBar.textContent = text;
  statusBar.classList.toggle("error", isError);
}

function setDirty(d: boolean) {
  dirty = d;
  fileLabel.textContent = (path ?? "untitled") + (dirty ? " *" : "");
}

function text(): string {
  return editor.state.doc.toString();
}

function sameFile(a: string, b: string): boolean {
  const norm = (s: string) => s.replace(/\\/g, "/").toLowerCase();
  return norm(a) === norm(b);
}

function inOtherFile(e: ErrorDto): boolean {
  return e.file !== "" && path !== null && !sameFile(e.file, path);
}

function errorText(e: ErrorDto): string {
  const file = inOtherFile(e) ? ` in ${e.file.split(/[\\/]/).pop()}` : "";
  const where = e.line > 0 ? ` (line ${e.line}, column ${e.col}${file})` : file ? ` (${file.trim()})` : "";
  return `${e.kind.replace("_", " ")}${where}: ${e.msg}`;
}

function showErrorLocation(e: ErrorDto) {
  if (e.line < 1 || inOtherFile(e)) return;
  const line = editor.state.doc.line(Math.min(e.line, editor.state.doc.lines));
  const pos = Math.min(line.from + Math.max(e.col - 1, 0), line.to);
  editor.dispatch({ selection: EditorSelection.cursor(pos), scrollIntoView: true });
}

function describe(e: unknown): string {
  if (e && typeof e === "object" && "msg" in e) return String((e as { msg: unknown }).msg);
  return String(e);
}

function renderCommands() {
  commandList.replaceChildren();
  for (const c of analysis.commands) {
    const li = document.createElement("li");
    const button = document.createElement("button");
    button.textContent = "Execute";
    button.disabled = running || path === null;
    button.addEventListener("click", () => void executeCommand(c.index, c.label));
    const label = document.createElement("span");
    label.className = "cmd-label";
    label.textContent = c.label;
    const scope = document.createElement("span");
    scope.className = "cmd-scope";
    scope.textContent = c.scope;
    li.append(button, label, scope);
    commandList.append(li);
  }
  if (analysis.error) {
    const li = document.createElement("li");
    li.className = "error";
    li.textContent = errorText(analysis.error);
    commandList.append(li);
  }
}

/** Analyzes `source` (default: the editor text). Returns false if a newer analysis superseded this one. */
async function analyzeNow(source = text()): Promise<boolean> {
  if (path === null) return false;
  const seq = ++analyzeSeq;
  let result: Analysis;
  try {
    result = await backend.analyze(path, source);
  } catch (e) {
    if (seq !== analyzeSeq) return false;
    analysis = { commands: [], error: null };
    renderCommands();
    setStatus(`analysis failed: ${describe(e)}`, true);
    return true;
  }
  if (seq !== analyzeSeq) return false;
  analysis = result;
  renderCommands();
  if (analysis.error) setStatus(errorText(analysis.error), true);
  else setStatus(`${analysis.commands.length} command(s)`);
  return true;
}

function scheduleAnalyze() {
  window.clearTimeout(analyzeTimer);
  analyzeTimer = window.setTimeout(() => void analyzeNow(), 500);
}

function renderResult(r: RunDto) {
  resultBox.replaceChildren();
  const head = document.createElement("p");
  head.className = "verdict";
  if (r.error || r.sat === null || r.command === null) {
    head.classList.add("error");
    head.textContent = r.error ? errorText(r.error) : "no result";
    resultBox.append(head);
    if (r.error) showErrorLocation(r.error);
    return;
  }
  head.textContent = `${r.command.label}: ${verdict(r.command, r.sat)} (${timing(r)})`;
  resultBox.append(head);
  const inst = r.instance;
  if (!inst) return;
  const pre = document.createElement("pre");
  pre.className = "instance";
  const show = (i: number) => (pre.textContent = stateText(inst.states[i] ?? {}));
  if (inst.states.length > 1) {
    const nav = document.createElement("div");
    nav.className = "states";
    inst.states.forEach((_, i) => {
      const b = document.createElement("button");
      b.textContent = stateLabel(i, inst.loop_state, inst.trace_length);
      b.addEventListener("click", () => {
        nav.querySelectorAll("button").forEach((x) => x.classList.remove("on"));
        b.classList.add("on");
        show(i);
      });
      if (i === 0) b.classList.add("on");
      nav.append(b);
    });
    resultBox.append(nav);
  }
  show(0);
  resultBox.append(pre);
}

/**
 * Executes the command the user clicked (index + label from the last analysis) on the current editor text.
 * The text may have changed since that analysis, so it is analyzed again first and the command is looked up
 * by label; the same text snapshot is then executed (Java runs `text.takeSnapshot()` the same way).
 */
async function executeCommand(index: number, label: string): Promise<RunDto | null> {
  if (path === null || running) return null;
  const gen = fileGen;
  const p = path;
  const snapshot = text();
  running = true;
  renderCommands();
  setStatus(`Executing ${label}…`);
  try {
    window.clearTimeout(analyzeTimer);
    await analyzeNow(snapshot);
    if (gen !== fileGen) return null;
    let target: CommandDto | undefined = analysis.commands[index];
    if (!target || target.label !== label) target = analysis.commands.find((c) => c.label === label);
    if (!target) {
      setStatus(
        analysis.error ? errorText(analysis.error) : `command "${label}" is no longer in the model`,
        true,
      );
      return null;
    }
    setStatus(`Executing ${label}…`); // the re-analysis above reported "N command(s)"
    const r = await backend.execute(p, snapshot, target.index);
    if (gen !== fileGen) return null; // another file was opened meanwhile
    renderResult(r);
    setStatus(r.error ? "execution failed" : "done", r.error !== null);
    return r;
  } catch (e) {
    if (gen === fileGen) setStatus(`execution failed: ${describe(e)}`, true);
    return null;
  } finally {
    running = false;
    renderCommands();
    if (text() !== snapshot) scheduleAnalyze(); // edits made while the command ran
  }
}

async function openPath(p: string) {
  const content = await backend.readText(p);
  fileGen++;
  path = p;
  editor.dispatch({ changes: { from: 0, to: editor.state.doc.length, insert: content } });
  setDirty(false);
  resultBox.replaceChildren();
  window.clearTimeout(analyzeTimer);
  await analyzeNow();
}

async function saveTo(p: string) {
  const doc: Text = editor.state.doc; // CodeMirror documents are immutable: identity = unchanged
  await backend.writeText(p, doc.toString());
  if (path !== p) fileGen++;
  path = p;
  setDirty(editor.state.doc !== doc); // stay dirty if the user typed while the file was written
  await analyzeNow();
}

async function confirmDiscard(): Promise<boolean> {
  return !dirty || (await backend.confirm("Discard unsaved changes?"));
}

$<HTMLButtonElement>("open").addEventListener("click", async () => {
  if (!(await confirmDiscard())) return;
  const p = await backend.pickOpen();
  if (p) await openPath(p).catch((e) => setStatus(describe(e), true));
});
$<HTMLButtonElement>("save").addEventListener("click", async () => {
  const p = path ?? (await backend.pickSave("untitled.als"));
  if (p) await saveTo(p).catch((e) => setStatus(describe(e), true));
});
$<HTMLButtonElement>("saveas").addEventListener("click", async () => {
  const p = await backend.pickSave(path ?? "untitled.als");
  if (p) await saveTo(p).catch((e) => setStatus(describe(e), true));
});
window.addEventListener("keydown", (ev) => {
  if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === "s") {
    ev.preventDefault();
    $<HTMLButtonElement>("save").click();
  }
});

// Smoke mode (gui/smoke.ps1): drive the same functions a user would, then report and let the app exit.
async function smoke(model: string) {
  const report: Record<string, unknown> = { model };
  try {
    await openPath(model);
    report.commands = analysis.commands.length;
    report.analysis_error = analysis.error?.msg ?? null;
    const first = analysis.commands[0];
    const r = first ? await executeCommand(first.index, first.label) : null;
    report.label = r?.command?.label ?? null;
    report.sat = r?.sat ?? null;
    report.run_error = r?.error?.msg ?? null;
    report.instance_text_lines = r?.instance ? stateText(r.instance.states[0] ?? {}).split("\n").length : 0;
    report.rendered_verdict = resultBox.querySelector(".verdict")?.textContent ?? null;
  } catch (e) {
    report.exception = describe(e);
  }
  await backend.smokeReport(report);
}

async function start() {
  if (import.meta.env.DEV && new URLSearchParams(location.search).has("mock")) {
    const { createMockBackend } = await import("./testing/mockBackend");
    backend = createMockBackend((window as unknown as { __alloyMockScript?: object }).__alloyMockScript ?? {});
  }
  // Java SimpleGUI asks before quitting with modified text.
  await backend.onCloseRequested(confirmDiscard);
  setDirty(false);
  renderCommands();
  const model = await backend.smokeModel();
  if (model !== null) {
    await smoke(model);
    return;
  }
  const v = await backend.ready(navigator.userAgent);
  setStatus(`${v} — open an .als file to start`);
}

void start();
