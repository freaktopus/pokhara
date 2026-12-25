// Plays by touch alone on the real GPU, as on a phone: the page, Pokhara, Play, a start, then drive (steering while
// accelerating), get off, walk, the map (pan, pinch, pick an area), a jump to the airport and a flight. Says what moved,
// checks that the controls keep clear of each other and of the middle, and saves a picture of each step.
// The world server is a stand-in here (one on 7810 is kept out), so signing in, a world and its rupees are played too;
// with "alone" there is none, as on a public site. Needs a preview server (`npx vite preview`); a full address may be
// given for the port (an https one, say).
// Usage: node tests/perf/touch.mjs <out-prefix> [port] [en|ne] [width] [height] [pixel ratio] [server|alone]
import { existsSync } from 'node:fs';
import { chromium } from '@playwright/test';
const [out = 'touch', port = '4173', lang = 'en', width = '844', height = '390', ratio = '2', world = 'server'] = process.argv.slice(2);
const chrome = [process.env.CHROME, '/usr/bin/google-chrome-stable', '/opt/google/chrome/chrome'].find((p) => p && existsSync(p));
const browser = await chromium.launch({
  ...(chrome ? { executablePath: chrome } : { channel: 'chromium' }),
  args: ['--host-resolver-rules=MAP localhost:7810 127.0.0.1:1', '--use-angle=gl-egl', '--ignore-gpu-blocklist'],
});
const context = await browser.newContext({
  ignoreHTTPSErrors: true,
  viewport: { width: +width, height: +height },
  deviceScaleFactor: +ratio,
  hasTouch: true,
  isMobile: true,
});
const page = await context.newPage();
let failed = 0;
const check = (ok, what) => {
  if (!ok) failed++;
  console.log(ok ? 'ok   ' : 'FAIL ', what);
};
page.on('console', (m) => /panicked/.test(m.text()) && check(false, m.text().slice(0, 240)));
page.on('pageerror', (e) => check(false, `page error: ${String(e).slice(0, 300)}`));
await page.addInitScript((l) => localStorage.setItem('saptara.lang', l), lang);
// Just enough of the server (docs/specs/shared-world.md) to sign in, pick a world and own some rupees.
if (world === 'server')
  await page.routeWebSocket(/:7810/, (ws) => {
    const say = (msg) => ws.send(JSON.stringify(msg));
    ws.onMessage((text) => {
      const { t } = JSON.parse(text);
      if (t === 'register' || t === 'login')
        say({
          t: 'welcome',
          id: 1,
          name: 'Himal_7',
          token: 'x',
          rupees: 12450,
        });
      if (t === 'worlds')
        say({
          t: 'worlds',
          list: [
            { id: 'machhapuchhre', players: 12, cap: 50 },
            { id: 'annapurna', players: 3, cap: 50 },
          ],
        });
      if (t === 'join')
        say({
          t: 'joined',
          world: 'machhapuchhre',
          players: [{ id: 2, name: 'Asha' }],
        });
      if (t === 'board')
        say({
          t: 'board',
          game: 'ring_flight',
          top: [
            ['Asha', 91.2, 12],
            ['Himal_7', 102.5, 12],
          ],
        });
    });
  });

// Fingers, by number: several at once, which Playwright's own tap can't do.
const cdp = await context.newCDPSession(page);
const down = new Map();
const send = (type, fingers) =>
  cdp.send('Input.dispatchTouchEvent', {
    type,
    touchPoints: fingers.map(([id, [x, y]]) => ({ id, x, y })),
  });
const put = async (id, x, y) => {
  const type = down.has(id) ? 'touchMove' : 'touchStart';
  down.set(id, [x, y]);
  await send(type, [...down]);
};
const lift = async (id) => {
  await send('touchEnd', [[id, down.get(id)]]); // the ones that end, not the ones still down
  down.delete(id);
};
/** The middle of what `selector` finds, or a part of the way across it. */
const spot = async (selector, fx = 0.5, fy = 0.5) => {
  const b = await page.locator(selector).first().boundingBox();
  return [b.x + b.width * fx, b.y + b.height * fy];
};
const state = () => page.evaluate(() => window.__saptaraGame.state());
const shot = (name) => page.screenshot({ path: `${out}-${name}.png`, timeout: 120_000 });
const wait = (ms) => page.waitForTimeout(ms);
const key = (code) => `.touch-actions [data-code="${code}"]`;

