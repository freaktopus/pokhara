// Paragliding from Sarangkot in Chromium on this machine's real GPU: the launch, the first turn over the lake, a
// thermal, first person, the flare and landing on the target, with frame rates, draws from high over the city.
// Needs a preview server (`npx vite preview`).
// Usage: node tests/perf/paraglide.mjs <out-prefix> [port] [only: launch|air|land|tandem|others|fps]
import { existsSync } from 'node:fs';
import assert from 'node:assert/strict';
import { chromium } from '@playwright/test';
const out = process.argv[2] ?? 'paraglide';
const port = process.argv[3] ?? '4173';
const only = process.argv[4] ?? 'launch,air,land';
const executablePath = ['/usr/bin/google-chrome-stable', '/opt/google/chrome/chrome'].find(existsSync);
const args = ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--disable-gpu-vsync', '--disable-frame-rate-limit'];
const browser = await chromium.launch({ args, ...(executablePath ? { executablePath } : { channel: 'chromium' }) });
const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
// Solo play even when a local world server is running.
await page.addInitScript(() => {
  window.WebSocket = class extends WebSocket { constructor() { super(`ws://${location.host}/offline`); } };
  // Draw calls per frame, counted at the API.
  window.__draws = 0;
  for (const k of ['drawElements', 'drawArrays', 'drawElementsInstanced', 'drawArraysInstanced']) {
    const f = WebGL2RenderingContext.prototype[k];
    WebGL2RenderingContext.prototype[k] = function (...a) { window.__draws++; return f.apply(this, a); };
  }
});
let site = null;
page.on('console', (m) => {
  if (m.type() === 'error' || /paragliding:|panick/.test(m.text())) console.log('console:', m.text().slice(0, 400));
  const at = /launch \[([-\d.]+), ([-\d.]+)\].*landing \[([-\d.]+), ([-\d.]+)\]/.exec(m.text());
  if (at) site = at.slice(1).map(Number);
});
page.on('pageerror', (e) => console.log('pageerror:', String(e).slice(0, 300)));
await page.goto(`http://localhost:${port}/`);
await page.waitForFunction(() => window.__saptara?.landing && !document.querySelector('.landing.is-loading'), null, { timeout: 120_000 });
await page.locator('.to-map').click();
await page.locator('.region-ride').click({ timeout: 120_000 });
await page.locator('.enter-start').click(); // any start but Lakeside is chosen from the city's view
const start = page.locator('.areas-starts button', { hasText: 'Paragliding' });
await start.first().dispatchEvent('click', undefined, { timeout: 180_000 });
await page.waitForFunction(() => window.__saptaraGame?.state()[1] > 0, null, { timeout: 300_000 });
await page.waitForTimeout(3500);
const shot = (name) => page.screenshot({ path: `${out}-${name}.png`, timeout: 180_000 });
const engine = (fn, ...a) => page.evaluate(async ([fn, a]) => (await import(new URL('engine/saptara.js', document.baseURI).href))[fn](...a), [fn, a]);
const look = (view) => page.evaluate(async (v) => (await import(new URL('engine/saptara.js', document.baseURI).href)).look(new Float32Array(v)), view);
const state = () => page.evaluate(() => window.__saptaraGame.state().map((v) => Math.round(v * 100) / 100));
const glide = async () => Object.values(await engine('glide_state')).map((v) => Math.round(v * 100) / 100);
const fps = async (label) => {
  const r = await page.evaluate(async () => {
    let n = 0;
    const [t, d] = [performance.now(), window.__draws];
    while (performance.now() - t < 3000) { await new Promise(requestAnimationFrame); n++; }
    return [Math.round(n * 1000 / (performance.now() - t)), Math.round((window.__draws - d) / n)];
  });
  console.log(`${label}: ${r[0]} fps, ${r[1]} draws`);
};
const wait = (ms) => page.waitForTimeout(ms);
const key = page.keyboard;
await page.locator('#saptara-game').focus();
const [lx, lz, tx, tz] = site ?? [];
const part = (name) => only.split(',').includes(name);
if (part('launch')) {
  console.log('at the launch', await state());
  assert.equal((await state())[5], 3);
  await shot('1-launch-site');
  await fps('launch');
  await key.press('KeyF');
  await wait(400);
  await shot('2-panel');
  await key.press('Digit1');
  await wait(900);
  assert.equal((await state())[5], 5);
  await shot('3-ready');
  await key.down('KeyW');
  for (const [ms, n] of [[900, 'rise-a'], [800, 'rise-b'], [900, 'run'], [900, 'off'], [1500, 'away']]) { await wait(ms); await shot(`4-${n}`); }
  await key.up('KeyW');
  console.log('off', await glide());
  await wait(4000);
  await shot('5-flying');
  await fps('flying off the launch');
  await key.down('KeyD');
  await wait(3500);
  await shot('6-turn');
  await key.up('KeyD');
}
if (part('air')) {
  await engine('place_glide', tx - 250, tz + 150, 420, 0.1); // over the lake, Machhapuchhre ahead
  await wait(3000);
  await shot('7-lake-north');
  await fps('over the lake, north');
  await key.press('KeyV');
  await wait(700);
  await shot('8-first-person');
  await key.down('KeyA');
  await wait(1800);
  await shot('9-first-person-turn');
  await key.up('KeyA');
  await key.press('KeyV');
  const th = [lx + 229, lz + 245];
  await engine('place_glide', th[0] - 30, th[1] - 60, 200, 1.6);
  await key.down('KeyA');
  await wait(9000);
  console.log('thermal', await glide());
  await shot('10-thermal');
  await wait(3000);
  await shot('11-thermal');
  await key.up('KeyA');
  await engine('place_glide', tx + 500, tz - 100, 260, 1.4);
  await wait(3000);
  await shot('12-lakeside-west');
}
if (part('land')) {
  await engine('place_glide', tx - 60, tz - 170, 27, Math.PI + 0.33);
  await wait(3000);
  await shot('13-final');
  await wait(9500);
  await key.down('KeyS');
  await wait(1400);
  await shot('14-flare');
  await key.up('KeyS');
  await page.waitForFunction(async () => (await import(new URL('engine/saptara.js', document.baseURI).href)).glide_state()[0] === 2, null, { timeout: 40_000 });
  await wait(300);
  await shot('15-landed');
  console.log('landed', await glide());
  await wait(4000);
  await shot('16-on-foot');
  assert.equal((await state())[5], 3);
  await key.press('KeyB');
  await wait(600);
  assert.equal((await state())[5], 0, 'B brings the scooter');
}
if (part('splash')) {
  await engine('place_glide', tx - 500, tz + 300, 12, 1.5);
  await wait(9500);
  await shot('17-splash');
  await wait(2500);
  console.log('after the lake', await state());
  assert.equal((await state())[5], 3);
}
if (part('tandem')) {
  await engine('choose_glide', 2);
  await wait(9000);
  await shot('18-tandem');
  await wait(16000);
  const [x, y, z] = await state();
  await look([x + 9, y - 1, z + 9, x, y + 3, z]);
  await wait(200);
  await shot('19-tandem-side');
  await look([]);
  await key.press('KeyF');
  await wait(2000);
  console.log('skipped', await glide());
  await page.waitForFunction(async () => (await import(new URL('engine/saptara.js', document.baseURI).href)).glide_state()[0] === 2, null, { timeout: 240_000 });
  await wait(300);
  await shot('20-tandem-landed');
  console.log('tandem landed', await glide());
}
if (part('others')) {
  const [x, y, z] = [tx, 0, tz];
  await engine('place_glide', x - 100, z - 300, 150, 0);
  await wait(500);
  const s = await state();
  await page.evaluate(async (r) => (await import(new URL('engine/saptara.js', document.baseURI).href)).set_others(new Float32Array(r)), [7, s[0] - 9, s[1] + 2, s[2] - 28, 0.4, 5, 10, 0, 8, s[0] + 14, s[1] - 3, s[2] - 34, -0.3, 5, 10, 0]);
  await wait(900);
  await shot('21-others');
}
if (part('fps')) {
  // Cruising height over the town: everything in sight.
  for (const [n, x, z, up, h] of [['over Lakeside, east', tx - 300, tz + 200, 500, -1.5], ['high over the lake, south-east', tx, tz - 900, 700, -2.6], ['by the launch, south', lx + 100, lz + 200, 250, 3.1]]) {
    await engine('place_glide', x, z, up, h);
    await wait(4000);
    await fps(n);
    await shot(`22-${n.split(',')[0].replace(/ /g, '-')}`);
  }
}
await browser.close();
