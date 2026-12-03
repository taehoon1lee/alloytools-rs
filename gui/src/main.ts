// Alloy (Rust) desktop UI: editor + command list + result view (graph from crates/alloy-viz, or text).
import { EditorView, basicSetup } from "codemirror";
import { EditorSelection, type Text } from "@codemirror/state";
import { alloyLanguage } from "./alloyLanguage";
import { tauriBackend, type Analysis, type Backend, type CommandDto, type ErrorDto, type RunDto, type TemporalOp, type VizDto } from "./backend";
import { drawToSvg } from "./drawSvg";
import {
  applyEdits,
  editSpans,
  LspClient,
  lspExtensions,
  offsetIn,
  samePath,
  showDiagnostics,
  SYMBOL_KIND,
  toOffset,
  toPosition,
  uriToPath,
  type LspLocation,
  type LspSymbol,
} from "./lsp";
import { GRAPH_FONT, measureTextMetrics } from "./metrics";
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
const outlineList = $<HTMLUListElement>("outline");
const stopButton = $<HTMLButtonElement>("stop");

let path: string | null = null;
let dirty = false;
let running = false;
let analysis: Analysis = { commands: [], error: null };
let analyzeTimer: number | undefined;
let analyzeSeq = 0; // results of an older analysis must not overwrite a newer one
let fileGen = 0; // bumped when another file is opened: late results of the previous file are dropped

// Editor features (diagnostics, hover, definition, outline, rename) come from the language server (src/lsp.ts).
let lspMessages = 0; // window/showMessage notifications so far
const lsp = new LspClient(() => backend, {
  diagnostics: (d) => showDiagnostics(editor, d),
  message: (t, warning) => {
    lspMessages++;
    setStatus(t, warning);
  },
});
let lspSent: string | null = null; // the text the server has (didOpen/didChange)

const editor = new EditorView({
  parent: $<HTMLDivElement>("editor"),
  doc: "",
  extensions: [
    basicSetup,
    alloyLanguage,
    lspExtensions({ client: lsp, goTo: (loc) => void goTo(loc), rename: (view, pos) => startRename(view, pos) }),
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
  void lspRefresh(source);
  return true;
}

/** Sends `source` to the language server and asks for the outline; the parse that answers also reports problems. */
async function lspRefresh(source: string): Promise<void> {
  if (path === null || lsp.documentUri === null) return;
  const gen = fileGen;
  if (source !== lspSent) {
    lspSent = source;
    await lsp.change(source);
  }
  const r = await lsp.symbols();
  if (r === null || gen !== fileGen || text() !== source) return; // superseded
  // The Java server publishes errors when a parse fails and clears them only after a *syntax* error; a model
  // that parses has no errors, so clear what an earlier parse reported.
  if (r.ok && !r.diagnosed) showDiagnostics(editor, []);
  renderOutline(r.ok ? r.symbols : null);
}

function renderOutline(symbols: LspSymbol[] | null) {
  outlineList.replaceChildren();
  if (symbols === null) return;
  for (const s of symbols) {
    const li = document.createElement("li");
    const kind = document.createElement("span");
    kind.className = "sym-kind";
    kind.textContent = SYMBOL_KIND[s.kind] ?? "?";
    const name = document.createElement("button");
    name.className = "sym-name";
    name.textContent = s.containerName ? `${s.containerName}.${s.name}` : s.name;
    name.title = "Go to declaration";
    name.addEventListener("click", () => void goTo(s.location));
    li.append(kind, name);
    outlineList.append(li);
  }
}

function selectRange(loc: LspLocation) {
  const doc = editor.state.doc;
  const from = toOffset(doc, loc.range.start);
  editor.dispatch({ selection: EditorSelection.single(from, Math.max(from, toOffset(doc, loc.range.end))), scrollIntoView: true });
  editor.focus();
}

/** Go to a definition: select it in this file, or open the file that declares it (e.g. a util/ library module). */
async function goTo(loc: LspLocation) {
  const target = uriToPath(loc.uri);
  if (target === null) return;
  if (path !== null && samePath(target, path)) {
    selectRange(loc);
    return;
  }
  if (!(await confirmDiscard())) return;
  try {
    await openPath(target);
    selectRange(loc);
  } catch (e) {
    setStatus(describe(e), true);
  }
}

/** F2: an inline box asks for the new name at the symbol under the cursor. */
function startRename(view: EditorView, pos: number) {
  if (path === null) return;
  document.querySelector(".rename-input")?.remove();
  const word = view.state.wordAt(pos);
  const input = document.createElement("input");
  input.className = "rename-input";
  input.value = word ? view.state.sliceDoc(word.from, word.to) : "";
  const at = view.coordsAtPos(pos);
  input.style.left = `${at ? at.left : 40}px`;
  input.style.top = `${at ? at.bottom + 2 : 40}px`;
  let done = false;
  const close = () => {
    if (done) return;
    done = true;
    input.remove();
    view.focus();
  };
  input.addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      e.preventDefault();
      const name = input.value.trim();
      close();
      if (name) void renameAt(pos, name);
    } else if (e.key === "Escape") {
      e.preventDefault();
      close();
    }
  });
  input.addEventListener("blur", close);
  document.body.append(input);
  input.select();
  input.focus();
}

