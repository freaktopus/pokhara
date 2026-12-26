// Free play in Chromium on this machine's real GPU, offline: looking round, walking by the camera, taking a stranger's
// car and bike (F), running into traffic, and on the lake swimming, diving, taking a boatman's boat and jumping off it.
// Needs a preview server (`npx vite preview`).
// Usage: node tests/perf/takeover.mjs <out-prefix> <land|lake|crash> [port]   (the parts can run at the same time)
import { existsSync } from 'node:fs';
import assert from 'node:assert/strict';
import { chromium } from '@playwright/test';
const [out = 'takeover', part = 'land', port = '4173'] = process.argv.slice(2);
const executablePath = [process.env.CHROME, '/usr/bin/google-chrome-stable', '/opt/google/chrome/chrome'].find((p) => p && existsSync(p));
const browser = await chromium.launch({
  ...(executablePath ? { executablePath } : { channel: 'chromium' }),
  args: ['--host-resolver-rules=MAP localhost:7810 127.0.0.1:1', '--use-angle=gl-egl', '--ignore-gpu-blocklist'],
});
const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
page.on('pageerror', (e) => console.log('pageerror:', String(e).slice(0, 300)));
page.on('console', (m) => m.type() === 'error' && !/WebSocket|ERR_/.test(m.text()) && console.log('console:', m.text().slice(0, 400)));
await page.goto(`http://localhost:${port}/`);
await page.waitForFunction(() => window.__saptara?.landing && !document.querySelector('.landing.is-loading'), null, { timeout: 60_000 });
await page.locator('.enter-play').dispatchEvent('click');
await page.waitForFunction(() => window.__saptaraGame?.state()[1] > 1 && !document.documentElement.classList.contains('is-arriving'), null, { timeout: 90_000 });
await page.waitForTimeout(2500);
const wait = (ms) => page.waitForTimeout(ms);
const shot = (name) => page.screenshot({ path: `${out}-${name}.png` });
const state = () => page.evaluate(() => window.__saptaraGame.state());
const near = async (voices) => (await page.evaluate(() => window.__saptaraGame.near())).reduce((l, _, k, a) => (k % 8 ? l : [...l, a.slice(k, k + 8)]), []).filter((r) => voices(r));
const engine = (fn, ...a) => page.evaluate(async ([fn, a]) => (await import(new URL('engine/saptara.js', document.baseURI).href))[fn](...a), [fn, a]);
const log = async (name) => { const s = await state(); console.log(name, JSON.stringify(s.slice(0, 7).map((v) => +v.toFixed(2)))); return s; };
const hold = async (keys, ms, during) => {
  for (const k of keys) await page.keyboard.down(k);
  await wait(ms);
  if (during) await shot(during);
  const s = await state();
  for (const k of keys) await page.keyboard.up(k);
  return s;
};
const put = async (x, z, h, v) => {
  await engine('respawn', x, z, h, v);
  await page.waitForFunction(([x, z]) => { const s = window.__saptaraGame.state(); return Math.hypot(s[0] - x, s[2] - z) < 6; }, [x, z], { timeout: 20_000 });
  await wait(400);
};
/** The camera on the player from their side: `turn` radians round from behind. */
const from = (turn, up = 0) => engine('look_round', turn, up);
await page.locator('#saptara-game').focus();

