// Boating on Phewa in Chromium on this machine's real GPU: the boats at the Barahi ghat stand, taking one (F),
// getting off again, paddling out toward Tal Barahi, turning north toward Machhapuchhre, with frame rates.
// Needs a preview server (`npx vite preview`).
// Usage: node tests/perf/boats.mjs <out-prefix> [port] [chrome path]   (default port 4173)
import { existsSync } from 'node:fs';
import assert from 'node:assert/strict';
import { chromium } from '@playwright/test';
const out = process.argv[2] ?? 'boats';
const port = process.argv[3] ?? '4173';
const executablePath = process.argv[4] ?? ['/usr/bin/google-chrome-stable', '/opt/google/chrome/chrome'].find(existsSync);
const args = ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--disable-gpu-vsync', '--disable-frame-rate-limit'];
const browser = await chromium.launch({ args, ...(executablePath ? { executablePath } : { channel: 'chromium' }) });
const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
// Exercise solo play even when a local world server is running. Never log in or write world data.
await page.addInitScript(() => {
  window.WebSocket = class extends WebSocket { constructor() { super(`ws://${location.host}/offline`); } };
});
// Tal Barahi's jetty, to steer for, as the engine logs it (boats.rs `build`).
let JETTY = null;
page.on('console', (m) => {
  if (m.type() === 'error' || /city:|boats:/.test(m.text())) console.log('console:', m.text().slice(0, 300));
  const at = /jetty \[\[([-\d.]+), ([-\d.]+)\]\]/.exec(m.text());
  if (at) JETTY = [Number(at[1]), Number(at[2])];
});
page.on('pageerror', (e) => console.log('pageerror:', String(e).slice(0, 300)));
await page.goto(`http://localhost:${port}/`);
await page.waitForFunction(() => window.__saptara?.landing && !document.querySelector('.landing.is-loading'), null, { timeout: 120_000 });
await page.locator('.enter-play').dispatchEvent('click'); // straight to Lakeside
await page.waitForFunction(() => window.__saptaraGame, null, { timeout: 300_000 });
await page.waitForFunction(() => window.__saptaraGame.state()[1] > 0, null, { timeout: 180_000 });
await page.waitForTimeout(2500);
const shot = (name) => page.screenshot({ path: `${out}-${name}.png`, timeout: 180_000 });
const fps = () => page.evaluate(async () => {
  let n = 0;
  const start = performance.now();
  while (performance.now() - start < 3000) {
    await new Promise(requestAnimationFrame);
    n++;
  }
  return Math.round(n * 1000 / (performance.now() - start));
});
const state = () => page.evaluate(() => window.__saptaraGame.state().map((v) => Math.round(v * 100) / 100));
// The engine module is the page's own instance: same URL, same module.
const engine = (fn, ...a) => page.evaluate(async ([fn, a]) => (await import(new URL('engine/saptara.js', document.baseURI).href))[fn](...a), [fn, a]);
const look = async (view, name) => {
  await engine('look', new Float32Array(view));
  await page.waitForTimeout(600);
  await shot(name);
  await engine('look', new Float32Array());
};
// With W held, turns with A or D until the bow points at `to`. Heading 0 is north (-z), growing to the left.
const steer = async (to) => {
  for (let k = 0; k < 60; k++) {
    const [px, , pz, , ph] = await state();
    const off = Math.atan2(-(to[0] - px), -(to[1] - pz)) - ph;
    const turn = Math.atan2(Math.sin(off), Math.cos(off));
    if (Math.abs(turn) < 0.08) return;
    await hold([turn > 0 ? 'KeyA' : 'KeyD'], 250);
  }
};
// With W held, steers for `to` until within a few metres of it, or `ms` runs out.
const paddleTo = async (to, ms) => {
  for (const until = Date.now() + ms; Date.now() < until; ) {
    const [px, , pz] = await state();
    if (Math.hypot(to[0] - px, to[1] - pz) < 7) return;
    await steer(to);
    await page.waitForTimeout(800);
  }
};
const hold = async (keys, ms) => {
  for (const k of keys) await page.keyboard.down(k);
  await page.waitForTimeout(ms);
  for (const k of keys) await page.keyboard.up(k);
};
await page.locator('#saptara-game').focus({ timeout: 180_000 });
console.log('start', await state());
await page.keyboard.press('KeyF'); // off the scooter
await page.waitForTimeout(800);
await engine('go_to_stand', 0);
await page.waitForTimeout(2500);
await shot('stand');
console.log('at the stand', JSON.stringify(await state()), 'fps', await fps());
assert.equal((await state())[5], 3);
const [sx, sy, sz] = await state();
await look([sx - 6, sy + 2, sz - 5, sx, sy + 1, sz], 'booth');
await page.keyboard.press('KeyF'); // take a boat
await page.waitForTimeout(2500);
await shot('boarded');
console.log('boarded', JSON.stringify(await state()));
const [x, y, z, , h, v] = await state();
assert.equal(v, 4);
await look([x - 9, y + 6, z + 14, x, y, z], 'rows');
await page.keyboard.press('KeyF'); // and get off again, still by the shore
await page.waitForTimeout(2500);
await shot('landed');
console.log('landed', JSON.stringify(await state()));
assert.equal((await state())[5], 3);
await page.keyboard.press('KeyF');
await page.waitForTimeout(500);
await page.keyboard.down('KeyW');
await page.waitForTimeout(5000);
await shot('paddling-off');
await page.waitForTimeout(8000);
assert.ok(JETTY, 'the jetty was logged');
const [bx, , bz, bs] = await state();
assert.ok(Math.hypot(bx - x, bz - z) > 10 && bs > 1, 'W clears the row');
await steer(JETTY);
for (const key of ['KeyB', 'KeyC']) { // F jumps in (takeover.mjs)
  await page.keyboard.press(key);
  await page.waitForTimeout(400);
  assert.equal((await state())[5], 4, `${key} cannot leave the boat on open water`);
}
// A second player as received in a snapshot, alongside our boat.
await engine('set_others', new Float32Array([19, bx - 11, y, bz + 2, 0.1, 4, 1.5, 0]));
await page.waitForTimeout(650);
await shot('other-player');
await engine('set_others', new Float32Array());
await paddleTo(JETTY, 20_000);
await shot('toward-barahi');
console.log('out on the lake', JSON.stringify(await state()), 'fps', await fps());
await paddleTo(JETTY, 45_000);
await page.keyboard.up('KeyW');
await shot('jetty');
const [jx, , jz] = await state();
console.log('approach', await state());
await look([jx - 35, y + 5, jz + 65, jx - 39, y + 4, jz], 'island');
await page.waitForTimeout(1600);
await page.keyboard.press('KeyF');
await page.waitForTimeout(1400);
console.log('jetty F', await state());
await shot('return');
if ((await state())[5] === 3) {
  await page.keyboard.press('KeyF');
  await hold(['KeyW'], 9500);
}
await hold(['KeyD'], 5400);
await page.waitForTimeout(1300);
await shot('north');
assert.ok(Math.sin(h - (await state())[4]) > 0, 'D turns right');
const north = (await state())[4];
await hold(['KeyA'], 3000);
await page.waitForTimeout(600);
await shot('turning');
assert.ok(Math.sin((await state())[4] - north) > 0, 'A turns left');
await hold(['KeyS'], 6500);
assert.ok((await state())[3] < 0, 'S reverses');
console.log('end', JSON.stringify(await state()), 'fps', await fps());
await browser.close();