async function renameAt(pos: number, newName: string) {
  if (path === null) return;
  const source = text();
  if (source !== lspSent) {
    lspSent = source;
    await lsp.change(source);
  }
  const shown = lspMessages;
  const changes = await lsp.rename(toPosition(editor.state.doc, pos), newName);
  if (!changes || Object.keys(changes).length === 0) {
    if (lspMessages === shown) setStatus("nothing to rename here"); // else the server said why
    return;
  }
  if (text() !== source) {
    setStatus("the text changed while renaming; try again", true);
    return;
  }
  const here = path;
  let edits = 0;
  const others: [string, typeof changes[string]][] = [];
  for (const [uri, list] of Object.entries(changes)) {
    const p = uriToPath(uri);
    if (p === null) continue;
    if (samePath(p, here)) {
      const doc = editor.state.doc;
      const spans = editSpans(list, (x) => toOffset(doc, x));
      editor.dispatch({ changes: spans }); // positions refer to `doc`; the cursor is mapped through them
      edits += spans.length;
    } else {
      others.push([p, list]);
    }
  }
  if (others.length > 0 && (await backend.confirm(`Renaming also changes ${others.length} other file(s) in this folder. Apply?`))) {
    for (const [p, list] of others) {
      const t = await backend.readText(p);
      await backend.writeText(p, applyEdits(t, list, (x) => offsetIn(t, x)));
      edits += list.length;
    }
  }
  setStatus(`renamed to ${newName} (${edits} edit(s))`);
}

function scheduleAnalyze() {
  window.clearTimeout(analyzeTimer);
  analyzeTimer = window.setTimeout(() => void analyzeNow(), 500);
}

// Graph view settings survive re-executions (Java VizGUI keeps the theme across instances).
let vizTheme = "default";
let vizProject: string[] = [];
let vizFit = true;
let resultGen = 0; // bumped on every new result: stale graph renders are dropped

