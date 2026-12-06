import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: './tests',
  globalTeardown: process.env.SIGHASHLAB_BROWSER_COVERAGE ? './tests/coverage-report.mjs' : undefined,
  use: {
    baseURL: 'http://127.0.0.1:4173',
    channel: process.env.SIGHASHLAB_BROWSER_CHANNEL || undefined,
    trace: 'retain-on-failure',
  },
  webServer: {
    command: 'cargo run --locked -- --serve',
    cwd: '..',
    url: 'http://127.0.0.1:4173/',
    reuseExistingServer: !process.env.CI,
    timeout: 180_000,
  },
});
