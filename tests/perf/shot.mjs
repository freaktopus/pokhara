// Opens Saptara's Pokhara in Chromium on this machine's real GPU and saves frames: start, a ride, the car (C),
// the plane (P), with frame rates. Needs a preview server (`npx vite preview`).
// Usage: node tests/perf/shot.mjs <out-prefix> gpu [port]   (default port 4173; without `gpu`, software WebGL)
import { existsSync } from 'node:fs';
import { chromium } from '@playwright/test';
const out = process.argv[2] ?? 'shot';
const gpu = process.argv[3] === 'gpu';
const port = process.argv[4] ?? '4173';
// Offline: a world server running on 7810 is kept out, or the page waits at sign-in.
const offline = '--host-resolver-rules=MAP localhost:7810 127.0.0.1:1';
const args = gpu ? ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--disable-gpu-vsync', '--disable-frame-rate-limit'] : ['--use-angle=swiftshader', '--enable-unsafe-swiftshader'];
// The system Chrome when there is one (Playwright's own Chromium may not be installed), else Playwright's.
const chrome = [process.env.CHROME, '/usr/bin/google-chrome-stable', '/opt/google/chrome/chrome'].find((p) => p && existsSync(p));
const browser = await chromium.launch({ args: [offline, ...args], ...(chrome ? { executablePath: chrome } : gpu ? { channel: 'chromium' } : {}) });
const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
page.on('console', (m) => (m.type() === 'error' || m.text().includes('city:')) && console.log('console:', m.text().slice(0, 300)));
page.on('pageerror', (e) => console.log('pageerror:', String(e).slice(0, 300)));
await page.goto(`http://localhost:${port}/`);
await page.waitForFunction(() => window.__saptara?.landing && !document.querySelector('.landing.is-loading'), null, { timeout: 120_000 });
const t0 = Date.now();
await page.locator('.enter-play').dispatchEvent('click'); // straight to Lakeside
await page.waitForFunction(() => window.__saptaraGame, null, { timeout: 300_000 });
console.log('game up after', Date.now() - t0, 'ms');
await page.waitForTimeout(8000);
const shot = (name) => page.screenshot({ path: `${out}-${name}.png`, timeout: 180_000 });
const fps = () => page.evaluate(() => new Promise((r) => { let n = 0; const t = performance.now(); const f = () => { n++; if (performance.now() - t < 3000) requestAnimationFrame(f); else r(n / 3); }; requestAnimationFrame(f); }));
await shot('start');
console.log('fps standing', await fps());
await page.locator('#saptara-game').focus();
await page.keyboard.down('KeyW');
await page.waitForTimeout(6000);
await page.keyboard.up('KeyW');
await page.waitForTimeout(2000);
await shot('ride');
console.log('fps riding', await fps());
await page.keyboard.press('KeyC');
await page.waitForTimeout(2500);
await shot('car');
await page.keyboard.press('KeyP');
await page.waitForTimeout(5000);
await shot('plane');
console.log('state', JSON.stringify(await page.evaluate(() => window.__saptaraGame.state())));
await browser.close();
