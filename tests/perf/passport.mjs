// The passport on the real GPU, played as a new player: the arrival stamp, the first place, the three invitations,
// the book's pages, and a strip of frames of the stamp coming down. Needs a preview server (`npx vite preview`).
// Usage: node tests/perf/passport.mjs <out-prefix> [port] [ne] [phone]
import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { chromium } from '@playwright/test';
const [out = 'passport', port = '4173', ...flags] = process.argv.slice(2);
const chrome = [process.env.CHROME, '/usr/bin/google-chrome-stable', '/opt/google/chrome/chrome'].find((p) => p && existsSync(p));
const browser = await chromium.launch({
  ...(chrome ? { executablePath: chrome } : { channel: 'chromium' }),
  args: ['--host-resolver-rules=MAP localhost:7810 127.0.0.1:1', '--use-angle=gl-egl', '--ignore-gpu-blocklist'],
});
const phone = flags.includes('phone');
const page = await browser.newPage({ viewport: phone ? { width: 390, height: 760 } : { width: 1280, height: 720 } });
page.on('pageerror', (e) => console.log('pageerror:', String(e).slice(0, 300)));
page.on('console', (m) => m.type() === 'error' && !/WebSocket/.test(m.text()) && console.log('console:', m.text().slice(0, 240)));
if (flags.includes('ne')) await page.addInitScript(() => localStorage.setItem('saptara.lang', 'ne'));
const full = flags.includes('full');
if (full) {
  // every stamp, for looking at the finished book
  const c = JSON.parse(readFileSync(new URL('../../content/passport.json', import.meta.url), 'utf8'));
  const ids = [c.arrival, ...c.places, ...c.moments].map((s) => s.id);
  await page.addInitScript((all) => localStorage.setItem('saptara.passport', JSON.stringify({ stamps: Object.fromEntries(all.map((id, k) => [id, 1797900000 + k])), best: [18, 142.3] })), ids);
}
const shot = (name) => page.screenshot({ path: `${out}-${name}.png`, timeout: 60_000 });
await page.goto(`http://localhost:${port}/`);
await page.waitForFunction(() => window.__saptara?.landing && !document.querySelector('.landing.is-loading'), null, { timeout: 120_000 });
await page.locator('.enter-play').dispatchEvent('click'); // straight to Lakeside
await page.waitForFunction(() => window.__saptaraGame?.state()[1] > 0, null, { timeout: 300_000 });
const t0 = Date.now();
const since = () => ((Date.now() - t0) / 1000).toFixed(1);
const have = () => page.evaluate(() => Object.keys(JSON.parse(localStorage.getItem('saptara.passport') ?? '{"stamps":{}}').stamps));
if (!full) {
  await page.waitForSelector('.pass-press:not([hidden])', { timeout: 60_000 });
  console.log('arrival stamp at', since(), 's');
  // A strip: a copy of the ceremony held at set times, so a busy machine shows the same frames.
  if (flags.includes('strip')) {
    const box = { x: phone ? 100 : 900, y: 40, width: phone ? 290 : 380, height: 420 };
    await page.evaluate(() => {
      const copy = document.querySelector('.pass-press').cloneNode(true);
      copy.classList.add('is-copy');
      document.querySelector('.pass').append(copy);
      copy.getAnimations({ subtree: true }).forEach((a) => a.pause());
      document.querySelector('.pass-press').style.opacity = '0';
    });
    for (const [k, ms] of [120, 380, 560, 640, 700, 800, 950, 1100, 1300, 2000].entries()) {
      await page.evaluate((t) => document.querySelector('.is-copy').getAnimations({ subtree: true }).forEach((a) => (a.currentTime = t)), ms);
      await page.screenshot({ path: `${out}-strip-${k}.png`, clip: box });
    }
    await page.evaluate(() => (document.querySelector('.is-copy').remove(), (document.querySelector('.pass-press').style.opacity = '')));
  }
  await page.waitForSelector('.pass-press', { state: 'hidden', timeout: 20_000 });
  await page.waitForTimeout(900);
  console.log('riddle at', since(), 's:', await page.locator('.pass-next').innerText());
  await shot('riddle');
  // Ride there by the roads, as a player would: keys only.
  // The page's own route finder, bundled first: Node alone can't follow its stylesheets.
  const { rolldown } = await import('rolldown');
  const bundle = await rolldown({ input: fileURLToPath(new URL('../../src/core/map.ts', import.meta.url)), logLevel: 'silent', plugins: [{ name: 'no-css', load: (id) => (id.endsWith('.css') ? { code: '', moduleType: 'js' } : null) }] });
  const { output } = await bundle.generate({ format: 'esm' });
  const { buildGraph, findRoute } = await import(`data:text/javascript,${encodeURIComponent(output[0].code)}`);
  const c = JSON.parse(readFileSync(new URL('../../content/passport.json', import.meta.url), 'utf8'));
  const osm = JSON.parse(readFileSync(new URL('../../public/landing/pokhara-osm.json', import.meta.url), 'utf8'));
  const ground = ([lon, lat]) => [(lon - c.ground[0]) * 111320 * Math.cos((28.4 * Math.PI) / 180), (c.ground[1] - lat) * 110570];
  const [ox, oz] = ground(osm.centre);
  const graph = buildGraph(osm.roads.map((r) => r.slice(1).map((v, k) => v + (k % 2 ? oz : ox))));
  const s0 = await page.evaluate(() => window.__saptaraGame.state());
  const goal = ground(c.places.find((p) => p.id === 'barahi-ghat').at);
  const path = [...findRoute(graph, s0[0], s0[2], ...goal), ...goal];
  await page.locator('#saptara-game').focus();
  const down = new Set();
  const press = async (key, on) => {
    if (on === down.has(key)) return;
    on ? down.add(key) : down.delete(key);
    await page.keyboard[on ? 'down' : 'up'](key);
  };
  for (let k = 0, t = Date.now(); Date.now() - t < 75_000 && (await have()).length < 2; ) {
    const s = await page.evaluate(() => window.__saptaraGame.state());
    while (k + 3 < path.length && Math.hypot(path[k] - s[0], path[k + 1] - s[2]) < 9) k += 2;
    let off = Math.atan2(path[k] - s[0], s[2] - path[k + 1]) + s[4]; // + to the right
    off -= 2 * Math.PI * Math.round(off / (2 * Math.PI));
    await press('KeyD', off > 0.1);
    await press('KeyA', off < -0.1);
    await press('KeyW', Math.abs(s[3]) < (Math.abs(off) > 0.5 ? 3 : 9));
    await page.waitForTimeout(40);
  }
  for (const key of [...down]) await press(key, false);
  await page.keyboard.down('KeyS');
  await page.waitForTimeout(900);
  await page.keyboard.up('KeyS');
  console.log('stamps at', since(), 's', await have(), await page.evaluate(() => window.__saptaraGame.state().map(Math.round)));
  await shot('first-place');
  await page.waitForTimeout(6000);
  await shot('three');
  console.log('three:', (await page.locator('.pass-next').innerText()).split('\n').join(' | '));
}
await page.waitForTimeout(1500);
await shot('ride');
await page.locator('#saptara-game').focus();
await page.keyboard.press('KeyJ');
await page.waitForTimeout(1400);
await shot('book-0');
const spreads = phone ? 10 : 5;
for (let k = 1; k < spreads; k++) {
  await page.keyboard.press('ArrowRight');
  if (k === 1 && !phone) {
    await page.waitForTimeout(230);
    await shot('turning');
  }
  await page.waitForTimeout(900);
  if (k === 1) {
    await page.locator('.page-stamp').nth(1).click();
    await page.waitForTimeout(500);
    await shot('note');
  }
  await shot(`book-${k}`);
}
await page.keyboard.press('Escape');
await browser.close();
