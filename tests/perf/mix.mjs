// What the speakers get, all of the page's audio contexts together, recorded without loss in scenes of about ten seconds.
// Needs a preview server (`npx vite preview`).
// Usage: node tests/perf/mix.mjs <out-prefix> [port] [scenes]   scenes: front,maya,ride,quiet,ghat,night,hatch,electric,coupe,tourer
// Writes <out>-<scene>.wav, and <out>-<scene>-voice.wav where somebody speaks (the voice alone, as loud as in the mix).
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { chromium } from '@playwright/test';
const [out = 'mix', port = '4173', which = 'front,ride,quiet'] = process.argv.slice(2);
const scenes = which.split(',');
const browser = await chromium.launch({
  executablePath: process.env.CHROME ?? '/usr/bin/google-chrome-stable',
  args: ['--host-resolver-rules=MAP localhost:7810 127.0.0.1:1', '--use-angle=gl-egl', '--ignore-gpu-blocklist', '--autoplay-policy=no-user-gesture-required', '--mute-audio'],
});
const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
page.on('pageerror', (e) => console.log('pageerror:', String(e).slice(0, 300)));
await page.routeWebSocket(/:7810/, (ws) => ws.close());
await page.addInitScript(() => {
  const connect = AudioNode.prototype.connect, Own = AudioContext, start = AudioBufferSourceNode.prototype.start;
  let rec = null;
  window.tapes = {};
  window.shots = []; // every short sound that starts: when, and how long its recording is
  const tape = (name) => {
    rec ??= new Own({ sampleRate: 48000 });
    if (window.tapes[name]) return window.tapes[name].in;
    const to = new MediaStreamAudioDestinationNode(rec), into = new GainNode(rec), chunks = [];
    connect.call(into, to);
    connect.call(new ConstantSourceNode(rec, { offset: 0 }), into);
    const recorder = new MediaRecorder(to.stream, { mimeType: 'audio/webm;codecs=pcm' });
    recorder.ondataavailable = (e) => chunks.push(e.data);
    recorder.start(1000);
    window.tapes[name] = { in: into, recorder, chunks, from: performance.now() };
    return into;
  };
  const taps = new Map();
  const tap = (ctx, name) => {
    if (!taps.has(ctx)) taps.set(ctx, {});
    return (taps.get(ctx)[name] ??= (() => {
      const mid = new MediaStreamAudioDestinationNode(ctx);
      connect.call(new MediaStreamAudioSourceNode((tape(name), rec), { mediaStream: mid.stream }), tape(name));
      return mid;
    })());
  };
  AudioNode.prototype.connect = function (to, ...rest) {
    if (this.context !== rec && this.context instanceof Own) {
      if (to instanceof AudioDestinationNode) connect.call(this, tap(this.context, 'mix'));
      if (this instanceof PannerNode) connect.call(this, tap(this.context, 'voice'));
    }
    return connect.call(this, to, ...rest);
  };
  AudioBufferSourceNode.prototype.start = function (...a) {
    if (!this.loop && this.buffer) window.shots.push([performance.now(), +this.buffer.duration.toFixed(2)]);
    return start.apply(this, a);
  };
  window.said = [];
  let was = '';
  const watch = () => {
    const el = document.querySelector('.said'), text = el && !el.hidden ? el.querySelector(':lang(ne)').textContent : '';
    if (text !== was) window.said.push([performance.now(), (was = text)]);
    requestAnimationFrame(watch);
  };
  requestAnimationFrame(watch);
});
const now = () => page.evaluate(() => performance.now());
const wait = (ms) => page.waitForTimeout(ms);
const marks = {};
const scene = async (name, play) => {
  if (!scenes.includes(name)) return;
  const from = await now();
  await play();
  marks[name] = [from, await now()];
};
const engine = (fn, ...a) => page.evaluate(async ([fn, a]) => (await import(new URL('engine/saptara.js', document.baseURI).href))[fn](...a), [fn, a]);
await page.goto(`http://localhost:${port}/`);
await page.waitForFunction(() => window.__saptara?.landing && !document.querySelector('.landing.is-loading'), null, { timeout: 120_000 });
await page.mouse.click(640, 200); // the first gesture wakes the sound
const inCity = () => page.waitForFunction(() => window.__saptaraGame?.state()[0] && window.__saptaraGame.state()[6] === 0, null, { timeout: 170_000 });
await wait(scenes.includes('front') ? 5000 : 500);
await scene('front', async () => {
  await wait(3000);
  await page.locator('.enter-play').click({ timeout: 60_000 });
  await inCity();
  await wait(5000);
});
if (!scenes.includes('front')) {
  await page.locator('.enter-play').click({ timeout: 60_000 });
  await inCity();
  await wait(4000);
}
const START = [83.95714, 28.2106]; // Pokhara's `spawn` (content/provinces.json)
const { centre } = JSON.parse(readFileSync('public/landing/pokhara-osm.json', 'utf8')); // the city's origin
const put = async ([lon, lat], heading, vehicle) => {
  await engine('respawn', (lon - centre[0]) * 111320 * Math.cos((28.4 * Math.PI) / 180), (centre[1] - lat) * 110570, heading, vehicle);
  await wait(3000);
  await page.focus('#saptara-game');
};
const press = async (k, ms) => { await page.keyboard.down(k); await wait(ms); await page.keyboard.up(k); };
await page.focus('#saptara-game');
await scene('maya', async () => {
  await put([83.95713, 28.21071], -Math.PI / 2, 0); // on the scooter, its engine running, 12 m in front of her
  await wait(14_000);
  await page.keyboard.press('Digit1'); // a wave
  await wait(5000);
});
await scene('ride', async () => {
  await press('KeyW', 6000);
  await wait(1500);
  await press('Space', 1500);
  await press('KeyH', 400);
  await wait(1000);
});
/** What the page plays between two actions, so a press that answers twice or a silence that isn't one shows by itself. */
const act = async (name, does, ms = 1500) => {
  const from = await now();
  await does();
  await wait(ms);
  const got = await page.evaluate((from) => window.shots.filter(([t]) => t >= from).map(([t, d]) => `${Math.round(t - from)} ms (${d} s)`), from);
  actions.push([name, from, await now()]);
  console.log(`${name}: ${got.length} short sounds ${got.join(', ')}`);
};
const actions = [];
await scene('quiet', async () => {
  await act('map by key', () => page.keyboard.press('m'));
  await act('map stays', () => {}, 1500);
  await act('map closed by its button', () => page.locator('.map-shut').click());
  await act('menu by key', () => page.keyboard.press('Escape'));
  await act('menu stays', () => {}, 1500);
  await act('settings', () => page.locator('.menu-go.is-settings').click());
  await act('volume', () => page.locator('.menu input[type=range]').last().press('ArrowLeft'));
  await act('menu back', () => page.locator('.menu-back').click());
  await act('ride on', () => page.locator('.menu-go.is-main').click());
  const hide = (h) => page.evaluate((h) => {
    Object.defineProperty(document, 'hidden', { configurable: true, get: () => h });
    document.dispatchEvent(new Event('visibilitychange'));
  }, h);
  await act('hidden tab', () => hide(true), 2500);
  await act('back again', () => hide(false), 2000);
});
await scene('ghat', async () => {
  await put([83.955453, 28.207954], 0, 3);
  await wait(9000);
});
await scene('night', async () => {
  await put([83.95713, 28.21071], -Math.PI / 2, 0); // and she speaks in the rain
  await page.evaluate(() => window.__saptaraGame.sky(21, 3));
  await wait(25_000);
  await press('KeyW', 3000);
});
for (const [name, car] of [['hatch', 0], ['electric', 1], ['coupe', 3], ['tourer', 4]]) {
  await scene(name, async () => {
    await page.keyboard.press('Escape'); // the garage is on the pause menu
    await page.locator('.game-garage select').nth(1).selectOption(String(car));
    await page.keyboard.press('Escape');
    await put(START, 0, 1);
    await press('KeyW', 6000);
    await wait(1500);
  });
}
const { tapes, said } = await page.evaluate(async () => {
  const tapes = {};
  for (const [name, t] of Object.entries(window.tapes)) {
    await new Promise((done) => ((t.recorder.onstop = done), t.recorder.stop()));
    const bytes = new Uint8Array(await new Blob(t.chunks).arrayBuffer());
    let text = '';
    for (let k = 0; k < bytes.length; k += 32768) text += String.fromCharCode(...bytes.subarray(k, k + 32768));
    tapes[name] = { from: t.from, webm: btoa(text) };
  }
  return { tapes, said: window.said };
});
await browser.close();
const cut = (tape, from, to, file, af = 'anull') => execFileSync('ffmpeg', ['-v', 'error', '-y', '-i', tape, '-ss', String(from / 1000), '-to', String(to / 1000), '-af', af, '-c:a', 'pcm_f32le', file]);
for (const [name, t] of Object.entries(tapes)) {
  const file = `${out}-${name}.webm`;
  writeFileSync(file, Buffer.from(t.webm, 'base64'));
  for (const [s, [a, b]] of Object.entries(marks)) {
    if (a < t.from) continue;
    if (name === 'mix') cut(file, a - t.from, b - t.from, `${out}-${s}.wav`);
    else cut(file, a - t.from, b - t.from, `${out}-${s}-voice.wav`, 'volume=0.84');
  }
}
writeFileSync(`${out}.json`, JSON.stringify({ marks, actions, tapes: Object.fromEntries(Object.entries(tapes).map(([k, t]) => [k, t.from])), said }, null, 1));