/** Nothing to tap is under 48 px, and none of these lie over each other or the middle of the view. */
const layout = async (name) => {
  const bad = await page.evaluate(() => {
    const seen = (e) => {
      const r = e.getBoundingClientRect();
      return r.width > 0 && getComputedStyle(e).visibility === 'visible' && e.checkVisibility({ opacityProperty: true });
    };
    const find = (s) => [...document.querySelectorAll(s)].filter(seen);
    const boxes = find('.touch-map, .touch-dots, .touch-fly, .touch-base, .touch-actions button, .game-hud, .social-badge, .social-rupees, .social-ring, .game-credit').map((e) => [
      e.dataset.code ?? e.className,
      e.getBoundingClientRect(),
    ]);
    const w = innerWidth,
      h = innerHeight;
    boxes.push(['the middle', { left: w * 0.4, right: w * 0.6, top: h * 0.35, bottom: h * 0.65 }]);
    const out = [];
    boxes.forEach(([a, p], i) => {
      if (p.left < 0 || p.top < 0 || p.right > w || p.bottom > h) out.push(`${a} is off the screen`);
      for (const [b, q] of boxes.slice(i + 1)) if (Math.min(p.right, q.right) - Math.max(p.left, q.left) > 1 && Math.min(p.bottom, q.bottom) - Math.max(p.top, q.top) > 1) out.push(`${a} over ${b}`);
    });
    for (const b of find('.game button')) {
      const r = b.getBoundingClientRect();
      if (Math.min(r.width, r.height) < 47.5) out.push(`${b.textContent} is ${Math.round(r.width)}×${Math.round(r.height)}`);
      if (!(b.textContent.trim() || b.ariaLabel)) out.push(`${b.className} has no name`);
    }
    return out;
  });
  check(!bad.length, `${name}: the controls keep clear${bad.length ? ': ' + bad.join(', ') : ''}`);
};

await page.goto(port.includes('://') ? port : `http://localhost:${port}/`);
await page.waitForFunction(() => window.__saptara?.landing && !document.querySelector('.landing.is-loading'), null, { timeout: 120_000 });
await page.locator(world === 'server' ? '.meet' : '.enter-play').tap(); // Play never asks; signing in is its own way
if (world === 'server') {
  await page.locator('.social-switch').tap(); // new here
  await page.locator('.social-form input[name="name"]').tap();
  await page.keyboard.type('Himal_7');
  await page.locator('.social-form input[name="password"]').tap();
  await page.keyboard.type('a-test-password');
  await shot('sign-in');
  await page.locator('.social-form .social-primary').tap();
  await page.locator('.social-world').first().waitFor();
  await wait(300);
  await shot('worlds');
  await page.locator('.social-world').first().tap();
}
await page.waitForFunction(() => window.__saptaraGame?.state()[1] > 0, null, {
  timeout: 120_000,
});
await wait(3500);
// The controls at every common size, on a scooter and in a car.
const sizes = [
  [640, 360],
  [740, 360],
  [844, 390],
  [932, 430],
  [1180, 820],
  [360, 740],
  [390, 844],
  [820, 1180],
];
const everySize = async (name) => {
  for (const [w, h] of sizes) {
    await page.setViewportSize({ width: w, height: h });
    await wait(250);
    await layout(`${name} at ${w}×${h}`);
    await shot(`${name}-${w}x${h}`);
  }
  await page.setViewportSize({ width: +width, height: +height });
  await wait(250);
};
await everySize('scooter');
await page.locator('.touch-dots').tap();
await page.locator('.touch-more [data-code="KeyC"]').tap();
await page.waitForFunction(() => window.__saptaraGame.state()[5] === 1, null, {
  timeout: 5000,
});
await wait(200);
await everySize('car');
await page.locator('.touch-dots').tap();
await page.locator('.touch-more [data-code="KeyB"]').tap();
await page.waitForFunction(() => window.__saptaraGame.state()[5] === 0, null, {
  timeout: 5000,
});
await wait(200);

// Drive: one thumb on Go, the other steering.
const [gx, gy] = await spot(key('KeyW'));
const [bx, by] = await spot('.touch-base');
let s0 = await state();
await put(1, gx, gy);
await wait(1800);
await put(2, bx, by);
await put(2, bx - 45, by);
await wait(250);
let s1 = await state();
check(s1[3] > 3, `Go rides off: ${(s1[3] * 3.6).toFixed(0)} km/h`);
check(s1[4] - s0[4] > 0.05, `the stick steers left with Go held: ${(s1[4] - s0[4]).toFixed(2)} rad`);
await lift(2);
await shot('drive');
const h0 = (await state())[4];
await wait(400);
check(Math.abs((await state())[4] - h0) < 0.06, 'and runs straight once let go');
await lift(1);
const [sx, sy] = await spot(key('KeyS'));
await put(1, sx, sy);
await page.waitForFunction(() => window.__saptaraGame.state()[3] < 0.5, null, {
  timeout: 10_000,
});
await lift(1);
check(true, 'the brake stops it');

