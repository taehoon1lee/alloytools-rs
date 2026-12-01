// Playwright globalSetup: the dev server pre-bundles dependencies on the first request, which on a fresh
// `npm ci` takes longer than a test's timeout. Load the page once (generous timeout) before the parallel tests.
import { chromium, type FullConfig } from "@playwright/test";

export default async function warmup(config: FullConfig): Promise<void> {
  const baseURL = config.projects[0]?.use.baseURL ?? "http://localhost:1421";
  const browser = await chromium.launch({ channel: "msedge" });
  try {
    const page = await browser.newPage();
    await page.goto(`${baseURL}/?mock`, { timeout: 180_000 });
    await page.locator("#status").filter({ hasText: "open an .als file" }).waitFor({ timeout: 180_000 });
  } finally {
    await browser.close();
  }
}
