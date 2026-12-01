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
