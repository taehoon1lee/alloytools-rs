// End-to-end scenarios on the real app (no mock): WebDriver through tauri-driver + msedgedriver (WebView2).
// Run by gui/e2e.ps1, which builds the app and starts the drivers:  node tests-e2e/run.mjs <alloy-gui.exe> <model.als>
// The model reaches the app through ALLOY_GUI_OPEN (set by e2e.ps1; the app opens it at start), because WebDriver
// cannot drive the native file dialog and msedgedriver gives `args` to the WebView, not to the process. Everything else goes through the UI as a user would: the analyzer, the solver, the visualizer and the
// language server are the real Rust ones.
const DRIVER = process.env.TAURI_DRIVER_URL ?? "http://127.0.0.1:4444";
const ELEMENT = "element-6066-11e4-a52e-4f735466cecf";
const [app, model, suite = "main"] = process.argv.slice(2);
if (!app || !model) {
  console.error("usage: node tests-e2e/run.mjs <alloy-gui.exe> <model.als> [main|stop|temporal]");
  process.exit(2);
}

let sid = null;
async function wd(method, path, body) {
  const r = await fetch(DRIVER + path, {
    method,
    headers: { "content-type": "application/json" },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const text = await r.text();
  const j = text ? JSON.parse(text) : {};
  if (!r.ok || (j.value && j.value.error)) throw new Error(`${method} ${path}: ${JSON.stringify(j.value ?? j).slice(0, 300)}`);
  return j.value;
}
const s = (p) => `/session/${sid}${p}`;
const findAll = async (css) => (await wd("POST", s("/elements"), { using: "css selector", value: css })).map((e) => e[ELEMENT]);
const text = async (el) => wd("GET", s(`/element/${el}/text`));
const click = async (el) => wd("POST", s(`/element/${el}/click`), {});
const js = async (script, ...args) => wd("POST", s("/execute/sync"), { script, args });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function waitFor(what, fn, timeoutMs = 60000) {
  const end = Date.now() + timeoutMs;
  let last;
  while (Date.now() < end) {
    try {
      const v = await fn();
      if (v) return v;
    } catch (e) {
      last = e;
    }
    await sleep(250);
  }
  throw new Error(`timeout waiting for ${what}${last ? ` (${last.message})` : ""}`);
}

/** Viewport coordinates of the middle of the first occurrence of `word` (whole word) in the editor's line containing `lineText`. */
const COORDS = `
  const [lineText, word] = arguments;
  for (const line of document.querySelectorAll('.cm-line')) {
    if (!line.textContent.includes(lineText)) continue;
    line.scrollIntoView({ block: 'center' });
    const walker = document.createTreeWalker(line, NodeFilter.SHOW_TEXT);
    let acc = '', nodes = [];
    for (let n = walker.nextNode(); n; n = walker.nextNode()) { nodes.push([n, acc.length]); acc += n.textContent; }
    const m = new RegExp('\\\\b' + word + '\\\\b').exec(acc);
    if (!m) return null;
    const at = m.index + 1;
    for (const [n, start] of nodes) {
      if (at >= start && at < start + n.textContent.length) {
        const r = document.createRange(); r.setStart(n, at - start); r.setEnd(n, at - start + 1);
        const b = r.getBoundingClientRect();
        return { x: Math.round(b.left + b.width / 2), y: Math.round(b.top + b.height / 2) };
      }
    }
  }
  return null;`;

async function pointerTo(x, y, clickIt = false, modifier = null) {
  const keyDown = modifier ? [{ type: "keyDown", value: modifier }] : [];
  const keyUp = modifier ? [{ type: "keyUp", value: modifier }] : [];
  const actions = [
    { type: "pointer", id: "mouse", parameters: { pointerType: "mouse" }, actions: [
      { type: "pointerMove", duration: 0, origin: "viewport", x, y },
      ...(clickIt ? [{ type: "pause", duration: 0 }, { type: "pointerDown", button: 0 }, { type: "pointerUp", button: 0 }] : []),
    ] },
  ];
  if (modifier) {
    actions.unshift({ type: "key", id: "kbd", actions: [...keyDown, { type: "pause", duration: 0 }, { type: "pause", duration: 0 }, { type: "pause", duration: 0 }, ...keyUp] });
  }
  await wd("POST", s("/actions"), { actions });
  await wd("DELETE", s("/actions"));
}

async function keys(value) {
  const seq = [...value].flatMap((ch) => [{ type: "keyDown", value: ch }, { type: "keyUp", value: ch }]);
  await wd("POST", s("/actions"), { actions: [{ type: "key", id: "kbd", actions: seq }] });
}

const results = [];
async function scenario(name, fn) {
  const t0 = Date.now();
  try {
    await fn();
    results.push([name, true, Date.now() - t0]);
    console.log(`  ok   ${name} (${Date.now() - t0} ms)`);
  } catch (e) {
    results.push([name, false, Date.now() - t0]);
    console.log(`  FAIL ${name}: ${e.message}`);
  }
}

/** suite "stop": a check that runs ~20 s (tests-e2e/fixtures/hotel-slow.als) is stopped from the UI. */
async function stopSuite() {
  await scenario("Stop ends a long check in the real solver", async () => {
    await waitFor("the command", async () => (await findAll("#commands li button")).length === 1);
    const stop = (await findAll("#stop"))[0];
    if (await js("return !document.getElementById('stop').hidden")) throw new Error("Stop visible before running");
    await click((await findAll("#commands li button"))[0]);
    await waitFor("Stop to show", async () => js("return !document.getElementById('stop').hidden"), 10000);
    await sleep(1500); // let the solver get going
    const t0 = Date.now();
    await click(stop);
    const v = await waitFor("the stopped verdict", async () => {
      const els = await findAll(".verdict");
      return els.length ? await text(els[0]) : null;
    }, 15000);
    if (v !== "NoBadEntry: Solving stopped.") throw new Error(`verdict '${v}'`);
    if (Date.now() - t0 > 5000) throw new Error(`stopping took ${Date.now() - t0} ms`);
    if (await js("return !document.getElementById('stop').hidden")) throw new Error("Stop still visible");
  });
}

const verdict = async () => {
  const els = await findAll(".verdict");
  return els.length ? await text(els[0]) : "";
};
const temporalButton = async (name) => {
  for (const b of await findAll(".temporal-next")) if ((await text(b)) === name) return b;
  throw new Error(`no ${name} button`);
};
const disabled = async (el) => wd("GET", s(`/element/${el}/enabled`)).then((on) => !on);

/** suite "temporal": Java VizGUI's New Config / New Trace / New Init / New Fork (tests-e2e/fixtures/temporal-next.als). */
async function temporalSuite() {
  await scenario("a temporal answer offers New Config / New Trace / New Init / New Fork", async () => {
    await waitFor("the command", async () => (await findAll("#commands li button")).length === 1);
    await click((await findAll("#commands li button"))[0]);
    await waitFor("the instance", async () => (await verdict()).startsWith("run$1: Instance found."), 60000);
    const names = await Promise.all((await findAll(".temporal-next")).map(text));
    if (names.join(",") !== "New Config,New Trace,New Init,New Fork") throw new Error(`buttons ${names}`);
    for (const b of await findAll(".temporal-next")) if (await disabled(b)) throw new Error(`${await text(b)} disabled`);
  });
  await scenario("New Init: another initial state (the real Pardinus iteration), then New Trace is off", async () => {
    await click(await temporalButton("New Init"));
    await waitFor("the second answer", async () => (await verdict()).includes("instance 2"), 60000);
    if (!(await disabled(await temporalButton("New Trace")))) throw new Error("New Trace still enabled after New Init");
    await waitFor("its graph", async () => (await js("return document.querySelectorAll('.graph-canvas svg text').length")) > 0);
  });
  await scenario("no third initial state, a single configuration: there are no more instances (Java's counts)", async () => {
    for (const name of ["New Init", "New Config"]) {
      await js("document.querySelectorAll('.next-note').forEach((n) => n.remove())");
      await click(await temporalButton(name));
      await waitFor(`no more after ${name}`, async () => (await findAll(".next-note")).length > 0, 60000);
      const note = await text((await findAll(".next-note"))[0]);
      if (!note.startsWith("There are no more satisfying instances.")) throw new Error(`note ${note}`);
      if (!(await verdict()).includes("instance 2")) throw new Error(`the last answer was replaced: ${await verdict()}`);
    }
  });
}

async function main() {
  const caps = { capabilities: { alwaysMatch: { "tauri:options": { application: app, args: [model] } } } };
  sid = (await wd("POST", "/session", caps)).sessionId;
  const base = model.split(/[\\/]/).pop();
  try {
    if (suite === "stop") {
      await stopSuite();
      return;
    }
    if (suite === "temporal") {
      await temporalSuite();
      return;
    }
    await scenario("the model given at start (ALLOY_GUI_OPEN) is opened and analyzed", async () => {
      await waitFor("the file label", async () => (await text((await findAll("#file"))[0])).endsWith(base));
      await waitFor("the commands", async () => (await findAll("#commands li .cmd-label")).length === 2);
      const labels = await Promise.all((await findAll("#commands .cmd-label")).map(text));
      if (labels.join(",") !== "solvePuzzle,NoQuantumObjects") throw new Error(`commands ${labels}`);
    });

    await scenario("the outline comes from the ported language server", async () => {
      const names = await waitFor("outline entries", async () => {
        const n = await Promise.all((await findAll("#outline .sym-name")).map(text));
        return n.length >= 10 ? n : null;
      });
      for (const want of ["solvePuzzle", "Object", "Fox", "crossRiver", "State.near"]) {
        if (!names.includes(want)) throw new Error(`outline lacks ${want}: ${names.join(" ")}`);
      }
    });

    await scenario("run: instance found, graph drawn", async () => {
      await click((await findAll("#commands li button"))[0]);
      const v = await waitFor("the verdict", async () => {
        const els = await findAll(".verdict");
        return els.length ? await text(els[0]) : null;
      }, 120000);
      if (!v.includes("Instance found. Predicate is consistent, as expected.")) throw new Error(`verdict ${v}`);
      const labels = await waitFor("graph labels", async () => {
        const n = await js("return document.querySelectorAll('.graph-canvas svg text').length");
        return n > 5 ? n : null;
      });
      if (labels < 10) throw new Error(`only ${labels} graph labels`);
    });

    await scenario("Next shows another instance (Java's A4Solution.next)", async () => {
      await click((await findAll(".next-button"))[0]);
      const v = await waitFor("the second instance", async () => {
        const els = await findAll(".verdict");
        const t = els.length ? await text(els[0]) : "";
        return t.includes("instance 2") ? t : null;
      }, 120000);
      if (!v.startsWith("solvePuzzle: Instance found.")) throw new Error(`verdict ${v}`);
      await waitFor("its graph", async () => (await js("return document.querySelectorAll('.graph-canvas svg text').length")) > 5);
    });

    await scenario("check: no counterexample", async () => {
      await click((await findAll("#commands li button"))[1]);
      await waitFor("the check verdict", async () => {
        const els = await findAll(".verdict");
        return els.length && (await text(els[0])).includes("No counterexample found. Assertion may be valid, as expected.");
      }, 120000);
    });

    await scenario("hover shows the declaration (language server)", async () => {
      const at = await js(COORDS, "eats = Fox->Chicken", "Fox");
      if (!at) throw new Error("token not found");
      await pointerTo(at.x, at.y);
      const t = await waitFor("the hover tooltip", async () => {
        const els = await findAll(".lsp-hover");
        return els.length ? await text(els[0]) : null;
      }, 15000);
      if (t.trim() !== "one sig Fox") throw new Error(`hover '${t}'`);
      await pointerTo(5, 5);
    });

    await scenario("F12 goes to the declaration", async () => {
      const at = await js(COORDS, "eats = Fox->Chicken", "Chicken");
      await pointerTo(at.x, at.y, true);
      await keys(""); // F12
      await waitFor("the declaration line", async () => {
        const els = await findAll(".cm-activeLine");
        return els.length && (await text(els[0])).startsWith("one sig Farmer, Fox, Chicken, Grain extends Object");
      }, 15000);
    });

    await scenario("a syntax error is underlined with Java's message, and disappears when fixed", async () => {
      const at = await js(COORDS, "fact eating", "eating");
      await pointerTo(at.x, at.y, true);
      await keys(""); // End
      await keys(" sig {"); // breaks the fact body
      await waitFor("an error mark", async () => (await findAll(".cm-lintRange-error")).length > 0, 20000);
      const status = await text((await findAll("#status"))[0]);
      if (!status.startsWith("syntax error")) throw new Error(`status ${status}`);
      for (let i = 0; i < 6; i++) await keys(""); // Backspace x6
      await waitFor("the mark to go away", async () => (await findAll(".cm-lintRange-error")).length === 0, 20000);
    });
  } finally {
    try {
      await wd("DELETE", `/session/${sid}`);
    } catch {
      /* the driver may already be gone */
    }
  }
}

main().then(
  () => {
    const failed = results.filter((r) => !r[1]).length;
    console.log(`E2E ${failed || results.length === 0 ? "FAIL" : "OK"}: ${results.length - failed}/${results.length} scenarios (${suite})`);
    process.exit(failed || results.length === 0 ? 1 : 0);
  },
  (e) => {
    console.error("E2E ERROR:", e.message);
    process.exit(1);
  },
);
