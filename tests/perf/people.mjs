// Saptara's people in the real game, in Chromium on this machine's real GPU, offline, on one contact sheet: the rider
// from behind, the side and the front, the grips and pegs, every emote on the scooter and on foot, a face at 3 m and
// close up, walking and running, the footpath's crowd, other players on foot and riding; with the frame rate, draw
// calls and triangles at the start.
// Needs a preview server (`npx vite preview`).
// Usage: node tests/perf/people.mjs <out-prefix> [port] [part,part…]   (default port 4173; every part but "fps")
//   parts: fps (the start's frame rate only), rider, foot, emotes, crowd, others
import { existsSync, mkdirSync } from 'node:fs';
import { dirname } from 'node:path';
import sharp from 'sharp';
import { chromium } from '@playwright/test';
const out = process.argv[2] ?? 'people';
const port = process.argv[3] ?? '4173';
const parts = (process.argv[4] ?? 'rider,foot,emotes,crowd,others').split(',');
mkdirSync(dirname(out), { recursive: true });
const executablePath = [process.env.CHROME, '/usr/bin/google-chrome-stable', '/opt/google/chrome/chrome'].find((p) => p && existsSync(p));
const browser = await chromium.launch({
  ...(executablePath ? { executablePath } : { channel: 'chromium' }),
  args: ['--host-resolver-rules=MAP localhost:7810 127.0.0.1:1', '--use-angle=gl-egl', '--ignore-gpu-blocklist', '--disable-gpu-vsync', '--disable-frame-rate-limit'],
});
const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
page.on('pageerror', (e) => console.log('pageerror:', String(e).slice(0, 300)));
page.on('console', (m) => (m.type() === 'error' || /people|panicked|error\[/.test(m.text())) && !/WebSocket|ERR_CONNECTION/.test(m.text()) && console.log('console:', m.text().slice(0, 600)));
await page.addInitScript(() => {
  const gl = WebGL2RenderingContext.prototype;
  let calls = 0, tris = 0;
  for (const method of ['drawArrays', 'drawArraysInstanced', 'drawElements', 'drawElementsInstanced']) {
    const draw = gl[method];
    const count = method.includes('Arrays') ? 2 : 1;
    gl[method] = function (...args) {
      if (this.canvas.id === 'saptara-game') {
        calls++;
        tris += (method.endsWith('Instanced') ? args.at(-1) : 1) * (args[0] === this.TRIANGLES ? args[count] / 3 : 0);
      }
      return draw.apply(this, args);
    };
  }
  window.samples = [];
  const frame = (t) => {
    if (calls) window.samples.push([t, calls, tris]);
    calls = tris = 0;
    requestAnimationFrame(frame);
  };
  requestAnimationFrame(frame);
});
await page.goto(`http://localhost:${port}/`);
await page.waitForFunction(() => window.__saptara?.landing && !document.querySelector('.landing.is-loading'), null, { timeout: 120_000 });
await page.locator('.enter-play').dispatchEvent('click'); // straight to Lakeside
await page.waitForFunction(() => window.__saptaraGame && window.samples.some(([, calls]) => calls > 150), null, { timeout: 300_000 });
await page.waitForTimeout(3000);

const tiles = [];
/** A picture for the sheet: `w` × `h` out of the middle of the view (the whole of it if it is as wide), labelled. */
const shot = async (name, w = 1280, h = 720) => {
  const clip = { x: (1280 - w) / 2, y: (720 - h) / 2, width: w, height: h };
  tiles.push({ name, w, h, png: await page.screenshot({ clip, timeout: 180_000 }) });
};
const state = () => page.evaluate(() => [...window.__saptaraGame.state()]);
const engine = (fn, ...a) => page.evaluate(async ([fn, a]) => (await import(new URL('engine/saptara.js', document.baseURI).href))[fn](...a.map((x) => (Array.isArray(x) ? new Float32Array(x) : x))), [fn, a]);
const place = async (bearing, back, ahead = 0, side = 0) => {
  const [x, y, z, , h] = await state();
  const [f, r] = [[-Math.sin(h), -Math.cos(h)], [Math.cos(h), -Math.sin(h)]];
  const c = [x + f[0] * ahead + r[0] * side, z + f[1] * ahead + r[1] * side];
  return { y, h, c, eye: [c[0] + (r[0] * Math.sin(bearing) - f[0] * Math.cos(bearing)) * back, c[1] + (r[1] * Math.sin(bearing) - f[1] * Math.cos(bearing)) * back] };
};
/** From `back` metres off along `bearing` (0 behind, π/2 their right, π in front) and `up` high, at `at` high. */
const look = async (name, bearing, back, up, at, { w = 560, h = 720, ahead = 0, side = 0, wait = 450 } = {}) => {
  const p = await place(bearing, back, ahead, side);
  await engine('look', [p.eye[0], p.y + up, p.eye[1], p.c[0], p.y + at, p.c[1]]);
  await page.waitForTimeout(wait);
  await shot(name, w, h);
  await engine('look', []);
};
const sample = async (name) => {
  await page.evaluate(() => (window.samples.length = 0));
  await page.waitForTimeout(4000);
  const rows = await page.evaluate(() => window.samples);
  const median = (i) => rows.map((r) => r[i]).sort((a, b) => a - b)[Math.floor(rows.length / 2)];
  console.log(name, 'fps', ((rows.length - 1) * 1000 / (rows.at(-1)[0] - rows[0][0])).toFixed(1), 'median calls', median(1), 'tris', median(2));
};
const EMOTES = ['wave', 'namaste', 'dance', 'cheer'];

await sample('start');
if (parts.includes('fps')) {
  await browser.close();
  process.exit(0);
}
await page.locator('#saptara-game').focus();
if (parts.includes('rider')) {
  await shot('riding, as played');
  await look('from behind', 0, 2.6, 1.7, 1.0);
  await look('from the side', Math.PI / 2, 2.4, 1.2, 0.95);
  await look('from the front', Math.PI * 0.85, 2.3, 1.5, 1.05);
  await look('grips', Math.PI * 0.72, 1.0, 1.65, 1.2, { ahead: 0.35 });
  await look('pegs', Math.PI * 0.62, 1.0, 0.75, 0.45, { ahead: 0.2 });
  for (const [k, name] of EMOTES.entries()) {
    await engine('set_emote', k + 1);
    await page.waitForTimeout(900);
    await look(`riding: ${name}`, Math.PI * 0.78, 2.4, 1.5, 1.15);
  }
  await engine('set_emote', 0);
  await page.keyboard.down('KeyW');
  await page.waitForTimeout(1800);
  await page.keyboard.down('KeyA');
  await page.waitForTimeout(700);
  await shot('leaning into a turn');
  await page.keyboard.up('KeyA');
  await page.keyboard.up('KeyW');
  await page.keyboard.down('KeyS');
  await page.waitForTimeout(1500);
  await page.keyboard.up('KeyS');
}
if (parts.some((p) => ['foot', 'emotes', 'crowd', 'others'].includes(p))) {
  await page.waitForTimeout(500);
  await page.keyboard.press('KeyF'); // off the scooter
  await page.waitForTimeout(1200);
}
if (parts.includes('foot')) {
  await shot('on foot, as played');
  await look('a face at 3 m', Math.PI * 0.93, 3, 1.6, 1.55, { w: 220, h: 280 });
  await look('close up', Math.PI * 0.85, 0.8, 1.62, 1.58);
  await look('standing', Math.PI * 0.8, 2.5, 1.3, 0.92);
  await look('standing, behind', 0.4, 2.5, 1.4, 0.92);
  await page.keyboard.down('KeyW');
  await page.waitForTimeout(1200);
  for (let k = 0; k < 4; k++) await look(`walking ${k + 1}`, Math.PI / 2, 2.8, 1.0, 0.88, { ahead: 0.66, wait: 420 + k * 70 });
  await page.keyboard.down('ShiftLeft');
  await page.waitForTimeout(1200);
  for (let k = 0; k < 3; k++) await look(`running ${k + 1}`, Math.PI / 2, 3.0, 1.0, 0.88, { ahead: 1.9, wait: 420 + k * 60 });
  await page.keyboard.press('Space');
  await page.waitForTimeout(150);
  await shot('jumping, as played');
  await page.keyboard.up('ShiftLeft');
  await page.keyboard.up('KeyW');
  await page.waitForTimeout(900);
}
if (parts.includes('emotes')) {
  for (const [k, name] of EMOTES.entries()) {
    await engine('set_emote', k + 1);
    await page.waitForTimeout(1000);
    await look(name, Math.PI * 0.85, 2.7, 1.4, 1.0);
    await look(`${name}, later`, Math.PI * 0.85, 2.7, 1.4, 1.0, { wait: 380 });
  }
  await engine('set_emote', 0);
  await page.waitForTimeout(600);
}
if (parts.includes('others')) {
  // The looks other players come in, two rows of them facing us; then some of them riding.
  const { y, h, c } = await place(0, 0, 4.5);
  const r = [Math.cos(h), -Math.sin(h)], f = [-Math.sin(h), -Math.cos(h)];
  const row = (from, n, vehicle, gap, emotes) => Array.from({ length: n }, (_, k) => {
    const s = (k - (n - 1) / 2) * gap;
    return [40 * 24 + from + k, c[0] + r[0] * s, y, c[1] + r[1] * s, h + Math.PI + (vehicle ? 0 : 0.5), vehicle, 0, emotes?.[k] ?? 0];
  }).flat();
  for (let from = 0; from < 24; from += 6) {
    await engine('set_others', row(from, 6, 3, 0.85));
    await page.waitForTimeout(1200);
    await look(`other players ${from}-${from + 5}`, 0, 4.4, 1.35, 0.9, { ahead: 4.5, w: 1280 });
    await look(`their faces`, 0, 1.9, 1.6, 1.5, { ahead: 4.5, w: 1280, h: 400 });
  }
  await engine('set_others', row(0, 4, 0, 1.3, [0, 1, 0, 2]));
  await page.waitForTimeout(1500);
  await look('riding', 0.35, 4.6, 1.6, 0.95, { ahead: 4.5, w: 1280 });
  await engine('set_others', row(24, 2, 4, 2.6));
  await page.waitForTimeout(1500);
  await look('paddling', 0.4, 4.6, 2.0, 0.6, { ahead: 4.5, w: 1280 });
  await engine('set_others', []);
}
if (parts.includes('crowd')) {
  // Along the footpath at eye height, wherever its people have got to.
  for (const [k, a] of [0, 0.5, -0.5, Math.PI, Math.PI - 0.5, Math.PI + 0.5].entries()) {
    const p = await place(a, 1);
    const d = [p.c[0] - p.eye[0], p.c[1] - p.eye[1]];
    await engine('look', [p.c[0], p.y + 1.65, p.c[1], p.c[0] + d[0] * 10, p.y + 1.2, p.c[1] + d[1] * 10]);
    await page.waitForTimeout(900);
    await shot(`the street ${k + 1}`);
  }
  await engine('look', []);
}
console.log('end', JSON.stringify(await state()));
await browser.close();

// The sheet: rows of pictures, half size but for the small ones, each named.
const [WIDE, GAP] = [1920, 6];
const placed = [];
let [x, y, tall] = [0, 0, 0];
for (const t of tiles) {
  const k = t.h < 720 ? Math.min(360 / t.h, 1.3) : 0.5;
  const [w, h] = [Math.round(t.w * k), Math.round(t.h * k)];
  if (x + w > WIDE) [x, y, tall] = [0, y + tall + GAP, 0];
  const label = Buffer.from(`<svg width="${w}" height="18"><rect width="100%" height="18" fill="#141117"/><text x="4" y="13" font-family="sans-serif" font-size="12" fill="#f4ebe4">${t.name}</text></svg>`);
  placed.push({ input: await sharp(t.png).resize(w, h).composite([{ input: label, left: 0, top: 0 }]).png().toBuffer(), left: x, top: y });
  x += w + GAP;
  tall = Math.max(tall, h);
}
await sharp({ create: { width: WIDE, height: Math.max(1, y + tall), channels: 3, background: '#141117' } }).composite(placed).png().toFile(`${out}.png`);
console.log(`${out}.png, ${tiles.length} pictures`);
