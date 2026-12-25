// The named people in Chromium on this machine's real GPU, offline: starts like a new player at Lakeside, then walks up
// to each of them, takes pictures, and records everything the page plays, with what was said and when.
// Needs a preview server (`npx vite preview`).
// Usage: node tests/perf/characters.mjs <out-prefix> [port] [lang] [ids]   (default 4173, en and the four at Lakeside;
// MUTED=1 plays with the sound off). Writes <out>-<id>.png, <out>-<id>-close.png, <out>.webm and <out>.json.
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import assert from 'node:assert/strict';
import { chromium } from '@playwright/test';
const [out = 'characters', port = '4173', lang = 'en', ids = 'maya,harka,jharana,tek'] = process.argv.slice(2);
const { characters } = JSON.parse(readFileSync('content/characters.json', 'utf8'));
const START = [83.95714, 28.2106]; // Pokhara's `spawn` (content/provinces.json)
const executablePath = [process.env.CHROME, '/usr/bin/google-chrome-stable', '/opt/google/chrome/chrome'].find((p) => p && existsSync(p));
const browser = await chromium.launch({
  ...(executablePath ? { executablePath } : { channel: 'chromium' }),
  args: ['--autoplay-policy=no-user-gesture-required', '--use-angle=gl-egl', '--ignore-gpu-blocklist'],
});
const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
page.setDefaultTimeout(300000);
await page.routeWebSocket(/:7810/, (ws) => ws.close()); // offline play even if a world server is running
page.on('pageerror', (e) => console.log('pageerror:', String(e).slice(0, 300)));
page.on('console', (m) => m.type() === 'error' && !m.text().includes('WebSocket') && console.log('console:', m.text().slice(0, 300)));
const fetched = [];
page.on('request', (r) => /\/voices\//.test(r.url()) && fetched.push(r.url().split('/').pop()));
await page.addInitScript(([muted, l]) => {
  localStorage.setItem('saptara.lang', l);
  if (muted) localStorage.setItem('saptara.sound', JSON.stringify({ on: false }));
  // Whatever reaches a context's speakers is recorded too.
  window.tapes = [];
  const { connect } = AudioNode.prototype;
  AudioNode.prototype.connect = function (to, ...rest) {
    if (to instanceof AudioDestinationNode && this.context instanceof AudioContext) {
      let tape = window.tapes.find((t) => t.context === this.context);
      if (!tape) {
        const tap = new MediaStreamAudioDestinationNode(this.context), chunks = [];
        const recorder = new MediaRecorder(tap.stream, { mimeType: 'audio/webm;codecs=opus', audioBitsPerSecond: 160000 });
        recorder.ondataavailable = (e) => chunks.push(e.data);
        recorder.start(1000);
        window.tapes.push((tape = { context: this.context, tap, chunks, recorder, from: performance.now() }));
      }
      connect.call(this, tape.tap);
    }
    return connect.call(this, to, ...rest);
  };
  // What is said, and when: the plate's words as they change.
  window.said = [];
  let was = '';
  const watch = () => {
    const el = document.querySelector('.said'), text = el && !el.hidden ? el.querySelector(':lang(ne)').textContent : '';
    if (text !== was) window.said.push({ t: performance.now(), text: (was = text), who: el?.querySelector('b').textContent });
    requestAnimationFrame(watch);
  };
  requestAnimationFrame(watch);
}, [!!process.env.MUTED, lang]);
await page.goto(`http://localhost:${port}/`);
await page.waitForFunction(() => window.__saptara?.landing && !document.querySelector('.landing.is-loading'));
await page.locator('.pin[data-city="pokhara"] .pin-dot').click();
await page.waitForFunction(() => window.__saptara.landing.idle());
await page.locator('.enter-play').dispatchEvent('click');
await page.locator('.areas-starts button').first().dispatchEvent('click'); // start at Lakeside
await page.waitForFunction(() => window.__saptaraGame && window.__saptaraGame.state()[0] !== 0);
const state = () => page.evaluate(() => window.__saptaraGame.state());
const engine = (fn, ...a) => page.evaluate(async ([fn, a]) => (await import(new URL('engine/saptara.js', document.baseURI).href))[fn](...a), [fn, a]);
const plate = page.locator('.said');
const speaking = () => page.waitForFunction(() => { const e = document.querySelector('.said'); return e && !e.hidden && e.querySelector(':lang(ne)').textContent; }, null, { timeout: 40_000 }).then((h) => h.jsonValue(), () => '');
const quiet = () => page.waitForFunction(() => !document.querySelector('.said :lang(ne)').textContent || document.querySelector('.said').hidden, null, { timeout: 20_000 }).catch(() => {});
const [x0, , z0] = await state();
const place = ([lon, lat]) => [x0 + (lon - START[0]) * 111320 * Math.cos((28.4 * Math.PI) / 180), z0 - (lat - START[1]) * 110570];

for (const [n, id] of ids.split(',').entries()) {
  const c = characters.find((k) => k.id === id), [x, z] = place(c.at), b = (c.facing * Math.PI) / 180;
  if (n || id !== 'maya') {
    // Everyone but the first, who is by the start: put down 15 m in front of them, on foot, and walk up.
    await engine('respawn', x + Math.sin(b) * 15, z - Math.cos(b) * 15, Math.atan2(Math.sin(b), -Math.cos(b)), 3);
    await page.waitForTimeout(2500);
    await page.locator('#saptara-game').focus();
    await page.keyboard.down('KeyW');
    await page.waitForTimeout(6500);
    await page.keyboard.up('KeyW');
  }
  const words = await speaking();
  const box = words && (await plate.boundingBox());
  await page.screenshot({ path: `${out}-${id}.png` });
  const s = await state();
  console.log(id, 'at', Math.hypot(s[0] - x, s[2] - z).toFixed(1), 'm:', words ? JSON.stringify(await plate.innerText()) : 'nobody spoke', JSON.stringify(box));
  assert(words, `${id} greets a player who walks up`);
  assert(box.x >= 0 && box.x + box.width <= 1280 && box.y >= 0 && box.y + box.height <= 720, 'the words stay on the screen');
  // Face to face, while they still wave.
  const d = Math.hypot(s[0] - x, s[2] - z), ux = (s[0] - x) / d, uz = (s[2] - z) / d;
  await engine('look', new Float32Array([x + ux * 2.6 + uz * 0.9, s[1] + 1.55, z + uz * 2.6 - ux * 0.9, x, s[1] + 1.05, z]));
  await page.waitForTimeout(350);
  await page.screenshot({ path: `${out}-${id}-close.png` });
  await engine('look', new Float32Array());
  await quiet();
  await page.keyboard.press('Digit1'); // a wave
  await page.waitForTimeout(500);
  console.log('  after a wave:', JSON.stringify(await speaking()));
  await quiet();
  console.log('  and then:', JSON.stringify(await speaking()));
  await quiet();
}
const tapes = await page.evaluate(async () => {
  const all = [];
  for (const t of window.tapes) {
    await new Promise((done) => ((t.recorder.onstop = done), t.recorder.stop()));
    const bytes = new Uint8Array(await new Blob(t.chunks).arrayBuffer());
    let text = '';
    for (let k = 0; k < bytes.length; k += 32768) text += String.fromCharCode(...bytes.subarray(k, k + 32768));
    all.push({ from: t.from, webm: btoa(text) });
  }
  return all;
});
const said = await page.evaluate(() => window.said);
tapes.forEach((t, k) => writeFileSync(`${out}${k || ''}.webm`, Buffer.from(t.webm, 'base64')));
writeFileSync(`${out}.json`, JSON.stringify({ tapes: tapes.map((t) => t.from), said, fetched }, null, 1));
if (process.env.MUTED) assert.equal(fetched.length, 0, 'nothing is downloaded with the sound off');
await browser.close();
