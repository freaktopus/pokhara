// The open world from the page to anywhere, on this machine's GPU: Play, then clicks on the full map (a street, the lake,
// a hill without roads), "Go there now", and a drive; with each jump's distance from the click and the frame times.
// Needs a preview server. Usage: node tests/perf/free.mjs <out-prefix> [port or URL]
import assert from 'node:assert/strict';
import { existsSync } from 'node:fs';
import { chromium } from '@playwright/test';
const [out = 'free', at = '4173'] = process.argv.slice(2);
const executablePath = [process.env.CHROME, '/usr/bin/google-chrome-stable', '/opt/google/chrome/chrome'].find((p) => p && existsSync(p));
const browser = await chromium.launch({ ...(executablePath ? { executablePath } : { channel: 'chromium' }), args: ['--host-resolver-rules=MAP localhost:7810 127.0.0.1:1', '--use-angle=gl-egl', '--ignore-gpu-blocklist'] });
const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
const errors = [];
page.on('pageerror', (e) => errors.push(String(e)));
page.on('console', (m) => (/panicked/.test(m.text()) || (m.type() === 'error' && !/WebSocket|7810/.test(m.text() + m.location().url))) && errors.push(m.text().slice(0, 300)));
const shot = (name) => page.screenshot({ path: `${out}-${name}.png` });
const state = () => page.evaluate(() => window.__saptaraGame.state());
const frames = (ms) => page.evaluate((ms) => new Promise((done) => {
  const t = [], t0 = performance.now();
  const f = (now) => (t.push(now), performance.now() - t0 < ms ? requestAnimationFrame(f) : done(t));
  requestAnimationFrame(f);
}).then((t) => {
  const d = t.slice(1).map((x, k) => x - t[k]).sort((a, b) => a - b);
  return { fps: Math.round((d.length * 1000) / (t.at(-1) - t[0])), p99ms: Math.round(d[Math.floor(d.length * 0.99)]), worstMs: Math.round(d.at(-1)) };
}), ms);
process.on('uncaughtException', async (e) => {
  console.log(String(e).split('\n')[0], errors);
  await shot('failed').catch(() => {});
  process.exit(1);
});
page.setDefaultTimeout(10_000);
await page.addInitScript(() => addEventListener('webglcontextlost', (e) => console.error('context lost', e.target.id || e.target.className), true));
const t0 = Date.now();
await page.goto(`${at.includes('://') ? at : `http://localhost:${at}/`}${process.env.SHOW === '0' ? '' : '?show'}`);
await page.waitForTimeout(1200);
await shot('page');
await page.locator('.enter-play:not([disabled])').click({ timeout: 90_000 });
console.log('Play could be pressed after', Date.now() - t0, 'ms');
await page.waitForTimeout(1500);
await shot('descent');
await page.waitForFunction(() => window.__saptaraGame?.state()[1] > 0 && !document.documentElement.classList.contains('is-arriving'), null, { timeout: 60_000 });
await page.waitForTimeout(1200);
assert.equal(await page.locator('.story').count(), 0);
await shot('start');
console.log('standing', await frames(3000));
const canvas = page.locator('.map-chart canvas');
// [name, where on the map (shares of its width and height), the vehicle expected there]
for (const [name, u, v, ride] of [['street', 0.5, 0.5, 0], ['lake', 0.3, 0.38, 4], ['hill', 0.06, 0.2, 3]]) {
  await page.keyboard.press('KeyM');
  await page.waitForTimeout(500);
  // The street is right under the rider; for the others, the whole ground.
  await page.locator('.is-home').click();
  if (name !== 'street') for (let k = 0; k < 9; k++) await page.locator('.is-out').click();
  await page.waitForTimeout(500);
  const box = await canvas.boundingBox();
  await page.mouse.click(box.x + box.width * u, box.y + box.height * v);
  await page.waitForTimeout(250);
  await shot(`map-${name}`);
  const t = Date.now();
  await page.locator('.areas-go').click();
  await page.waitForFunction(() => document.querySelector('.game-map').hidden && !document.querySelector('.areas-fade.is-dark'), null, { timeout: 15_000 });
  const st = await state();
  console.log(name, 'there in', Date.now() - t, 'ms; vehicle', st[5], 'at', st.slice(0, 3).map(Math.round));
  if (ride !== st[5]) errors.push(`${name}: vehicle ${st[5]}, not ${ride}`);
  await page.keyboard.down('KeyW');
  console.log(name, 'moving', await frames(3000));
  await page.keyboard.up('KeyW');
  const now = await state();
  const gone = Math.hypot(now[0] - st[0], now[2] - st[2]);
  if (gone < 2) errors.push(`${name}: only ${gone.toFixed(1)} m on W`);
  await shot(name);
}
await browser.close();
console.log(errors.length ? errors : 'no errors');
process.exit(errors.length ? 1 : 0);
