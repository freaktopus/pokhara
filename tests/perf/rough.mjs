// Bad days, played on dist/: node tests/perf/rough.mjs [slow] [lost] [hidden] [none] [weak]   (all five when none is named)
//   slow: 3G whose line breaks under four files; the bar only grows, and the second visit takes what the first one has
//   lost: the graphics context goes away mid-ride   hidden: the tab is away for a while   none: no WebGL 2
//   weak: a processor a tenth as fast; the game never draws less than the player picked, it only says where to pick
import { chromium } from '@playwright/test';
import { serve } from './serve.mjs';

const names = process.argv.slice(2);
const browser = await chromium.launch({ executablePath: process.env.CHROME ?? '/usr/bin/google-chrome-stable', args: ['--host-resolver-rules=MAP localhost:7810 127.0.0.1:1', '--use-angle=gl-egl', '--ignore-gpu-blocklist'] });
let failed = false;
const expect = (ok, what) => {
  failed ||= !ok;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`);
};
const map = async (page, url) => {
  await page.goto(url);
  await page.waitForFunction(() => window.__saptara?.landing && !document.querySelector('.landing.is-loading'), null, { timeout: 240_000 });
};
// A tested page downloads nothing until Play is pressed; then it rides as soon as everything is here.
const enter = (page) => page.locator('.enter-play').dispatchEvent('click');
const ready = (page) => page.waitForFunction(() => document.querySelector('.where').getAttribute('aria-valuenow') === '100', null, { timeout: 400_000, polling: 250 });
const riding = (page) => page.waitForFunction(() => window.__saptaraGame?.state()[1] > 0, null, { timeout: 120_000 });

const days = {
  async slow(context, page) {
    const broken = new Set();
    // Every fourth engine piece and the city's streets break off half-way, once each.
    const cut = (path, n) => (n === 0 && /engine\/.*-(3|7|11)\.wasm$|osm\.json$/.test(path) ? (broken.add(path), 60_000) : undefined);
    const server = await serve('dist', { cut });
    try {
      await map(page, server.url);
      Object.assign(server.options, { rate: 200_000, latency: 400 }); // 1.6 Mbit/s once the map is up
      const before = server.log.length;
      await enter(page);
      const seen = [];
      const watch = setInterval(async () => seen.push(await page.evaluate(() => Number(document.querySelector('.where').getAttribute('aria-valuenow'))).catch(() => NaN)), 500);
      const began = Date.now();
      await ready(page);
      clearInterval(watch);
      const steps = [...new Set(seen)];
      console.log(`     ready after ${Math.round((Date.now() - began) / 1000)} s, bar at ${steps.join(' ')}`);
      expect(broken.size === 4, `the line broke under ${broken.size} files`);
      expect(steps.length > 15, `the bar moved in ${steps.length} steps`);
      expect(steps.every((p, k) => !k || p >= steps[k - 1] - 3), 'the bar never fell back by more than a broken piece');
      const engine = server.log.slice(before).filter((e) => /\.wasm$/.test(e.path));
      expect(engine.length - new Set(engine.map((e) => e.path)).size === 3, `${engine.length} engine downloads: only the broken pieces came twice`);
      const second = server.log.length;
      server.options.rate = Infinity;
      await map(page, server.url);
      await enter(page);
      await ready(page);
      expect(!server.log.slice(second).some((e) => /\.wasm$/.test(e.path)), 'a second visit downloads no engine');
      await riding(page);
      expect(true, 'and rides');
    } finally {
      await server.close();
    }
  },
  async lost(context, page, server) {
    // Kept from the engine's own canvas, so the loss is the real event.
    await page.addInitScript(() => {
      const get = HTMLCanvasElement.prototype.getContext;
      HTMLCanvasElement.prototype.getContext = function (...a) {
        const c = get.apply(this, a);
        if (this.id === 'saptara-game' && c) window.gameGl = c;
        return c;
      };
    });
    await map(page, server.url);
    await enter(page);
    await ready(page);
    await riding(page);
    await page.evaluate(() => window.gameGl.getExtension('WEBGL_lose_context').loseContext());
    await page.locator('.game-stub h2').waitFor({ timeout: 10_000 });
    expect(true, `it says: ${await page.locator('.game-stub h2').textContent()}`);
    await page.locator('.game-stub button').click();
    await page.waitForFunction(() => window.__saptara?.landing && !document.querySelector('.game-stub'), null, { timeout: 60_000 });
    expect(true, 'its button starts the page again');
  },
  async hidden(context, page, server) {
    await map(page, server.url);
    await enter(page);
    await ready(page);
    await riding(page);
    await page.waitForTimeout(3000);
    const at = await page.evaluate(() => window.__saptaraGame.state());
    // Frozen as a background tab is: no frames, no timers.
    const cdp = await context.newCDPSession(page);
    await cdp.send('Page.setWebLifecycleState', { state: 'frozen' });
    await new Promise((r) => setTimeout(r, Number(process.env.AWAY ?? 60) * 1000));
    await cdp.send('Page.setWebLifecycleState', { state: 'active' });
    await page.waitForTimeout(3000);
    const then = await page.evaluate(() => window.__saptaraGame.state());
    expect(Math.hypot(then[0] - at[0], then[1] - at[1], then[2] - at[2]) < 3, 'the scooter stands where it stood');
    await page.locator('#saptara-game').focus();
    await page.keyboard.down('KeyW');
    await page.waitForTimeout(3000);
    await page.keyboard.up('KeyW');
    const on = await page.evaluate(() => window.__saptaraGame.state());
    expect(Math.hypot(on[0] - then[0], on[2] - then[2]) > 3, 'and rides on');
  },
  async weak(context, page, server) {
    await page.addInitScript(() => {
      const gl = WebGL2RenderingContext.prototype;
      let tris = 0;
      Object.assign(window, { frames: [], made: [] });
      const on = (name, f) => {
        const real = gl[name];
        gl[name] = function (...a) {
          if (this.canvas.id === 'saptara-game') f(a);
          return real.apply(this, a);
        };
      };
      for (const [name, n] of [['drawElements', 1], ['drawArrays', 2]]) {
        on(name, (a) => (tris += a[n] / 3));
        on(`${name}Instanced`, (a) => (tris += (a[n] / 3) * a.at(-1)));
      }
      // The picture, its edge samples, the shadow map and every texture: drawing with less of any makes a new one.
      for (const name of ['renderbufferStorage', 'renderbufferStorageMultisample', 'texStorage2D', 'texStorage3D', 'texImage2D']) on(name, (a) => window.made.push([name, ...a.filter(Number.isFinite)].join(' ')));
      const frame = (t) => {
        if (tris) window.frames.push([t, tris]);
        tris = 0;
        requestAnimationFrame(frame);
      };
      requestAnimationFrame(frame);
    });
    await map(page, server.url);
    await enter(page);
    await ready(page);
    await riding(page);
    // Always the same view over the valley, so only the quality can change what is in it.
    await page.evaluate(async () => (await import(new URL('engine/saptara.js', document.baseURI).href)).look(new Float32Array([4784, 1630, 4910, 7300, 850, 9040])));
    await page.waitForTimeout(8000); // the far blocks go up one a frame
    const cdp = await context.newCDPSession(page);
    const spell = async (seconds) => {
      await page.evaluate(() => (window.frames.length = window.made.length = 0));
      await page.waitForTimeout(seconds * 1000);
      return page.evaluate(() => {
        const f = window.frames, c = document.querySelector('#saptara-game'), mid = f.map((x) => x[1]).sort((a, b) => a - b)[f.length >> 1];
        return { fps: (1000 * (f.length - 1)) / (f.at(-1)[0] - f[0][0]), tris: Math.round(mid), made: window.made, size: `${c.width}x${c.height}`, level: document.querySelector('.game').dataset.quality, stored: localStorage.getItem('saptara.quality') };
      });
    };
    for (const level of ['high', 'medium', 'low']) {
      if (level !== 'high') {
        await page.locator('.game-gear').click();
        await page.locator(`.menu label:has([value="${level}"])`).click();
        await page.locator('.game-gear').click();
        await page.waitForTimeout(3000);
      }
      const before = await spell(3);
      await cdp.send('Emulation.setCPUThrottlingRate', { rate: 10 });
      const after = await spell(level === 'high' ? 32 : 12);
      await cdp.send('Emulation.setCPUThrottlingRate', { rate: 1 });
      expect(after.fps < 20, `${level}: slowed from ${before.fps.toFixed()} to ${after.fps.toFixed(1)} frames a second`);
      expect(after.level === level && after.stored === (level === 'high' ? null : level), `${level}: the setting is still ${after.level}`);
      expect(after.size === before.size && !after.made.length, `${level}: still ${after.size} pixels, and no picture, shadow map or texture was made anew${after.made.length ? `: ${after.made.slice(0, 3)}` : ''}`);
      expect(Math.abs(after.tris / before.tris - 1) < 0.03, `${level}: ${before.tris} triangles before, ${after.tris} while slow`);
      if (level === 'high') expect(await page.locator('.game-slow').isVisible(), `it only says: ${await page.locator('.game-slow p').textContent()}`);
    }
  },
  async none(context, page, server) {
    const before = server.log.length;
    await page.addInitScript(() => {
      const get = HTMLCanvasElement.prototype.getContext;
      HTMLCanvasElement.prototype.getContext = function (kind, ...a) {
        return /webgl/.test(kind) ? null : get.call(this, kind, ...a);
      };
    });
    await map(page, server.url);
    await enter(page);
    await ready(page);
    await page.locator('.game-stub h2').waitFor({ timeout: 10_000 });
    expect(!server.log.slice(before).some((e) => /\.wasm$/.test(e.path)), `no engine download, and it says: ${await page.locator('.game-stub h2').textContent()}`);
  },
};

const server = await serve('dist');
try {
  for (const name of names.length ? names : Object.keys(days)) {
    console.log(name);
    const context = await browser.newContext({ viewport: { width: 1280, height: 720 } });
    const page = await context.newPage();
    page.on('pageerror', (e) => expect(false, `page error: ${e.message.slice(0, 200)}`));
    await days[name](context, page, server).catch((e) => expect(false, e.message.slice(0, 400)));
    if (process.env.SHOT) await page.screenshot({ path: `${process.env.SHOT}/rough-${name}.png` }).catch(() => {});
    await context.close();
  }
} finally {
  await browser.close();
  await server.close();
}
process.exitCode = failed ? 1 : 0;