/** Shows a run: verdict, then (for an instance) Graph and Text tabs and the trace state selector. */
async function renderResult(r: RunDto): Promise<void> {
  const gen = ++resultGen;
  resultBox.replaceChildren();
  const head = document.createElement("p");
  head.className = "verdict";
  if (r.error?.kind === "stopped") {
    head.textContent = `${r.command?.label ?? "command"}: Solving stopped.`;
    resultBox.append(head);
    return;
  }
  if (r.error || r.sat === null || r.command === null) {
    head.classList.add("error");
    head.textContent = r.error ? errorText(r.error) : "no result";
    resultBox.append(head);
    if (r.error) showErrorLocation(r.error);
    return;
  }
  const nth = r.answer > 1 ? ` — instance ${r.answer}` : "";
  head.textContent = `${r.command.label}: ${verdict(r.command, r.sat)}${nth} (${timing(r)})`;
  resultBox.append(head);
  const inst = r.instance;
  if (!inst) return;

  let state = 0;
  let tab: "graph" | "text" = r.run_id > 0 ? "graph" : "text";
  const tabs = document.createElement("div");
  tabs.className = "tabs";
  const graphTab = document.createElement("button");
  graphTab.textContent = "Graph";
  graphTab.disabled = r.run_id === 0;
  const textTab = document.createElement("button");
  textTab.textContent = "Text";
  tabs.append(graphTab, textTab);
  if (r.can_next && r.run_id > 0) {
    // Java's Next (A4Solution.next): another instance of the same command, the ones shown so far excluded
    const nextButton = document.createElement("button");
    nextButton.className = "next-button";
    nextButton.textContent = "Next";
    nextButton.title = "Show another instance";
    nextButton.disabled = running;
    nextButton.addEventListener("click", () => void showNext(r.command?.label ?? "command", () => backend.nextInstance(r.run_id)));
    tabs.append(nextButton);
  }
  if (r.temporal_next && r.run_id > 0) {
    // Java VizGUI's buttons for a temporal instance (A4Solution.fork); New Fork changes the state after the shown one
    const group = document.createElement("span");
    group.className = "temporal-buttons";
    const buttons: [TemporalOp, string, string, boolean][] = [
      ["config", "New Config", "Show a new configuration", r.temporal_next.config],
      ["trace", "New Trace", "Show a new trace", r.temporal_next.trace],
      ["init", "New Init", "Show a new initial state", true],
      ["fork", "New Fork", "Show a new fork", true],
    ];
    for (const [op, name, title, allowed] of buttons) {
      const b = document.createElement("button");
      b.className = "next-button temporal-next";
      b.dataset.op = op;
      b.dataset.allowed = allowed ? "1" : "0";
      b.textContent = name;
      b.title = title;
      b.disabled = running || !allowed;
      b.addEventListener("click", () => void showNext(r.command?.label ?? "command", () => backend.nextTemporal(r.run_id, op, state + 1)));
      group.append(b);
    }
    tabs.append(group);
  }

  const nav = document.createElement("div");
  nav.className = "states";
  if (inst.states.length > 1) {
    inst.states.forEach((_, i) => {
      const b = document.createElement("button");
      b.textContent = stateLabel(i, inst.loop_state, inst.trace_length);
      b.addEventListener("click", () => {
        nav.querySelectorAll("button").forEach((x) => x.classList.remove("on"));
        b.classList.add("on");
        state = i;
        void show();
      });
      if (i === 0) b.classList.add("on");
      nav.append(b);
    });
  }

  const pre = document.createElement("pre");
  pre.className = "instance";
  const graph = document.createElement("div");
  graph.className = "graph";
  const controls = document.createElement("div");
  controls.className = "viz-controls";
  const canvas = document.createElement("div");
  canvas.className = "graph-canvas";
  graph.append(controls, canvas);
  resultBox.append(tabs, nav, graph, pre);

  const renderControls = (projectable: string[]) => {
    controls.replaceChildren();
    const theme = document.createElement("select");
    theme.title = "Theme";
    for (const [value, label] of [["default", "Default theme"], ["magic", "Magic Layout"], ["file", "Theme file…"]]) {
      const o = document.createElement("option");
      o.value = value;
      o.textContent = label;
      theme.append(o);
    }
    if (vizTheme.startsWith("thm:")) {
      const o = document.createElement("option");
      o.value = vizTheme;
      o.textContent = vizTheme.slice(4).split(/[\\/]/).pop() ?? vizTheme;
      theme.insertBefore(o, theme.lastChild);
    }
    theme.value = vizTheme;
    theme.addEventListener("change", async () => {
      if (theme.value === "file") {
        const p = await backend.pickTheme();
        if (p) vizTheme = `thm:${p}`;
        theme.value = vizTheme;
        if (!p) return;
      } else {
        vizTheme = theme.value;
      }
      void show();
    });
    controls.append(theme);
    for (const t of projectable) {
      const label = document.createElement("label");
      const box = document.createElement("input");
      box.type = "checkbox";
      box.checked = vizProject.includes(t);
      box.addEventListener("change", () => {
        vizProject = box.checked ? [...vizProject, t] : vizProject.filter((x) => x !== t);
        void show();
      });
      label.append(box, ` ${t}`);
      label.title = `Project over ${t}`;
      controls.append(label);
    }
    const fit = document.createElement("label");
    const fitBox = document.createElement("input");
    fitBox.type = "checkbox";
    fitBox.checked = vizFit;
    fitBox.addEventListener("change", () => {
      vizFit = fitBox.checked;
      canvas.classList.toggle("fit", vizFit);
    });
    fit.append(fitBox, " Fit");
    fit.className = "fit-toggle";
    controls.append(fit);
  };

  const drawGraph = async () => {
    const want = resultGen;
    canvas.replaceChildren();
    canvas.classList.toggle("fit", vizFit);
    let v: VizDto;
    try {
      v = await backend.visualize(r.run_id, state, vizTheme, vizProject.filter(Boolean));
    } catch (e) {
      if (want === resultGen) canvas.textContent = `graph failed: ${describe(e)}`;
      return;
    }
    if (want !== resultGen) return; // a newer result replaced this one
    renderControls(v.projectable);
    if (v.error) {
      canvas.textContent = errorText(v.error);
      canvas.classList.add("error");
      return;
    }
    canvas.classList.remove("error");
    const svg = drawToSvg({ scale: v.scale, ops: v.ops }, { width: v.width, height: v.height, fontFamily: GRAPH_FONT });
    const doc = new DOMParser().parseFromString(svg, "image/svg+xml");
    canvas.append(document.importNode(doc.documentElement, true));
  };

  const show = async () => {
    graphTab.classList.toggle("on", tab === "graph");
    textTab.classList.toggle("on", tab === "text");
    graph.hidden = tab !== "graph";
    pre.hidden = tab !== "text";
    pre.textContent = stateText(inst.states[state] ?? {});
    if (tab === "graph" && gen === resultGen) await drawGraph();
  };
  graphTab.addEventListener("click", () => {
    tab = "graph";
    void show();
  });
  textTab.addEventListener("click", () => {
    tab = "text";
    void show();
  });
  await show();
}

