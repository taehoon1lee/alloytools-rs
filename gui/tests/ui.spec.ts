// UI scenarios against the scripted mock backend (src/testing/mockBackend.ts). What the analyzer answers is
// tested elsewhere (harness/check.py, check_viz.py, smoke.ps1); these tests pin down what the UI does with it.
import { expect, test, type Page } from "@playwright/test";

type Script = Record<string, unknown>;

const BOOK = `module addressBook
sig Name, Addr {}
sig Book { addr: Name -> lone Addr }
pred show [b: Book] { #b.addr > 1 }
run show for 3 expect 1
check noDup for 3
run trace for 3
`;

async function boot(page: Page, script: Script) {
  await page.addInitScript((s) => ((window as unknown as { __alloyMockScript: Script }).__alloyMockScript = s), script);
  await page.goto("/?mock");
  await expect(page.locator("#status")).toContainText("open an .als file");
}

async function calls(page: Page, name: string) {
  return page.evaluate((n) => (window as any).__alloyMock.calls.filter((c: { name: string }) => c.name === n), name);
}

async function openBook(page: Page, extra: Script = {}) {
  await boot(page, { files: { "C:/m/book.als": BOOK }, pickOpen: ["C:/m/book.als"], ...extra });
  await page.click("#open");
  await expect(page.locator("#file")).toHaveText("C:/m/book.als");
  await expect(page.locator("#commands li")).toHaveCount(3);
}

function executeButton(page: Page, label: string) {
  return page.locator("#commands li", { has: page.locator(".cmd-label", { hasText: new RegExp(`^${label.replace("$", "\\$")}$`) }) }).locator("button");
}

test("a model named on the command line is opened at start", async ({ page }) => {
  const script = { files: { "C:/m/book.als": BOOK }, startupFile: "C:/m/book.als" };
  await page.addInitScript((s) => ((window as unknown as { __alloyMockScript: Script }).__alloyMockScript = s), script);
  await page.goto("/?mock");
  await expect(page.locator("#file")).toHaveText("C:/m/book.als");
  await expect(page.locator("#commands li")).toHaveCount(3);
  await expect(page.locator(".cm-content")).toContainText("sig Book");
});

test("opening a model shows its text and commands", async ({ page }) => {
  await openBook(page);
  await expect(page.locator(".cm-content")).toContainText("sig Book");
  await expect(page.locator("#commands .cmd-label")).toHaveText(["show", "noDup", "trace"]);
  await expect(page.locator("#commands .cmd-scope").first()).toHaveText("Run show for 3");
  await expect(page.locator("#status")).toHaveText("3 command(s)");
});

test("run, check and expect produce Java's verdict sentences and the instance text", async ({ page }) => {
  await openBook(page);
  await executeButton(page, "show").click();
  await expect(page.locator(".verdict")).toHaveText(/^show: Instance found\. Predicate is consistent, as expected\. \(translate 1 ms, solve 2 ms\)$/);
  await expect(page.locator("pre.instance")).toHaveText("this/Book = {Book$0}\nthis/Book.addr = {Book$0->Name$0->Addr$0}\n$show_b = {Book$0}");
  await executeButton(page, "noDup").click();
  await expect(page.locator(".verdict")).toHaveText(/^noDup: No counterexample found\. Assertion may be valid\./);
  await expect(page.locator("pre.instance")).toHaveCount(0);
});

test("a trace gets a state selector that marks the loop state", async ({ page }) => {
  await openBook(page);
  await executeButton(page, "trace").click();
  const states = page.locator(".states button");
  await expect(states).toHaveText(["0", "1 (loop)", "2"]);
  await expect(page.locator("pre.instance")).toContainText("Tick$0");
  await states.nth(2).click();
  await expect(page.locator("pre.instance")).toContainText("Tick$2");
  await expect(states.nth(2)).toHaveClass(/on/);
});

