import { defineConfig, devices } from "@playwright/test";

// Smoke tests against the built page (`npm run build` first): vite preview serves dist/.
export default defineConfig({
  testDir: "tests",
  timeout: 30_000,
  use: { baseURL: "http://localhost:4173" },
  webServer: { command: "npm run preview -- --strictPort", url: "http://localhost:4173", reuseExistingServer: !process.env.CI },
  projects: [
    { name: "desktop", use: { ...devices["Desktop Chrome"] } },
    { name: "phone", use: { ...devices["Pixel 7"] } },
  ],
});