/**
 * Java's Next (static) or one of VizGUI's temporal buttons (`call`): replaces the result with the next instance, or
 * says that there are no more. After "no more", a static Next stays disabled; the temporal buttons stay as they were
 * (VizGUI does not update its display then).
 */
async function showNext(label: string, call: () => Promise<RunDto>): Promise<void> {
  if (running) return;
  const gen = fileGen;
  running = true;
  stopButton.hidden = false;
  stopButton.disabled = false;
  renderCommands();
  resultBox.querySelectorAll<HTMLButtonElement>(".next-button").forEach((b) => (b.disabled = true));
  setStatus(`Looking for another instance of ${label}…`);
  let keepNext = true;
  try {
    const r = await call();
    if (gen !== fileGen) return;
    if (r.error?.kind === "stopped") {
      setStatus("stopped");
    } else if (r.error) {
      setStatus(errorText(r.error), true);
    } else if (!r.sat) {
      // Java SimpleReporter: "There are no more satisfying instances.\n\nNote: due to symmetry breaking ..."
      keepNext = false;
      const note = document.createElement("p");
      note.className = "next-note";
      note.textContent =
        "There are no more satisfying instances. Note: due to symmetry breaking and other optimizations, some equivalent solutions may have been omitted.";
      resultBox.querySelector(".verdict")?.after(note);
      setStatus("no more instances");
    } else {
      setStatus("done");
      await renderResult(r);
    }
  } catch (e) {
    if (gen === fileGen) setStatus(`next failed: ${describe(e)}`, true);
  } finally {
    running = false;
    stopButton.hidden = true;
    renderCommands();
    resultBox
      .querySelectorAll<HTMLButtonElement>(".next-button")
      .forEach((b) => (b.disabled = b.dataset.allowed === "0" || !(keepNext || b.classList.contains("temporal-next"))));
  }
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
  stopButton.hidden = false;
  stopButton.disabled = false;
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
    if (r.error?.kind === "stopped") setStatus("stopped");
    else setStatus(r.error ? "execution failed" : "done", r.error !== null);
    await renderResult(r);
    return r;
  } catch (e) {
    if (gen === fileGen) setStatus(`execution failed: ${describe(e)}`, true);
    return null;
  } finally {
    running = false;
    stopButton.hidden = true;
    renderCommands();
    resultBox.querySelectorAll<HTMLButtonElement>(".next-button").forEach((b) => (b.disabled = b.dataset.allowed === "0"));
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
  outlineList.replaceChildren();
  showDiagnostics(editor, []);
  window.clearTimeout(analyzeTimer);
  lspSent = content;
  await lsp.open(p, content);
  await analyzeNow();
}

