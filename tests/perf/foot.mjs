// On foot at the Lakeside start in Chromium on this machine's real GPU, offline: draw calls and frame rate at the
// start, the scooter's ride height on the road, getting off, walking into the parked scooter (it is solid), a
// jump (Space), another player standing in the street (traffic stops for them) and an emote while riding.
// Needs a preview server (`npx vite preview`).
// Usage: node tests/perf/foot.mjs <out-prefix> [port]   (default port 4173; START_ONLY=1 stops after the start)
import { existsSync } from 'node:fs';
import assert from 'node:assert/strict';
import { chromium } from '@playwright/test';
const out = process.argv[2] ?? 'foot';
const port = process.argv[3] ?? '4173';
const executablePath = [process.env.CHROME, '/usr/bin/google-chrome-stable', '/opt/google/chrome/chrome'].find((p) => p && existsSync(p));
const browser = await chromium.launch({
  ...(executablePath ? { executablePath } : { channel: 'chromium' }),
  // Offline play even if a development world server is running.
  args: ['--host-resolver-rules=MAP localhost:7810 127.0.0.1:1', '--autoplay-policy=no-user-gesture-required', '--use-angle=gl-egl', '--ignore-gpu-blocklist', '--disable-gpu-vsync', '--disable-frame-rate-limit'],
});
const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
page.on('pageerror', (e) => console.log('pageerror:', String(e).slice(0, 300)));
page.on('console', (m) => (m.type() === 'error' && !m.text().includes('WebSocket')) && console.log('console:', m.text().slice(0, 300)));
await page.addInitScript(() => {
  // Count submissions, including shadow and screen passes.
  // Per framebuffer too (the first is the shadow map's, in the order they are first drawn to).
  const gl = WebGL2RenderingContext.prototype;
  let calls = 0, fb = null;
  const fbs = new Map(), per = [];
  // wgpu re-attaches textures to one framebuffer per pass: a pass is known by its colour target, else its depth.
  let color = null, depth = null;
  const ids = new Map();
  const bind = gl.bindFramebuffer;
  gl.bindFramebuffer = function (target, f) {
    if (this.canvas.id === 'saptara-game' && target !== this.READ_FRAMEBUFFER && !f) [color, depth] = ['screen', null];
    return bind.call(this, target, f);
  };
  for (const method of ['framebufferTexture2D', 'framebufferTextureLayer', 'framebufferRenderbuffer']) {
    const attach = gl[method];
    gl[method] = function (target, attachment, ...rest) {
      if (this.canvas.id === 'saptara-game' && target !== this.READ_FRAMEBUFFER) {
        const object = method === 'framebufferTextureLayer' ? rest[0] : rest[1];
        if (object && !ids.has(object)) ids.set(object, ids.size);
        const t = object ? `${ids.get(object)}${method === 'framebufferTextureLayer' ? `:${rest[2]}` : ''}` : null;
        if (attachment === this.COLOR_ATTACHMENT0) color = t;
        else if (attachment === this.DEPTH_ATTACHMENT || attachment === this.DEPTH_STENCIL_ATTACHMENT) depth = t;
      }
      return attach.call(this, target, attachment, ...rest);
    };
  }
  for (const method of ['drawArrays', 'drawArraysInstanced', 'drawElements', 'drawElementsInstanced']) {
    const draw = gl[method];
    gl[method] = function (...args) {
      if (this.canvas.id === 'saptara-game') {
        calls++;
        fb = color ? `c${color}` : `d${depth}`;
        if (!fbs.has(fb)) fbs.set(fb, fbs.size);
        per[fbs.get(fb)] = (per[fbs.get(fb)] ?? 0) + 1;
      }
      return draw.apply(this, args);
    };
  }
  window.passes = [];
  // Looping sources started (engines, ambience, the horn): their lengths in samples, to tell the horn's apart.
  window.loops = [];
  const start = AudioBufferSourceNode.prototype.start;
  AudioBufferSourceNode.prototype.start = function (...args) {
    if (this.loop && this.buffer) window.loops.push(this.buffer.length);
    return start.apply(this, args);
  };
  window.samples = [];
  const frame = (t) => {
    if (calls) {
      window.samples.push([t, calls]);
      window.passes.push(per.slice());
    }
    calls = 0;
    per.length = 0;
    requestAnimationFrame(frame);
  };
  requestAnimationFrame(frame);
});
await page.goto(`http://localhost:${port}/`);
await page.waitForFunction(() => window.__saptara?.landing && !document.querySelector('.landing.is-loading'), null, { timeout: 120_000 });
await page.locator('.enter-play').dispatchEvent('click'); // straight to Lakeside
// The city drawn: many more submissions than the sky and ground alone.
await page.waitForFunction(() => window.__saptaraGame && window.samples.some(([, calls]) => calls > 150), null, { timeout: 300_000 });
await page.waitForTimeout(3000);
const shot = (name) => page.screenshot({ path: `${out}-${name}.png`, timeout: 180_000 });
const state = () => page.evaluate(() => window.__saptaraGame.state().map((v) => Math.round(v * 1000) / 1000));
const engine = (fn, ...a) => page.evaluate(async ([fn, a]) => (await import(new URL('engine/saptara.js', document.baseURI).href))[fn](...a), [fn, a]);
const sample = async (name) => {
  await page.evaluate(() => { window.samples.length = 0; window.passes.length = 0; });
  await page.waitForTimeout(3000);
  const rows = await page.evaluate(() => window.samples);
  const passes = await page.evaluate(() => window.passes);
  const median = (v) => v.slice().sort((a, b) => a - b)[Math.floor(v.length / 2)];
  const calls = median(rows.map((r) => r[1]));
  const split = Array.from({ length: Math.max(...passes.map((p) => p.length)) }, (_, k) => median(passes.map((p) => p[k] ?? 0)));
  const fps = (rows.length - 1) * 1000 / (rows.at(-1)[0] - rows[0][0]);
  console.log(name, 'fps', fps.toFixed(1), 'median calls', calls, 'per framebuffer', JSON.stringify(split), 'state', JSON.stringify(await state()));
};
const hold = async (keys, ms) => {
  for (const k of keys) await page.keyboard.down(k);
  await page.waitForTimeout(ms);
  for (const k of keys) await page.keyboard.up(k);
};
const look = async (view, name) => {
  await engine('look', new Float32Array(view));
  await page.waitForTimeout(600);
  await shot(name);
  await engine('look', new Float32Array());
};
await shot('start');
await sample('start');
if (process.env.START_ONLY) {
  // And the trees against the light: Tal Barahi's island and the forested hills beyond the lake.
  await look([5419, 803, 9097, 5222, 801, 9122], 'island');
  await look([5357.6, 801, 9065, 5348, 799.5, 9073.5], 'hills');
  await browser.close();
  process.exit(0);
}
await page.locator('#saptara-game').focus();
// H on the scooter sounds its horn: a new looping source. On foot (below), H does nothing.
const loops = () => page.evaluate(() => window.loops.slice());
let before = (await loops()).length;
await hold(['KeyH'], 400);
await page.waitForTimeout(300);
const horn = (await loops()).slice(before);
console.log('horn on the scooter: new loops', JSON.stringify(horn));
// The scooter beside the road, low: where its tyres meet the asphalt.
const [x0, y0, z0, , h0] = await state();
const side = [Math.cos(h0), -Math.sin(h0)];
await look([x0 + side[0] * 2.2, y0 + 0.45, z0 + side[1] * 2.2, x0, y0 + 0.35, z0], 'tyres');
await hold(['KeyW'], 2500);
await page.waitForTimeout(1500);
await engine('set_emote', 1);
await page.waitForTimeout(1200);
await shot('riding-wave');
{
  const [rx, ry, rz, , rh] = await state();
  await look([rx + Math.cos(rh) * 2.6 - Math.sin(rh) * 2.0, ry + 1.6, rz - Math.sin(rh) * 2.6 - Math.cos(rh) * 2.0, rx, ry + 1.2, rz], 'riding-wave-side');
}
await engine('set_emote', 2);
await page.waitForTimeout(900);
await shot('riding-namaste');
await engine('set_emote', 0);
await page.waitForTimeout(500);
await page.keyboard.press('KeyF'); // off the scooter
await page.waitForTimeout(800);
const off = await state();
assert.equal(off[5], 3, 'on foot');
before = (await loops()).length;
await hold(['KeyH'], 400);
await page.waitForTimeout(300);
const onFoot = (await loops()).slice(before);
console.log('H on foot: new loops', JSON.stringify(onFoot));
assert.ok(horn.length === 0 || !onFoot.some((n) => horn.includes(n)), 'no horn on foot');
const [sx, sy, sz, , sh] = await state();
await look([sx + side[0] * 2.5 - Math.sin(sh) * 1.5, sy + 0.5, sz + side[1] * 2.5 - Math.cos(sh) * 1.5, sx - side[0] * 0.8, sy + 0.4, sz - side[1] * 0.8], 'parked');
// Turn to face the scooter (on our left) and walk into it.
await hold(['KeyA'], 650);
await hold(['KeyW'], 2500);
const into = await state();
console.log('walked into the scooter', JSON.stringify(into));
await shot('against-scooter');
await hold(['KeyD'], 650);
await hold(['KeyW', 'ShiftLeft'], 1500);
await page.keyboard.down('KeyW');
await page.keyboard.down('ShiftLeft');
await page.keyboard.press('Space');
let top = 0;
for (let k = 0; k < 6; k++) {
  await page.waitForTimeout(50);
  const s = await state();
  top = Math.max(top, s[1]);
  if (k === 3) await shot('jump');
}
await page.keyboard.up('KeyW');
await page.keyboard.up('ShiftLeft');
await page.waitForTimeout(800);
console.log('jump: rose', (top - (await state())[1]).toFixed(2), 'm');
// Held, Space jumps again on every landing: seen from the side, mid-air.
{
  const [jx, jy, jz, , jh] = await state();
  await page.keyboard.down('Space');
  await page.waitForTimeout(1500);
  for (let k = 0; k < 40 && (await state())[1] - jy < 0.3; k++) await page.waitForTimeout(15);
  await look([jx + Math.cos(jh) * 3.2, jy + 1.0, jz - Math.sin(jh) * 3.2, jx, jy + 0.9, jz], 'jump-side');
  await page.keyboard.up('Space');
  await page.waitForTimeout(800);
}
await sample('walking');
// Another player standing in the near lane 25 m ahead of us, then a few seconds of traffic.
const [px, py, pz, , ph] = await state();
const ahead = [-Math.sin(ph), -Math.cos(ph)];
await engine('set_others', new Float32Array([23, px + ahead[0] * 25, py, pz + ahead[1] * 25, ph + Math.PI, 3, 0, 2]));
await page.waitForTimeout(4000);
await shot('other-in-street');
await look([px - ahead[0] * 4, py + 6, pz - ahead[1] * 4, px + ahead[0] * 25, py, pz + ahead[1] * 25], 'other-from-above');
// Another player on a scooter beside us, waving.
await engine('set_others', new Float32Array([24, px + ahead[0] * 6 + ahead[1] * 2, py, pz + ahead[1] * 6 - ahead[0] * 2, ph, 0, 0, 1]));
await page.waitForTimeout(1500);
await look([px - ahead[0] * 1 - ahead[1] * 1.5, py + 1.7, pz - ahead[1] * 1 + ahead[0] * 1.5, px + ahead[0] * 6 + ahead[1] * 2, py + 1.2, pz + ahead[1] * 6 - ahead[0] * 2], 'other-rider-wave');
await engine('set_others', new Float32Array());
console.log('end', JSON.stringify(await state()));
await browser.close();