// The "more" menu, and something to say.
await page.locator('.touch-dots').tap();
await wait(400);
await shot('more');
check(await page.locator('.touch-actions').isHidden(), 'the menu has the corner to itself');
await page.locator('.touch-more [data-code="KeyT"]').tap();
await wait(500);
await shot('talk');
check(await page.locator('.social-menu').isVisible(), 'Talk opens the phrases');
await page.locator('.social-menu .social-item').first().tap();
await wait(200);
await page.locator('.social-menu .social-item').first().tap();
await wait(300);
check((await page.locator('.social-menu').isHidden()) && (await page.locator('.social-mine').isVisible()), 'a phrase is said, and its panel closes');

// Off, and walk.
await page.locator(key('KeyF')).tap();
await page.waitForFunction(() => window.__saptaraGame.state()[5] === 3, null, {
  timeout: 5000,
});
await wait(500);
await layout('on foot');
s0 = await state();
const [wx, wy] = await spot('.touch-base');
await put(1, wx, wy);
await put(1, wx, wy - 25);
await wait(900);
const walking = (await state())[3];
await put(1, wx, wy - 80);
await wait(900);
await shot('walk');
s1 = await state();
await lift(1);
check(Math.hypot(s1[0] - s0[0], s1[2] - s0[2]) > 1 && walking > 0.5, `the stick walks: ${Math.hypot(s1[0] - s0[0], s1[2] - s0[2]).toFixed(1)} m`);
check(s1[3] > walking * 1.4, `and runs when pushed far: ${walking.toFixed(1)} then ${s1[3].toFixed(1)} m/s`);
await wait(700);
check(Math.abs((await state())[3]) < 0.1, 'and stops when let go');

// The map: open with a key held, pan, pinch, pick, close.
await put(1, wx, wy - 25);
const [rx, ry] = await spot('.touch-map');
await put(2, rx, ry);
await lift(2);
await page.locator('.game-map').waitFor({ state: 'visible' });
await lift(1);
await wait(900);
await shot('map');
const [mx, my] = await spot('.game-map canvas');
const pixels = () =>
  page.evaluate(() => {
    const c = document.querySelector('.game-map canvas');
    const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data;
    let h = 0;
    for (let k = 0; k < d.length; k += 412) h = (h * 31 + d[k]) | 0;
    return h;
  });
const before = await pixels();
await put(1, mx - 25, my);
await put(2, mx + 25, my);
for (let k = 1; k <= 8; k++) {
  await put(1, mx - 25 - k * 9, my);
  await put(2, mx + 25 + k * 9, my);
}
await lift(2);
await lift(1);
await wait(700);
check((await pixels()) !== before, 'two fingers zoom the map');
check(await page.locator('.areas:not(.is-picked)').isVisible(), 'and pick nothing');
await shot('map-zoomed');
await put(1, mx, my);
for (let k = 1; k <= 5; k++) await put(1, mx + k * 12, my + k * 6);
await lift(1);
await wait(500);
await page.touchscreen.tap(mx, my);
await wait(500);
await shot('map-card');
check(
  await page.locator('.areas-card .areas-name').isVisible(),
  `a tap picks an area: ${await page
    .locator('.areas-card')
    .innerText()
    .then((t) => t.split('\n')[0])
    .catch(() => '')}`,
);
await page.locator('.map-shut').tap();
await wait(600);
check(await page.locator('.game-map').isHidden(), 'the close button closes the map');
check(Math.abs((await state())[3]) < 0.1, 'nothing is still held down');

// To the airport, and up.
await page.locator('.touch-map').tap();
await page.locator('.areas-chip.is-airport').tap();
await page.waitForFunction(() => !document.querySelector('.areas-fade.is-dark') && document.querySelector('.game-map').hidden, null, { timeout: 60_000 });
await wait(1500);
await layout('at the airport');
check((await page.locator('.game-radar').isVisible()) && (await page.locator('.game-hud').isVisible()), 'the radar and the speed stay while the airport waits');
await shot('airport');
await page.locator('.touch-fly').tap();
await wait(500);
await shot('planes');
await page.locator('.social-airport .social-item').first().tap();
await page.waitForFunction(() => window.__saptaraGame.state()[5] === 2, null, {
  timeout: 10_000,
});
await wait(800);
await layout('in the plane');
const [tx, ty] = await spot(key('KeyW'));
await put(1, tx, ty);
await page.waitForFunction(() => window.__saptaraGame.state()[3] > 30, null, {
  timeout: 30_000,
});
const [px, py] = await spot('.touch-base');
const ground = (await state())[1];
await put(2, px, py);
await put(2, px, py + 45); // pulled back: nose up
await page.waitForFunction((y) => window.__saptaraGame.state()[1] > y + 12, ground, { timeout: 30_000 });
await shot('plane');
await lift(2);
await lift(1);
check(true, `took off: ${((await state())[1] - ground).toFixed(0)} m up`);
await browser.close();
console.log(failed ? `${failed} failed` : 'all good');
process.exit(failed ? 1 : 0);
