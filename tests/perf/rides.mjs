// The vehicles close up, in Chromium on this machine's real GPU, offline: the player's scooter from every side,
// a row parked outside the shops, traffic, cornering and braking, the car; and the machines gone round when left
// in the road. Needs a preview server (`npx vite preview`).
// RIDE='[bike,car]' picks the player's own (src/core/garage.ts).
// Usage: node tests/perf/rides.mjs <out-prefix> [port] [row|scooter|parked|traffic|car ...]   (default port 4173, all)
import { existsSync } from 'node:fs';
import { chromium } from '@playwright/test';
const [out = 'rides', port = '4173', ...only] = process.argv.slice(2);
const does = (part) => !only.length || only.includes(part);
const executablePath = [process.env.CHROME, '/usr/bin/google-chrome-stable', '/opt/google/chrome/chrome'].find((p) => p && existsSync(p));
const browser = await chromium.launch({
  ...(executablePath ? { executablePath } : { channel: 'chromium' }),
  args: ['--host-resolver-rules=MAP localhost:7810 127.0.0.1:1', '--use-angle=gl-egl', '--ignore-gpu-blocklist'],
});
const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
if (process.env.RIDE) await page.addInitScript((r) => localStorage.setItem('saptara.ride', r), process.env.RIDE);
page.on('pageerror', (e) => console.log('pageerror:', String(e).slice(0, 300)));
page.on('console', (m) => (m.type() === 'error' && !m.text().includes('WebSocket') || m.text().includes('rides:')) && console.log('console:', m.text().slice(0, 1200)));
await page.goto(`http://localhost:${port}/`);
await page.waitForFunction(() => window.__saptara?.landing && !document.querySelector('.landing.is-loading'), null, { timeout: 120_000 });
await page.locator('.enter-play').dispatchEvent('click'); // straight to Lakeside
await page.waitForFunction(() => window.__saptaraGame && window.__saptaraGame.state()[6] === 0, null, { timeout: 300_000 });
await page.waitForTimeout(6000);
await page.addStyleTag({ content: 'body > *:not(:has(#saptara-game)):not(#saptara-game) { visibility: hidden }' });
const engine = (fn, ...a) => page.evaluate(async ([fn, a]) => (await import(new URL('engine/saptara.js', document.baseURI).href))[fn](...a), [fn, a]);
const state = () => page.evaluate(() => window.__saptaraGame.state());
const shot = (name) => page.screenshot({ path: `${out}-${name}.png`, timeout: 60_000 });
// From `right`, `up` and `back` metres off the player's vehicle, looking `at` metres above the ground under it.
const from = async (right, up, back, at, name, wait = 400, ahead = 0, aside = 0) => {
  const [x, y, z, , h] = await state();
  const [rx, rz, bx, bz] = [Math.cos(h), -Math.sin(h), Math.sin(h), Math.cos(h)];
  await engine('look', new Float32Array([x + rx * right + bx * back, y + up, z + rz * right + bz * back, x - bx * ahead + rx * aside, y + at, z - bz * ahead + rz * aside]));
  await page.waitForTimeout(wait);
  await shot(name);
  await engine('look', new Float32Array());
};
await page.locator('#saptara-game').focus();
if (does('row')) {
  await from(-3.2, 1.5, -9, 0.5, 'row-near', 1500, 13, -7);
  await from(-1, 1.6, 0, 0.5, 'row-far', 1500, 14, -7);
}
if (does('scooter')) {
  await shot('scooter-chase');
  await from(-0.9, 1.3, 2.4, 0.75, 'scooter-back');
  await from(2.9, 1.0, 0.2, 0.75, 'scooter-side');
  await from(-1.5, 1.2, -2.4, 0.8, 'scooter-front');
  await from(0.75, 1.0, 1.35, 0.6, 'scooter-close');
  await page.keyboard.down('KeyW');
  await page.waitForTimeout(3500);
  await page.keyboard.down('KeyA');
  await page.waitForTimeout(500);
  await shot('scooter-corner');
  await page.keyboard.up('KeyA');
  await page.keyboard.up('KeyW');
  await page.keyboard.down('KeyS');
  await page.waitForTimeout(350);
  await shot('scooter-brake');
  await page.keyboard.up('KeyS');
}
if (does('parked')) {
  await page.keyboard.press('KeyF');
  await page.waitForTimeout(1200);
  await from(2.4, 1.2, 2.2, 0.6, 'parked-own', 500);
  await engine('look', new Float32Array());
  await page.keyboard.press('KeyB');
}
if (does('traffic')) {
  for (let k = 0; k < 4; k++) {
    await from(3.5, 1.5, 3, 0.9, `traffic-${k}`, 2500, 14);
  }
}
if (does('car')) {
  await page.keyboard.press('KeyC');
  await page.waitForTimeout(2500);
  await shot('car-chase');
  await from(-2.2, 1.5, 4.0, 0.7, 'car-back');
  await from(-2.6, 1.35, -3.8, 0.7, 'car-front');
  await from(5.0, 1.2, 0.2, 0.7, 'car-side');
}
console.log('state', JSON.stringify((await state()).map((v) => Math.round(v * 10) / 10)));
await browser.close();
