// The touch controls in another browser engine (Firefox by default; WebKit where its libraries are installed): the
// page, Pokhara, Play and a start by taps, then the vehicle's buttons and the stick held by several fingers at once,
// the map pinched and closed. Fingers are pointer events made in the page (only Chromium can be given real ones, in
// touch.mjs), so this checks the page's side and that the engine hears the keys in this browser.
// Offline: the world server is refused, as on a public site. Needs a preview server (`npx vite preview`).
// Usage: node tests/perf/touch-engines.mjs <out-prefix> [port] [firefox|webkit|chromium] [width] [height]
import * as pw from '@playwright/test';
const [out = 'engines', port = '4173', engine = 'firefox', width = '740', height = '360'] = process.argv.slice(2);
const browser = await pw[engine].launch();
// Firefox has no phone mode: a touch screen, and the layer shows from the first touch.
const context = await browser.newContext({ viewport: { width: +width, height: +height }, hasTouch: true, ...(engine === 'firefox' ? {} : { isMobile: true, deviceScaleFactor: 2 }) });
const page = await context.newPage();
let failed = 0;
const check = (ok, what) => {
  if (!ok) failed++;
  console.log(ok ? 'ok   ' : 'FAIL ', what);
};
page.on('pageerror', (e) => check(false, `page error: ${String(e).slice(0, 300)}`));
await page.routeWebSocket(/:7810/, (ws) => ws.close());
const shot = (name) => page.screenshot({ path: `${out}-${engine}-${name}.png`, timeout: 120_000 });
const wait = (ms) => page.waitForTimeout(ms);
const state = () => page.evaluate(() => window.__saptaraGame.state());
const centre = async (selector) => {
  const b = await page.locator(selector).first().boundingBox();
  return [b.x + b.width / 2, b.y + b.height / 2];
};
/** A finger made in the page: down, moved or up at x, y on whatever is there. */
const finger = (type, id, x, y) =>
  page.evaluate(([type, id, x, y]) => {
    const on = type === 'pointerdown' ? document.elementFromPoint(x, y) : (window.held_ ??= {})[id];
    (window.held_ ??= {})[id] = on;
    on.dispatchEvent(new PointerEvent(type, { pointerId: id, pointerType: 'touch', isPrimary: id === 11, clientX: x, clientY: y, button: 0, buttons: type === 'pointerup' ? 0 : 1, bubbles: true, cancelable: true }));
  }, [type, id, x, y]);

await page.goto(`http://localhost:${port}/`);
await page.waitForFunction(() => window.__saptara?.landing && !document.querySelector('.landing.is-loading'), null, { timeout: 120_000 });
await page.locator('.enter-play').tap();
await page.waitForFunction(() => window.__saptaraGame?.state()[1] > 0, null, { timeout: 180_000 });
await wait(4000);
check(await page.locator('.touch-actions').isVisible(), 'the touch controls show');
const fps = await page.evaluate(async () => {
  const t = performance.now();
  for (let k = 0; k < 60; k++) await new Promise(requestAnimationFrame);
  return Math.round(60000 / (performance.now() - t));
});
console.log(`     ${fps} frames a second here (a slow engine walks less far in the same time)`);
await shot('scooter');

const [gx, gy] = await centre('.touch-actions [data-code="KeyW"]');
const [bx, by] = await centre('.touch-base');
const s0 = await state();
await finger('pointerdown', 11, gx, gy);
await wait(1500);
await finger('pointerdown', 12, bx, by);
await finger('pointermove', 12, bx - 45, by);
await wait(400);
const s1 = await state();
await finger('pointerup', 12, bx - 45, by);
await finger('pointerup', 11, gx, gy);
check(s1[3] > 3, `Go rides off: ${(s1[3] * 3.6).toFixed(0)} km/h`);
check(s1[4] - s0[4] > 0.05, `the stick steers with Go held: ${(s1[4] - s0[4]).toFixed(2)} rad`);
await wait(1500);
const s2 = await state();
await wait(500);
const s3 = await state();
check(s2[3] < s1[3] && s3[3] <= s2[3] && Math.abs(s3[4] - s2[4]) < 0.05, `let go, it slows (${(s2[3] * 3.6).toFixed(0)} then ${(s3[3] * 3.6).toFixed(0)} km/h) and runs straight (${(s3[4] - s2[4]).toFixed(2)} rad)`);

await page.locator('.touch-actions [data-code="KeyF"]').tap();
await page.waitForFunction(() => window.__saptaraGame.state()[5] === 3, null, { timeout: 5000 }).then(() => check(true, 'Get off'), () => check(false, 'Get off'));
const [wx, wy] = await centre('.touch-base');
const w0 = await state();
await finger('pointerdown', 13, wx, wy);
await finger('pointermove', 13, wx, wy - 30);
await wait(2000);
await finger('pointerup', 13, wx, wy - 30);
const w1 = await state();
check(Math.hypot(w1[0] - w0[0], w1[2] - w0[2]) > 1, `the stick walks: ${Math.hypot(w1[0] - w0[0], w1[2] - w0[2]).toFixed(1)} m`);
await shot('walk');

await page.locator('.touch-map').tap();
await page.locator('.game-map').waitFor({ state: 'visible' });
await wait(800);
const [mx, my] = await centre('.game-map canvas');
const pixels = () => page.evaluate(() => { const c = document.querySelector('.game-map canvas'); const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data; let h = 0; for (let k = 0; k < d.length; k += 412) h = (h * 31 + d[k]) | 0; return h; });
const before = await pixels();
await finger('pointerdown', 14, mx - 25, my);
await finger('pointerdown', 15, mx + 25, my);
for (let k = 1; k <= 6; k++) {
  await finger('pointermove', 14, mx - 25 - k * 12, my);
  await finger('pointermove', 15, mx + 25 + k * 12, my);
}
await finger('pointerup', 15, mx + 97, my);
await finger('pointerup', 14, mx - 97, my);
await wait(500);
check((await pixels()) !== before, 'two fingers zoom the map');
await shot('map');
await page.locator('.map-shut').tap();
await wait(500);
check(await page.locator('.game-map').isHidden(), 'the close button closes the map');
await browser.close();
console.log(failed ? `${failed} failed` : 'all good');
process.exit(failed ? 1 : 0);