if (part === 'land') {
  const a = await log('start, on the scooter');
  await page.keyboard.press('KeyF');
  await wait(500);
  assert.equal((await log('got off'))[5], 3);
  await from(1.4);
  await wait(200);
  await shot('look-left');
  // The mouse, held by a click.
  await page.mouse.move(640, 360);
  await page.mouse.down();
  await page.mouse.up();
  await wait(300);
  console.log('pointer held:', await page.evaluate(() => document.pointerLockElement?.id ?? null));
  let s = await hold(['KeyW'], 1500, 'walk');
  assert.ok(Math.abs(s[3] - 2) < 0.2, `walks at ${s[3]}`);
  s = await hold(['KeyD', 'ShiftLeft'], 1500, 'run');
  console.log('runs at', s[3]);
  // Somebody else's vehicle: beside one, F.
  const take = async (voices, v, name) => {
    for (let k = 0; k < 14; k++) {
      const here = await state();
      const all = (await near((r) => r[0] < 900 && voices(r[1]))).sort((p, q) => Math.hypot(p[2] - here[0], p[4] - here[2]) - Math.hypot(q[2] - here[0], q[4] - here[2]));
      const t = all[k % Math.max(1, Math.min(all.length, 3))];
      if (!t) { await wait(400); continue; }
      const lead = 3 + t[5] * 0.6;
      await engine('respawn', t[2] - Math.sin(t[6]) * lead + Math.cos(t[6]) * 1.6, t[4] - Math.cos(t[6]) * lead - Math.sin(t[6]) * 1.6, t[6], 3);
      await wait(500);
      await page.keyboard.press('KeyF');
      await wait(250);
      if ((await state())[5] === v) { await wait(500); await log(`took ${name}`); await shot(`took-${name}`); return true; }
      if ((await state())[5] !== 3) { await page.keyboard.press('KeyF'); await wait(300); }
    }
    return false;
  };
  console.log('voices about:', JSON.stringify((await near(() => true)).map((r) => [r[0], r[1]])));
  const car = await take((v) => v !== 0, 1, 'car');
  const bike = await take((v) => v === 0, 0, 'bike');
  if (bike) { await hold(['KeyW'], 2500); const p = await state(); const q = await hold(['KeyW', 'KeyA'], 1500, 'turning'); console.log('bike turned', (((q[4] - p[4]) * 180) / Math.PI).toFixed(0), 'degrees in 1.5 s at', q[3].toFixed(1)); }
  console.log(JSON.stringify({ car, bike, from: a.slice(0, 3) }));
  await page.keyboard.press('Escape');
  await wait(400);
  await shot('paused');
  assert.ok(car && bike);
} else if (part === 'crash') {
  /** Drives at the nearest vehicle of the street, steering, until something takes a good deal of speed off at once. */
  const ram = async (name, ms = 10_000) => {
    const { hit, closest } = await page.evaluate(async (ms) => {
      const g = window.__saptaraGame, game = document.querySelector('#saptara-game'), held = new Set();
      const key = (code, on) => { if (held.has(code) !== on) { held[on ? 'add' : 'delete'](code); game.dispatchEvent(new KeyboardEvent(on ? 'keydown' : 'keyup', { code, bubbles: true })); } };
      const from = performance.now();
      let was = 0, hit = null, closest = [99];
      while (!hit && performance.now() - from < ms) {
        await new Promise(requestAnimationFrame);
        const [x, , z, v, h] = g.state(), l = g.near();
        let best = 60, off = 0;
        for (let k = 0; k < l.length; k += 8) {
          if (l[k] >= 900) continue;
          const d = Math.hypot(l[k + 2] - x, l[k + 4] - z), t = d / 14;
          const to = Math.atan2(-(l[k + 2] - Math.sin(l[k + 6]) * l[k + 5] * t - x), -(l[k + 4] - Math.cos(l[k + 6]) * l[k + 5] * t - z));
          const a = Math.atan2(Math.sin(to - h), Math.cos(to - h));
          if (d < closest[0]) closest = [d, v, l[k + 5], l[k + 1], Math.sin(h - Math.atan2(x - l[k + 2], z - l[k + 4])) * d];
          if (d < best && Math.abs(a) < 1.2) [best, off] = [d, a];
        }
        key('KeyW', v < 14);
        key('KeyA', off > 0.04);
        key('KeyD', off < -0.04);
        if (was - v > 0.4 && closest[0] < 8 && Math.min(...[...l].map((_, k) => k % 8 || l[k] >= 900 ? 99 : Math.hypot(l[k + 2] - x, l[k + 4] - z))) < 5) // W is held: only a knock slows it, and a light bike hardly slows a car
          hit = [was, v, best];
        was = v;
      }
      for (const c of [...held]) key(c, false);
      return { hit, closest };
    }, ms);
    if (hit) await shot(`${name}-hit`);
    console.log(name, hit ? `from ${hit[0].toFixed(1)} to ${hit[1].toFixed(1)} m/s, ${hit[2].toFixed(1)} m between the middles` : `met nothing; closest [m between the middles, own m/s, its m/s, kind, m aside] ${closest.map((n) => +n.toFixed(1))}`);
    if (hit) { await wait(900); await shot(`${name}-after`); }
    else { // back to the busy road
      await engine('respawn', 5598.33, 8777.6, -3.33, 0);
      await wait(1500);
      if (name === 'car') { await page.keyboard.press('KeyC'); await wait(600); }
    }
    return !!hit;
  };
  const ramAny = async (name) => { for (const until = Date.now() + 60_000; Date.now() < until;) if (await ram(name)) return true; return false; };
  const bike = await ramAny('bike');
  await page.keyboard.press('KeyF');
  await wait(400);
  await page.keyboard.press('KeyC');
  await wait(800);
  await log('in the car');
  const car = await ramAny('car');
  assert.ok(bike && car, 'both ran into something');
} else {
  await page.keyboard.press('KeyF');
  await wait(400);
  await engine('go_to_stand', 1);
  await wait(1500);
  const at = await log('at the stand');
  await page.keyboard.press('KeyF');
  await wait(600);
  assert.equal((await log('in a boat'))[5], 4);
  await hold(['KeyW'], 9000, 'boat');
  await page.keyboard.press('KeyF');
  await wait(900);
  assert.equal((await log('over the side'))[5], 3);
  await from(1.2);
  await wait(300);
  await shot('treading');
  await page.keyboard.press('KeyF');
  await wait(400);
  assert.equal((await log('back in it'))[5], 4, 'climbs back into the boat it left');
  await hold(['KeyW'], 12_000);
  await page.keyboard.press('KeyF');
  await wait(500);
  await from(1.3);
  let s = await hold(['KeyW', 'ShiftLeft'], 2500, 'swim');
  await log('swam');
  console.log('swims at', s[3].toFixed(2));
  const top = s[1];
  s = await hold(['KeyW', 'Space'], 3000, 'dive');
  console.log('dived', (top - s[1]).toFixed(2), 'm, tinted', await page.evaluate(() => !!document.querySelector('.game-view.is-under')));
  await wait(3500);
  await log('up again');
  // A boatman's boat: swim up beside one.
  for (let k = 0; k < 5; k++) {
    const b = (await near((r) => r[0] >= 1000 && r[0] < 2000))[k];
    if (!b) continue;
    await engine('respawn', b[2] - Math.cos(b[6]) * 2.4, b[4] + Math.sin(b[6]) * 2.4, b[6], 4);
    await wait(500);
    const own = await state();
    await page.keyboard.press('KeyF');
    await wait(300);
    await shot('beside-boat');
    await page.keyboard.press('KeyF');
    await wait(500);
    const now = await log('took a boatman’s');
    if (now[5] === 4 && Math.hypot(now[0] - own[0], now[2] - own[2]) > 1.2) { await shot('took-boat'); break; }
  }
  // Ram another.
  const b = (await near((r) => r[0] >= 1000 && r[0] < 2000))[0];
  if (b) {
    // From its side, a little ahead of its middle as it goes on.
    const lead = b[5] * 4;
    await engine('respawn', b[2] + Math.cos(b[6]) * 6 - Math.sin(b[6]) * lead, b[4] - Math.sin(b[6]) * 6 - Math.cos(b[6]) * lead, b[6] + Math.PI / 2, 4);
    await wait(300);
    await page.keyboard.down('KeyW');
    let was = 0, lost = 0;
    for (let k = 0; k < 90 && !lost; k++) { await wait(80); const v = (await state())[3]; if (was - v > 0.3) { lost = was - v; await shot('ram'); } was = v; }
    await page.keyboard.up('KeyW');
    console.log('rammed a boat, lost', lost.toFixed(2), 'm/s');
  }
  console.log('from', at.slice(0, 3).map(Math.round).join());
}
await browser.close();