async function saveTo(p: string) {
  const doc: Text = editor.state.doc; // CodeMirror documents are immutable: identity = unchanged
  await backend.writeText(p, doc.toString());
  if (path !== p) {
    fileGen++;
    lspSent = doc.toString();
    await lsp.open(p, lspSent); // Save as: the server knows the document under its new name
  }
  path = p;
  setDirty(editor.state.doc !== doc); // stay dirty if the user typed while the file was written
  await analyzeNow();
}

async function confirmDiscard(): Promise<boolean> {
  return !dirty || (await backend.confirm("Discard unsaved changes?"));
}

stopButton.addEventListener("click", () => {
  stopButton.disabled = true;
  setStatus("Stopping…");
  void backend.stopExecution().catch((e) => setStatus(describe(e), true));
});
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
    const symbols = await lsp.symbols(); // the language server on the same text (crates/alloy-lsp)
    report.lsp_symbols = symbols?.ok ? symbols.symbols.length : null;
    const first = analysis.commands[0];
    const r = first ? await executeCommand(first.index, first.label) : null;
    report.label = r?.command?.label ?? null;
    report.sat = r?.sat ?? null;
    report.run_error = r?.error?.msg ?? null;
    report.instance_text_lines = r?.instance ? stateText(r.instance.states[0] ?? {}).split("\n").length : 0;
    report.rendered_verdict = resultBox.querySelector(".verdict")?.textContent ?? null;
    report.run_id = r?.run_id ?? 0;
    report.graph_texts = resultBox.querySelectorAll(".graph-canvas svg text").length;
    report.graph_paths = resultBox.querySelectorAll(".graph-canvas svg path").length;
    report.graph_error = resultBox.querySelector(".graph-canvas.error")?.textContent ?? null;
    report.graph_svg = resultBox.querySelector(".graph-canvas svg")?.outerHTML ?? null;
  } catch (e) {
    report.exception = describe(e);
  }
  await backend.smokeReport(report);
}

async function start() {
  if (import.meta.env.DEV && new URLSearchParams(location.search).has("mock")) {
    const { createMockBackend } = await import("./testing/mockBackend");
    backend = createMockBackend((window as unknown as { __alloyMockScript?: object }).__alloyMockScript ?? {});
    (window as unknown as { __alloyEditor: EditorView }).__alloyEditor = editor; // tests place the cursor / mouse
  }
  // Java SimpleGUI asks before quitting with modified text.
  await backend.onCloseRequested(confirmDiscard);
  // The visualizer lays out node boxes with the widths of the font the graph is drawn in.
  try {
    await backend.setTextMetrics(measureTextMetrics());
  } catch (e) {
    setStatus(`font measurement failed (graph boxes may not fit their labels): ${describe(e)}`, true);
  }
  setDirty(false);
  renderCommands();
  const model = await backend.smokeModel();
  if (model !== null) {
    await smoke(model);
    return;
  }
  const v = await backend.ready(navigator.userAgent);
  setStatus(`${v} — open an .als file to start`);
  const first = await backend.startupFile(); // `alloy-gui model.als` / "Open with"
  if (first !== null) await openPath(first).catch((e) => setStatus(describe(e), true));
}

void start();
