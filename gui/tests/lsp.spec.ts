// Editor features driven by the language server (src/lsp.ts), against the mock server in src/testing/mockBackend.ts.
// What the real server answers is judged by harness/check_lsp.py; these tests pin down what the editor does with it.
import { expect, test, type Page } from "@playwright/test";

type Script = Record<string, unknown>;

const BOOK = `module addressBook
sig Name, Addr {}
sig Book { addr: Name -> lone Addr }
pred show [b: Book] { #b.addr > 1 }
run show for 3 expect 1
check noDup for 3
`;

async function openBook(page: Page, extra: Script = {}) {
  const script = { files: { "C:/m/book.als": BOOK }, pickOpen: ["C:/m/book.als"], ...extra };
  await page.addInitScript((s) => ((window as unknown as { __alloyMockScript: Script }).__alloyMockScript = s), script);
  await page.goto("/?mock");
  await expect(page.locator("#status")).toContainText("open an .als file");
  await page.click("#open");
  await expect(page.locator("#commands li")).toHaveCount(2);
}

/** Offset of the n-th whole-word occurrence of `word` in the editor text (`addressBook` is not `Book`). */
async function offsetOf(page: Page, word: string, nth = 0): Promise<number> {
  return page.evaluate(
    ([w, n]) => {
      const text: string = (window as any).__alloyEditor.state.doc.toString();
      const hits = [...text.matchAll(new RegExp(`\\b${w}\\b`, "g"))];
      if (hits.length <= (n as number)) throw new Error(`no occurrence #${n} of ${w}`);
      return hits[n as number].index!;
    },
    [word, nth] as const,
  );
}

async function putCursor(page: Page, offset: number) {
  await page.evaluate((o) => {
    const view = (window as any).__alloyEditor;
    view.dispatch({ selection: { anchor: o } });
    view.focus();
  }, offset);
}

async function coords(page: Page, offset: number) {
  return page.evaluate((o) => {
    const r = (window as any).__alloyEditor.coordsAtPos(o);
    return { x: (r.left + r.right) / 2 + 2, y: (r.top + r.bottom) / 2 };
  }, offset);
}

async function activeLineText(page: Page) {
  return page.evaluate(() => {
    const view = (window as any).__alloyEditor;
    return view.state.doc.lineAt(view.state.selection.main.head).text as string;
  });
}

async function selectedText(page: Page) {
  return page.evaluate(() => {
    const view = (window as any).__alloyEditor;
    const s = view.state.selection.main;
    return view.state.sliceDoc(s.from, s.to) as string;
  });
}

test("the outline lists the declarations and jumps to one", async ({ page }) => {
  await openBook(page);
  const items = page.locator("#outline li");
  await expect(items.locator(".sym-name")).toHaveText(["show", "noDup", "Name", "Addr", "Book", "show"]);
  await expect(items.locator(".sym-kind")).toHaveText(["command", "command", "sig", "sig", "sig", "pred"]);
  await items.locator(".sym-name", { hasText: /^Book$/ }).click();
  expect(await activeLineText(page)).toBe("sig Book { addr: Name -> lone Addr }");
  expect(await selectedText(page)).toBe("Book");
});

test("diagnostics mark the error in the text and disappear when it is fixed", async ({ page }) => {
  await openBook(page);
  await expect(page.locator(".cm-lintRange-error")).toHaveCount(0);
  await putCursor(page, BOOK.length);
  await page.keyboard.type("SYNTAX_ERROR");
  await expect(page.locator(".cm-lintRange-error")).toHaveCount(1);
  await expect(page.locator(".cm-lintRange-error")).toHaveText("SYNTAX_ERROR");
  await expect(page.locator("#outline li")).toHaveCount(0); // the model does not parse: no outline
  for (let i = 0; i < "SYNTAX_ERROR".length; i++) await page.keyboard.press("Backspace");
  await expect(page.locator(".cm-lintRange-error")).toHaveCount(0);
  await expect(page.locator("#outline li")).toHaveCount(6);
});

test("hovering a name shows its declaration", async ({ page }) => {
  await openBook(page);
  const at = await coords(page, (await offsetOf(page, "Book", 1)) + 1); // `b: Book` in the pred
  await page.mouse.move(at.x, at.y);
  await expect(page.locator(".lsp-hover")).toHaveText("sig Book");
});

test("F12 and Ctrl+click go to the declaration", async ({ page }) => {
  await openBook(page);
  await putCursor(page, (await offsetOf(page, "Book", 1)) + 2);
  await page.keyboard.press("F12");
  await expect.poll(() => activeLineText(page)).toBe("sig Book { addr: Name -> lone Addr }");
  expect(await selectedText(page)).toBe("Book");

  await putCursor(page, 0);
  const at = await coords(page, (await offsetOf(page, "Name", 1)) + 1); // `addr: Name` in sig Book
  await page.keyboard.down("Control");
  await page.mouse.click(at.x, at.y);
  await page.keyboard.up("Control");
  await expect.poll(() => selectedText(page)).toBe("Name");
  expect(await activeLineText(page)).toBe("sig Name, Addr {}");
});

test("F2 renames in this file, and in other files of the folder after confirmation", async ({ page }) => {
  await openBook(page, { files: { "C:/m/book.als": BOOK, "C:/m/other.als": "open book\nfact { some Book }\n", "C:/x/far.als": "sig Book {}\n" } });
  await putCursor(page, (await offsetOf(page, "Book", 1)) + 1);
  await page.keyboard.press("F2");
  const input = page.locator(".rename-input");
  await expect(input).toHaveValue("Book");
  await input.fill("Library");
  await input.press("Enter");
  await expect(page.locator("#status")).toHaveText("renamed to Library (3 edit(s))");
  const text = await page.evaluate(() => (window as any).__alloyEditor.state.doc.toString());
  expect(text).toContain("sig Library { addr");
  expect(text).toContain("pred show [b: Library]");
  expect(text).not.toMatch(/\bBook\b/);
  const confirm = await page.evaluate(() => (window as any).__alloyMock.calls.filter((c: any) => c.name === "confirm"));
  expect(confirm[0].args[0]).toContain("1 other file");
  const files = await page.evaluate(() => (window as any).__alloyMock.files);
  expect(files["C:/m/other.als"]).toBe("open book\nfact { some Library }\n");
  expect(files["C:/x/far.als"]).toBe("sig Book {}\n"); // another folder: not part of the workspace
});

test("Escape cancels a rename; renaming a non-name shows the server's message", async ({ page }) => {
  await openBook(page);
  await putCursor(page, (await offsetOf(page, "Book", 1)) + 1);
  await page.keyboard.press("F2");
  await page.locator(".rename-input").press("Escape");
  await expect(page.locator(".rename-input")).toHaveCount(0);
  await putCursor(page, (await offsetOf(page, "module")) + 2);
  await page.keyboard.press("F2");
  await page.locator(".rename-input").fill("x");
  await page.locator(".rename-input").press("Enter");
  await expect(page.locator("#status")).toHaveText("Cannot rename symbol while there are errors. Fix the errors first.");
  await expect(page.locator("#status")).toHaveClass(/error/);
});

test("the editor works without a language server", async ({ page }) => {
  await openBook(page, { noLsp: true });
  await expect(page.locator("#status")).toHaveText("2 command(s)");
  await expect(page.locator("#outline li")).toHaveCount(0);
  await putCursor(page, (await offsetOf(page, "Book", 1)) + 2);
  await page.keyboard.press("F12");
  await page.keyboard.type("X");
  const text = await page.evaluate(() => (window as any).__alloyEditor.state.doc.toString());
  expect(text).toContain("b: BoXok");
});
