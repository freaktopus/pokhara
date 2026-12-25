import { defineConfig, devices } from '@playwright/test';

// Screenshots and checks run against the production build at 720p, the Low tier target.
export default defineConfig({
  testDir: 'tests/screenshots',
  outputDir: 'tests/screenshots/__output__/results',
  fullyParallel: true,
  workers: 3, // each test renders the satellite map in software; more at once only slows them all
  retries: process.env.CI ? 1 : 0,
  expect: { timeout: 30_000 }, // software WebGL is slow when tests run side by side
  use: {
    baseURL: 'http://localhost:4180',
    ...devices['Desktop Chrome'],
    viewport: { width: 1280, height: 720 },
    // Software WebGL, so machines without a GPU still render the 3D map; POKHARA_GPU=<path to Chrome> uses the real card.
    launchOptions: process.env.POKHARA_GPU ? { executablePath: process.env.POKHARA_GPU, args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist'] } : { args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader'] },
  },
  webServer: {
    command: 'npm run build && npx vite preview --port 4180 --strictPort',
    url: 'http://localhost:4180',
    reuseExistingServer: !process.env.CI,
    timeout: 180_000,
  },
});