test("a syntax error replaces the command list and is reported with its position", async ({ page }) => {
  await openBook(page);
  await page.locator(".cm-content").click();
  await page.keyboard.press("Control+End");
  await page.keyboard.type("\nSYNTAX_ERROR here");
  await expect(page.locator("#commands li.error")).toContainText("syntax error (line 9, column 1)");
  await expect(page.locator("#status")).toHaveClass(/error/);
  await expect(page.locator("#commands button")).toHaveCount(0);
});

test("Execute after an edit runs the command that was clicked, on the edited text", async ({ page }) => {
  await openBook(page);
  await page.locator(".cm-content").click();
  await page.keyboard.press("Control+Home");
  await page.keyboard.type("run first for 2\n"); // shifts `show` from index 0 to 1 before the debounce fires
  await executeButton(page, "show").click();
  await expect(page.locator(".verdict")).toHaveText(/^show: Instance found/);
  const ex = await calls(page, "execute");
  expect(ex).toHaveLength(1);
  expect(ex[0].args[2]).toBe(1);
  expect(String(ex[0].args[1]).startsWith("run first for 2\n")).toBe(true);
});

test("an execution error is shown as an error, not a verdict", async ({ page }) => {
  await boot(page, { files: { "C:/m/b.als": "run boom for 3\n" }, pickOpen: ["C:/m/b.als"] });
  await page.click("#open");
  await executeButton(page, "boom").click();
  await expect(page.locator(".verdict.error")).toContainText("the solver ran out of memory");
  await expect(page.locator("#status")).toHaveText("execution failed");
});

test("an analyzer failure is reported and clears the stale command list", async ({ page }) => {
  await openBook(page, { failAnalyzeOn: "CRASHME" });
  await page.locator(".cm-content").click();
  await page.keyboard.press("Control+End");
  await page.keyboard.type("CRASHME");
  await expect(page.locator("#status")).toContainText("analysis failed: the analyzer crashed: mock");
  await expect(page.locator("#commands li")).toHaveCount(0);
});

test("unsaved changes are protected on Open and on closing the window", async ({ page }) => {
  await openBook(page, { confirm: [false, false, true], files: { "C:/m/book.als": BOOK, "C:/m/other.als": "run x\n" }, pickOpen: ["C:/m/book.als", "C:/m/other.als"] });
  await page.locator(".cm-content").click();
  await page.keyboard.type("// edited\n");
  await expect(page.locator("#file")).toHaveText("C:/m/book.als *");
  await page.click("#open"); // confirm -> false: nothing happens
  await expect(page.locator("#file")).toHaveText("C:/m/book.als *");
  expect(await calls(page, "pickOpen")).toHaveLength(1); // only the initial open in openBook
  const allowed = await page.evaluate(async () => [await (window as any).__alloyMock.closeHandler(), await (window as any).__alloyMock.closeHandler()]);
  expect(allowed).toEqual([false, true]); // confirm answers false, then true
});

test("Save writes the editor text and clears the dirty marker; Ctrl+S saves too", async ({ page }) => {
  await openBook(page);
  await page.locator(".cm-content").click();
  await page.keyboard.press("Control+End");
  await page.keyboard.type("run extra for 1\n");
  await page.keyboard.press("Control+s");
  await expect(page.locator("#file")).toHaveText("C:/m/book.als");
  const w = await calls(page, "writeText");
  expect(w).toHaveLength(1);
  expect(String(w[0].args[1]).endsWith("run extra for 1\n")).toBe(true);
  await expect(page.locator("#commands li")).toHaveCount(4);
});

