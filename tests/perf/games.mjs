// Plays the place games by script on the bench (tests/games/lab.html, `npx vite --port 5231`) and saves frame strips.
// Usage: node tests/perf/games.mjs <baghchal|changa|momo> <out-dir> [port] [width height] [lang]
import { mkdirSync } from 'node:fs';
import { chromium } from '@playwright/test';
const [game, out, port = '5231', w = '1280', h = '720', lang = 'en'] = process.argv.slice(2);
mkdirSync(out, { recursive: true });
const phone = Number(w) < 700;
const browser = await chromium.launch({ channel: 'chrome', args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--autoplay-policy=no-user-gesture-required'] });
const page = await browser.newPage({ viewport: { width: Number(w), height: Number(h) }, hasTouch: phone, isMobile: phone, deviceScaleFactor: phone ? 2 : 1 });
page.on('pageerror', (e) => console.log('pageerror:', String(e).slice(0, 400)));
page.on('console', (m) => m.type() === 'error' && !/WebSocket|404/.test(m.text()) && console.log('console:', m.text().slice(0, 300)));
await page.goto(`http://localhost:${port}/tests/games/lab.html?game=${game}&lang=${lang}`);
await page.waitForSelector('.pg-game.is-on', { timeout: 60_000 });
await page.waitForTimeout(900);
const tag = `${game}-${lang}-${w}`;
let shots = 0;
const shot = (name) => page.screenshot({ path: `${out}/${tag}-${String(shots++).padStart(2, '0')}-${name}.png` });
const PLAY = {
  async baghchal() {
    await shot('start');
    const turn = () => page.locator('.bc-turn b').textContent();
    const mine = () => page.waitForFunction(() => /Your turn|तपाईंको/.test(document.querySelector('.bc-turn b')?.textContent ?? '') || !document.querySelector('.pg-sheet').hidden, null, { timeout: 30_000 });
    // Asks the old man for each move and plays it with the keyboard, as someone learning would.
    const t0 = Date.now();
    for (let k = 0; k < 90; k++) {
      await mine();
      if (await page.locator('.pg-sheet').isVisible()) break;
      const m = await page.evaluate(() => window.__bagh.best());
      await page.evaluate(([a, b]) => window.__bagh.play(a, b), m);
      if ([1, 3, 8, 14, 20, 30].includes(k)) {
        await page.waitForTimeout(190);
        await shot(`move-${k}`);
      }
    }
    await page.waitForTimeout(1500);
    await shot('end');
    console.log(await turn(), await page.locator('.pg-sheet').innerText(), `${Math.round((Date.now() - t0) / 1000)} s`, JSON.stringify(await page.evaluate(() => window.events)));
  },
};
await PLAY[game]();
const fps = await page.evaluate(() => new Promise((done) => { let n = 0; const t = performance.now(); const f = () => (++n, performance.now() - t > 2000 ? done(n / 2) : requestAnimationFrame(f)); f(); }));
console.log(`${tag}: ${fps} frames a second`);
await browser.close();
