// Spawning anywhere on the real GPU: the start picker, the full map's areas and a card, a jump to the airport (P
// opens its panel) and one to a boat stand (F takes a boat), with each jump's time and longest frame, and frame rates.
// Offline: a world server running on 7810 is kept out. Needs a preview server (`npx vite preview`).
// Usage: node tests/perf/areas.mjs <out-prefix> [port] [ne]
import { existsSync } from 'node:fs';
import { chromium } from '@playwright/test';
const [out = 'areas', port = '4173', lang = 'en'] = process.argv.slice(2);
const chrome = [process.env.CHROME, '/usr/bin/google-chrome-stable', '/opt/google/chrome/chrome'].find((p) => p && existsSync(p));
const browser = await chromium.launch({
  ...(chrome ? { executablePath: chrome } : { channel: 'chromium' }),
  args: ['--host-resolver-rules=MAP localhost:7810 127.0.0.1:1', '--use-angle=gl-egl', '--ignore-gpu-blocklist', '--disable-gpu-vsync', '--disable-frame-rate-limit'],
});
const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
page.on('console', (m) => (m.type() === 'error' || /city:|panicked/.test(m.text())) && console.log('console:', m.text().split('color:')[0].slice(0, 240)));
page.on('pageerror', (e) => console.log('pageerror:', String(e).slice(0, 300)));
if (lang === 'ne') await page.addInitScript(() => localStorage.setItem('saptara.lang', 'ne'));
// Every frame's time, for the frame rate and the longest frame around a jump.
await page.addInitScript(() => {
  window.frames_ = [];
  const f = (t) => {
    window.frames_.push(t);
    requestAnimationFrame(f);
  };
  requestAnimationFrame(f);
});
await page.goto(`http://localhost:${port}/`);
await page.waitForFunction(() => window.__saptara?.landing && !document.querySelector('.landing.is-loading'), null, { timeout: 120_000 });
await page.locator('.to-map').click();
await page.locator('.region-ride').click({ timeout: 120_000 });
await page.locator('.enter-start').click(); // any start but Lakeside is chosen from the city's view
const start = page.locator('.areas-starts button').first();
await start.waitFor({ timeout: 180_000 });
await page.waitForTimeout(400);
const shot = (name) => page.screenshot({ path: `${out}-${name}.png`, timeout: 180_000 });
await shot('start');
console.log('start list', await page.locator('.areas-starts button').allTextContents());
await start.dispatchEvent('click');
await page.waitForFunction(() => window.__saptaraGame?.state()[1] > 0, null, { timeout: 300_000 });
await page.waitForTimeout(6000);
const state = () => page.evaluate(() => window.__saptaraGame.state().map((v) => Math.round(v * 10) / 10));
/** Frames a second over `ms`, and the longest frame. */
const frames = async (ms = 3000) => {
  await page.evaluate(() => (window.frames_.length = 0));
  await page.waitForTimeout(ms);
  return page.evaluate(() => {
    const f = window.frames_;
    let worst = 0;
    for (let k = 1; k < f.length; k++) worst = Math.max(worst, f[k] - f[k - 1]);
    return { fps: Math.round(((f.length - 1) * 1000 * 10) / (f.at(-1) - f[0])) / 10, worstMs: Math.round(worst) };
  });
};
console.log('at the start', await state(), 'standing', await frames());
await shot('lakeside');

// The full map with its areas, then a click in the middle of it (the area there opens its card).
await page.locator('#saptara-game').focus();
await page.keyboard.press('KeyM');
await page.waitForTimeout(1200);
await shot('map');
const box = await page.locator('.map-chart canvas').boundingBox();
await page.mouse.move(box.x + box.width * 0.4, box.y + box.height * 0.45);
await page.mouse.down();
await page.mouse.up();
await page.waitForTimeout(500);
await shot('map-card');
console.log('card', (await page.locator('.areas-card').innerText()).replace(/\n+/g, ' | '));
// Its "Set waypoint": the flag and the GPS route there, as before.
await page.locator('.areas-way').click();
await page.waitForTimeout(600);
await shot('waypoint');

/** A jump from the open map by the button `selector` (Enter on the focused one without): how long until the screen
 *  is back, and the longest frame. */
const jump = async (selector) => {
  await page.evaluate(() => (window.frames_.length = 0));
  const t = Date.now();
  if (selector) await page.locator(selector).first().click();
  else {
    await page.keyboard.press('Enter'); // opens its card, with the focus on "Go there now"
    await page.waitForTimeout(500);
    await page.keyboard.press('Enter');
  }
  await page.waitForFunction(() => document.querySelector('.areas-fade.is-dark'), null, { timeout: 5000 });
  await page.waitForFunction(() => !document.querySelector('.areas-fade.is-dark'), null, { timeout: 60_000 });
  const ms = Date.now() - t;
  const worst = await page.evaluate(() => {
    const f = window.frames_;
    let w = 0;
    for (let k = 1; k < f.length; k++) w = Math.max(w, f[k] - f[k - 1]);
    return Math.round(w);
  });
  await page.waitForTimeout(400);
  console.log(selector ?? 'Enter in the list:', 'jump', ms, 'ms, longest frame', worst, 'ms; state', await state());
};

await jump('.areas-chip.is-airport');
await page.waitForTimeout(1500);
await shot('airport');
console.log('at the airport', await frames());
await page.locator('#saptara-game').focus();
await page.keyboard.press('KeyP');
await page.waitForTimeout(1200);
console.log('airport panel shown', await page.locator('.social-airport').isVisible());
await shot('airport-panel');
// Up on the scenic flight, and out of it by the map: the jump ends the flight.
await page.keyboard.press('Digit2');
await page.waitForFunction(() => window.__saptaraGame.state()[5] === 2 && window.__saptaraGame.state()[1] > 860, null, { timeout: 120_000 });
console.log('in the air', await state());

// A jump to the boat stand, and F there takes a boat.
await page.locator('#saptara-game').focus();
await page.keyboard.press('KeyM');
await page.waitForTimeout(600);
await jump('.areas-chip.is-boats');
await page.waitForTimeout(1500);
await shot('boats');
await page.locator('#saptara-game').focus();
await page.keyboard.press('KeyF');
await page.waitForTimeout(2500);
console.log('after F', await state(), '(vehicle 4: a boat)');
await shot('boat');

// An area's own spawn, on the scooter, far across town: from the list, by keyboard.
await page.waitForTimeout(3000);
await page.keyboard.press('KeyM');
await page.waitForTimeout(600);
await page.locator('.areas-item', { hasText: lang === 'ne' ? 'सराङकोट' : 'Sarangkot' }).focus();
await page.waitForTimeout(300);
await shot('card-sarangkot');
await jump(null);
await page.waitForTimeout(1500);
await shot('sarangkot');
console.log('at Sarangkot', await frames());
await browser.close();
