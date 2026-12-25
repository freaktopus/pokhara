// The sound as it plays in the real game: rides out, brakes, gets off and walks, and logs what the engine reports
// (`state()`), how loud the page's audio is, and what was downloaded when. Needs a preview server.
// Usage: node tests/perf/ride-sound.mjs [port]
import { chromium } from '@playwright/test';
const port = process.argv[2] ?? '4173';
const browser = await chromium.launch({
  executablePath: process.env.CHROME ?? '/usr/bin/google-chrome-stable',
  args: ['--host-resolver-rules=MAP localhost:7810 127.0.0.1:1', '--use-angle=gl-egl', '--ignore-gpu-blocklist', '--autoplay-policy=no-user-gesture-required', '--mute-audio'],
});
const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
page.on('pageerror', (e) => console.log('pageerror:', String(e).slice(0, 300)));
page.on('console', (m) => m.type() === 'error' && !m.text().includes('WebSocket') && console.log('console:', m.text().slice(0, 300)));
await page.routeWebSocket(/:7810/, (ws) => ws.close());
const seen = [];
let bytes = 0, files = 0, riding = '';
page.on('response', async (r) => {
  if (!/\.ogg|worklet/.test(r.url())) return;
  files++;
  seen.push(r.url().split('/').pop());
  if (/worklet/.test(r.url())) console.log('audio thread:', r.status(), r.url().split('/').pop());
  bytes += (await r.body().catch(() => '')).length;
});
await page.addInitScript(() => {
  // A meter beside every way out to the speakers.
  const connect = AudioNode.prototype.connect;
  window.meters = [];
  AudioNode.prototype.connect = function (to, ...rest) {
    if (to instanceof AudioDestinationNode && !(this.context instanceof OfflineAudioContext)) {
      const meter = new AnalyserNode(this.context, { fftSize: 8192 });
      connect.call(this, meter);
      window.meters.push(meter);
    }
    return connect.call(this, to, ...rest);
  };
  const Node = window.AudioWorkletNode;
  window.voices = 0;
  window.AudioWorkletNode = class extends Node { constructor(...a) { super(...a); window.voices++; } };
});
await page.goto(`http://localhost:${port}/`);
await page.waitForFunction(() => window.__saptara?.landing && !document.querySelector('.landing.is-loading'), null, { timeout: 120_000 });
await page.locator('.enter-play').dispatchEvent('click'); // straight to Lakeside
await page.waitForFunction(() => window.__saptaraGame?.state()[6] === 0 && window.__saptaraGame.state().length > 15 && window.voices > 0, null, { timeout: 300_000 });
console.log(`at the first ride: ${files} files, ${Math.round(bytes / 1024)} kB of sound`);
const say = async (what) => {
  const r = await page.evaluate(() => {
    const db = window.meters.map((m) => {
      const x = new Float32Array(m.fftSize);
      m.getFloatTimeDomainData(x);
      return Math.round(20 * Math.log10(Math.sqrt(x.reduce((s, v) => s + v * v, 0) / x.length) + 1e-6));
    });
    return { s: window.__saptaraGame.state(), db, voices: window.voices };
  });
  const f = (i, d = 1) => r.s[i].toFixed(d);
  console.log(`${what.padEnd(16)} vehicle ${r.s[5]} speed ${f(3)} throttle ${f(7, 2)} revs ${f(8, 0)} slip ${f(10, 2)} surface ${r.s[11]} suspension ${f(12, 2)} | ${r.db.join('/')} dBFS, voices ${r.voices}`);
};
await page.focus('#saptara-game');
await page.waitForTimeout(4000);
await say('idle');
await page.keyboard.down('KeyW');
for (const t of [1, 2, 3, 4]) { await page.waitForTimeout(1000); await say(`pulling ${t} s`); }
await page.keyboard.up('KeyW');
await page.waitForTimeout(1200);
await say('rolling');
await page.keyboard.down('Space');
await page.waitForTimeout(700);
await say('braking');
await page.waitForTimeout(2500);
await page.keyboard.up('Space');
await say('stopped');
await page.keyboard.press('KeyF');
await page.waitForTimeout(1500);
await page.keyboard.down('KeyW');
for (const t of [1, 2]) { await page.waitForTimeout(1000); await say(`walking ${t} s`); }
await page.keyboard.up('KeyW');
// Who is near, for half a minute at the roadside: kinds, distances, and how loud the page is.
for (let i = 0; i < 15; i++) {
  await page.waitForTimeout(2000);
  const near = await page.evaluate(() => {
    const n = window.__saptaraGame.near(), [x, , z] = window.__saptaraGame.state(), out = [];
    for (let k = 0; k < n.length; k += 8) out.push(`${n[k]}:${n[k + 1]} ${Math.round(Math.hypot(n[k + 2] - x, n[k + 4] - z))} m ${n[k + 5].toFixed(1)} m/s`);
    return out.join(', ');
  });
  await say(`near ${near}`);
}
const before = seen.length;
await page.evaluate(() => window.__saptaraGame.sky(21, 3));
await page.waitForTimeout(12_000);
await say('a wet night');
console.log('fetched for it:', seen.slice(before).join(' '));
await page.keyboard.press('KeyM');
await page.waitForTimeout(250);
await say('map opens');
console.log('fetched twice:', seen.filter((f, i) => seen.indexOf(f) !== i).join(' ') || 'none');
console.log(`at the end: ${files} files, ${Math.round(bytes / 1024)} kB of sound`);
await browser.close();
