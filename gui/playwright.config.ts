import { defineConfig } from "@playwright/test";

// UI tests run the web UI in the dev server against the scripted mock backend (`/?mock`), in the Edge that
// ships with Windows (`channel: "msedge"`: no browser download). The app's real backend is covered by smoke.ps1.
export default defineConfig({
  testDir: "tests",
  fullyParallel: true,
  reporter: "list",
  timeout: 30_000,
  use: { channel: "msedge", baseURL: "http://localhost:1421", headless: true },
  webServer: {
    command: "npx vite --port 1421 --strictPort",
    url: "http://localhost:1421",
    reuseExistingServer: false,
    timeout: 60_000,
  },
});