test("Next shows other instances until there are no more", async ({ page }) => {
  await openBook(page);
  await executeButton(page, "show").click();
  await expect(page.locator(".verdict")).toHaveText(/^show: Instance found\. Predicate is consistent, as expected\. \(/);
  await page.click(".next-button");
  await expect(page.locator(".verdict")).toHaveText(/— instance 2 \(/);
  await page.locator(".tabs button", { hasText: "Text" }).click();
  await expect(page.locator("pre.instance")).toContainText("Book$0->Name$1->Addr$1");
  await page.click(".next-button");
  await expect(page.locator(".verdict")).toHaveText(/— instance 3 \(/);
  await page.click(".next-button");
  await expect(page.locator(".next-note")).toContainText("There are no more satisfying instances.");
  await expect(page.locator(".next-button")).toBeDisabled();
  await expect(page.locator("#status")).toHaveText("no more instances");
  await expect(page.locator(".verdict")).toHaveText(/— instance 3 \(/); // the last instance stays on screen
});

test("checks without counterexample have no Next; traces have Java's temporal buttons instead", async ({ page }) => {
  await openBook(page);
  await executeButton(page, "noDup").click();
  await expect(page.locator(".verdict")).toHaveText(/^noDup: No counterexample found/);
  await expect(page.locator(".next-button")).toHaveCount(0);
  await executeButton(page, "trace").click();
  await expect(page.locator(".states button")).toHaveCount(3);
  await expect(page.locator(".next-button:not(.temporal-next)")).toHaveCount(0);
  await expect(page.locator(".temporal-next")).toHaveText(["New Config", "New Trace", "New Init", "New Fork"]);
});

test("New Fork changes the state after the shown one; New Trace is off after a fork, like Java's VizGUI", async ({ page }) => {
  await openBook(page);
  await executeButton(page, "trace").click();
  await expect(page.locator(".temporal-next")).toHaveCount(4);
  await expect(page.locator(".temporal-next:disabled")).toHaveCount(0);
  await page.locator(".states button").nth(1).click(); // state 1 shown: New Fork changes state 2
  await page.locator(".temporal-next", { hasText: "New Fork" }).click();
  await expect(page.locator(".verdict")).toHaveText(/— instance 2 \(/);
  const fork = await calls(page, "nextTemporal");
  expect(fork.map((c: { args: unknown[] }) => c.args.slice(1))).toEqual([["fork", 2]]);
  await expect(page.locator(".temporal-next", { hasText: "New Trace" })).toBeDisabled();
  await expect(page.locator(".temporal-next", { hasText: "New Config" })).toBeEnabled();
  await page.locator(".temporal-next", { hasText: "New Config" }).click();
  await expect(page.locator(".verdict")).toHaveText(/— instance 3 \(/);
  await expect(page.locator(".temporal-next", { hasText: "New Trace" })).toBeEnabled();
  // no more: the note, the last answer stays, the buttons stay usable (VizGUI keeps its display)
  await page.locator(".temporal-next", { hasText: "New Init" }).click();
  await expect(page.locator(".next-note")).toContainText("There are no more satisfying instances.");
  await expect(page.locator(".verdict")).toHaveText(/— instance 3 \(/);
  await expect(page.locator(".temporal-next", { hasText: "New Config" })).toBeEnabled();
  expect((await calls(page, "nextTemporal")).map((c: { args: unknown[] }) => c.args[1])).toEqual(["fork", "config", "init"]);
});

test("Stop ends a long execution; the button shows only while a command runs", async ({ page }) => {
  await openBook(page, { executeDelays: [30000, 0] });
  await expect(page.locator("#stop")).toBeHidden();
  await executeButton(page, "show").click();
  await expect(page.locator("#status")).toContainText("Executing show");
  await expect(page.locator("#stop")).toBeVisible();
  await page.click("#stop");
  await expect(page.locator(".verdict")).toHaveText("show: Solving stopped.");
  await expect(page.locator("#status")).toHaveText("stopped");
  await expect(page.locator("#stop")).toBeHidden();
  expect((await calls(page, "stopExecution")).length).toBe(1);
  // the next run is not affected
  await executeButton(page, "show").click();
  await expect(page.locator(".verdict")).toHaveText(/^show: Instance found\./);
});

test("a result that arrives after another file was opened is dropped", async ({ page }) => {
  await openBook(page, { executeDelays: [1500], files: { "C:/m/book.als": BOOK, "C:/m/two.als": "run two for 2\n" }, pickOpen: ["C:/m/book.als", "C:/m/two.als"] });
  await executeButton(page, "show").click();
  await expect(page.locator("#status")).toContainText("Executing show");
  await page.click("#open");
  await expect(page.locator("#file")).toHaveText("C:/m/two.als");
  await page.waitForTimeout(2000);
  await expect(page.locator(".verdict")).toHaveCount(0);
  await expect(page.locator("#commands .cmd-label")).toHaveText(["two"]);
});

// ---------------------------------------------------------------- graph view (G5.2b)

test("the webview's font measurements are sent to the backend at start", async ({ page }) => {
  await boot(page, {});
  const m = await calls(page, "setTextMetrics");
  expect(m).toHaveLength(1);
  expect(m[0].args[0]).toBeGreaterThan(300); // characters measured
});

test("an instance opens on the Graph tab, drawn from the backend's paint ops", async ({ page }) => {
  await openBook(page);
  await executeButton(page, "show").click();
  await expect(page.locator(".tabs button.on")).toHaveText("Graph");
  await expect(page.locator(".graph-canvas svg text")).toHaveText(["Book0", "Name0", "Addr0", "run 1 state 0 theme default project -"]);
  await expect(page.locator(".graph-canvas svg path")).toHaveCount(3);
  await page.locator(".tabs button", { hasText: "Text" }).click();
  await expect(page.locator("pre.instance")).toBeVisible();
  await expect(page.locator(".graph")).toBeHidden();
  await page.locator(".tabs button", { hasText: "Graph" }).click();
  await expect(page.locator(".graph")).toBeVisible();
});

test("theme, theme file and projection choices reach the visualizer and persist across runs", async ({ page }) => {
  await openBook(page, { pickTheme: ["C:/m/hotel.thm"] });
  await executeButton(page, "show").click();
  const caption = page.locator(".graph-canvas svg text").last();
  await page.locator(".viz-controls select").selectOption("magic");
  await expect(caption).toHaveText("run 1 state 0 theme magic project -");
  await page.locator(".viz-controls label", { hasText: "Book" }).locator("input").check();
  await expect(caption).toHaveText("run 1 state 0 theme magic project Book");
  await expect(page.locator(".graph-canvas svg text")).toHaveText(["Name0", "Addr0", "run 1 state 0 theme magic project Book"]);
  await page.locator(".viz-controls select").selectOption("file");
  await expect(caption).toHaveText("run 1 state 0 theme thm:C:/m/hotel.thm project Book");
  await expect(page.locator(".viz-controls select")).toHaveValue("thm:C:/m/hotel.thm");
  await executeButton(page, "show").click(); // a new run keeps the settings
  await expect(caption).toHaveText("run 1 state 0 theme thm:C:/m/hotel.thm project Book");
});

test("choosing a trace state redraws the graph for that state", async ({ page }) => {
  await openBook(page);
  await executeButton(page, "trace").click();
  const caption = page.locator(".graph-canvas svg text").last();
  await expect(caption).toHaveText("run 3 state 0 theme default project -");
  await page.locator(".states button").nth(2).click();
  await expect(caption).toHaveText("run 3 state 2 theme default project -");
  const v = await calls(page, "visualize");
  expect(v.map((c: { args: unknown[] }) => c.args[1])).toEqual([0, 2]);
});

test("UNSAT results have no graph", async ({ page }) => {
  await openBook(page);
  await executeButton(page, "noDup").click();
  await expect(page.locator(".verdict")).toHaveText(/No counterexample found/);
  await expect(page.locator(".graph")).toHaveCount(0);
  expect(await calls(page, "visualize")).toHaveLength(0);
});
