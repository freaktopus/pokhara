// The sky through the day and its weather over Lakeside, on this machine's real GPU, offline: one frame per place and
// hour, with the frame rate, draw calls and longest frame. Needs a preview server (`npx vite preview`).
// Usage: node tests/perf/sky.mjs <out-prefix> [port] [hours,comma] [places,comma]
//   hours: those of HOURS below (default the contact sheet's first eight), or numbers: 16.5, or 16.5w3 for its weather (set_sky); places: those of PLACES (default its first five)
//   SWEEP=1 also runs the sky from day to night and reports the longest frames; FPS=1 measures 3 s at each stop.
import { existsSync } from 'node:fs';
import { chromium } from '@playwright/test';

const [out = 'sky', port = '4173', hours, places] = process.argv.slice(2);
const HOURS = {
  dawn: [6.6, 1], noon: [11.6, 1], golden: [16.1, 1], dusk: [17.55, 1], night: [20.1, 1], drizzle: [14, 4], rain: [14, 3], after: [15.6, 5],
  sunrise: [6.95, 1], sunset: [17.0, 1], late: [23.5, 1], hazy: [11.6, 2], nightrain: [20.1, 3], nightdrizzle: [20.1, 4], nightafter: [20.1, 5],
};
/** Where to stand (areas.ts), and for some a camera of their own: eye, then what it looks at. */
const PLACES = {
  street: ['lakeside'], // Lakeside Road, the player's own camera
  shore: ['lakeside:boats', [5290, 803, 9310, 5170, 865, 8200]], // over the lake to the range
  sarangkot: ['sarangkot:sarangkot', [4784, 1580, 4826, 4784, 2780, -5174]], // the range from the ridge
  bazaar: ['old-bazaar'],
  airport: ['airport-vnpk:airport'],
  west: ['lakeside:boats', [5170, 803, 9190, 4300, 850, 9640]], // where the sun goes down
  air: ['lakeside', [6790, 1340, 10100, 8610, 840, 7410]],
  lake: ['lakeside', [4900, 1050, 10300, 5200, 800, 8700]],
};
const executablePath = [process.env.CHROME, '/usr/bin/google-chrome-stable', '/opt/google/chrome/chrome'].find((p) => p && existsSync(p));
const browser = await chromium.launch({
  ...(executablePath ? { executablePath } : { channel: 'chromium' }),
  args: ['--host-resolver-rules=MAP localhost:7810 127.0.0.1:1', '--use-angle=gl-egl', '--ignore-gpu-blocklist', ...(process.env.FPS || process.env.SWEEP ? ['--disable-gpu-vsync', '--disable-frame-rate-limit'] : [])],
});
try {
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  page.on('pageerror', (e) => console.log('pageerror:', String(e).slice(0, 400)));
  page.on('console', (m) => ((m.type() === 'error' && !m.text().includes('WebSocket')) || /city: built|panicked|shader/i.test(m.text())) && console.log('console:', m.text().slice(0, 700)));
  await page.addInitScript(() => {
    localStorage.setItem('saptara.sky', '{"hour":"golden","air":"clear"}');
    const gl = WebGL2RenderingContext.prototype;
    let calls = 0;
    for (const method of ['drawArrays', 'drawArraysInstanced', 'drawElements', 'drawElementsInstanced']) {
      const draw = gl[method];
      gl[method] = function (...args) {
        if (this.canvas.id === 'saptara-game') calls++;
        return draw.apply(this, args);
      };
    }
    window.samples = [];
    const frame = (t) => {
      if (calls) window.samples.push([t, calls]);
      calls = 0;
      requestAnimationFrame(frame);
    };
    requestAnimationFrame(frame);
  });
  await page.goto(`http://localhost:${port}/`);
  await page.waitForFunction(() => window.__saptara?.landing && !document.querySelector('.landing.is-loading'), null, { timeout: 170_000 });
  await page.locator('.enter-play').dispatchEvent('click'); // straight to Lakeside
  await page.waitForFunction(() => window.__saptaraGame && window.samples.length > 30, null, { timeout: 170_000 });
  await page.waitForTimeout(3000);
  const measure = async (name, ms) => {
    await page.evaluate(() => { window.samples.length = 0; });
    await page.waitForTimeout(ms);
    const rows = await page.evaluate(() => window.samples);
    const gaps = rows.slice(1).map((r, k) => r[0] - rows[k][0]).sort((a, b) => b - a);
    const calls = rows.map((r) => r[1]).sort((a, b) => a - b)[rows.length >> 1];
    console.log(name, 'fps', ((gaps.length * 1000) / gaps.reduce((a, b) => a + b, 0)).toFixed(1), 'calls', calls, 'longest ms', gaps.slice(0, 3).map((g) => g.toFixed(0)).join(' '));
  };
  for (const place of places ? places.split(',') : Object.keys(PLACES).slice(0, 5)) {
    const [jump, pose] = PLACES[place];
    while (!(await page.evaluate((key) => window.__saptaraGame.jump(key), jump))) await page.waitForTimeout(500);
    await page.evaluate(async (pose) => (await import('/engine/saptara.js')).look(new Float32Array(pose ?? [])), pose);
    console.log(place, (await page.evaluate(() => window.__saptaraGame.state())).map((v) => v.toFixed(1)).join(' '));
    for (const hour of hours ? hours.split(',') : Object.keys(HOURS).slice(0, 8)) {
      await page.evaluate(([h, w]) => window.__saptaraGame.sky(h, w), HOURS[hour] ?? [...hour.split('w'), 1].slice(0, 2).map(Number));
      await page.waitForTimeout(process.env.SETTLE ? +process.env.SETTLE : 5000); // the light map is baked, the air has followed
      if (process.env.FPS) await measure(`${place} ${hour}`, 3000);
      await page.screenshot({ path: `${out}-${place}-${hour}.png`, timeout: 150_000 });
    }
  }
  if (process.env.SWEEP) {
    for (const [h, w] of [[11.6, 1], [20.1, 1], [6.95, 3], [15.55, 1]]) {
      await page.evaluate(([h, w]) => window.__saptaraGame.sky(h, w), [h, w]);
      await measure(`running to ${h}`, 5000);
    }
  }
} finally {
  await browser.close();
}
