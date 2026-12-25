// Plays a minute in each browser engine and says what broke: node tests/perf/browsers.mjs [chromium firefox webkit] [--shot dir], on dist/
// Headless Firefox and WebKit may draw on the CPU, so this checks that things work, not how fast they are.
import { chromium, firefox, webkit } from '@playwright/test';
import { serve } from './serve.mjs';

const args = process.argv.slice(2);
const shots = args.includes('--shot') ? args.splice(args.indexOf('--shot'), 2)[1] : null;
const names = args;
const server = await serve('dist');
let failed = false;
for (const name of names.length ? names : ['chromium', 'firefox', 'webkit']) {
  let browser;
  const problems = [];
  const facts = {};
  try {
    browser = await { chromium, firefox, webkit }[name].launch(
      name === 'chromium' ? { args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist'] } : name === 'firefox' ? { firefoxUserPrefs: { 'webgl.force-enabled': true } } : {},
    );
    const page = await browser.newPage({ viewport: { width: 1100, height: 640 } });
    page.on('pageerror', (e) => problems.push(`error: ${e.message.slice(0, 300)}`));
    page.on('console', (m) => {
      if (m.type() === 'error' || /panicked|shader error/i.test(m.text())) problems.push(`console: ${m.text().slice(0, 300)}`);
    });
    page.on('requestfailed', (r) => !/7810/.test(r.url()) && problems.push(`failed: ${r.url()} ${r.failure()?.errorText}`));
    await page.addInitScript((q) => q && localStorage.setItem('saptara.quality', q), process.env.QUALITY ?? '');
    // Play alone, even when a world server is running here.
    await page.routeWebSocket(/:7810/, (ws) => ws.close());
    await page.route(/:7810/, (r) => r.abort());
    await page.goto(server.url);
    await page.waitForFunction(() => window.__saptara?.landing && !document.querySelector('.landing.is-loading'), null, { timeout: 120_000 });
    Object.assign(facts, await page.evaluate(async () => {
      const gl = document.createElement('canvas').getContext('webgl2');
      const audio = async (file) => {
        try {
          const b = await (await fetch(file)).arrayBuffer();
          return +(await new OfflineAudioContext(1, 1, 44100).decodeAudioData(b)).duration.toFixed(2);
        } catch (e) {
          return String(e);
        }
      };
      return {
        map: window.__saptara.landing.view,
        gpu: gl && gl.getParameter(gl.getExtension('WEBGL_debug_renderer_info')?.UNMASKED_RENDERER_WEBGL ?? gl.RENDERER),
        missing: gl && ['EXT_texture_filter_anisotropic', 'EXT_color_buffer_float', 'EXT_float_blend', 'OES_texture_float_linear', 'WEBGL_lose_context'].filter((x) => !gl.getExtension(x)),
        texture: gl?.getParameter(gl.MAX_TEXTURE_SIZE),
        opus: await audio('audio/bell.ogg'),
        css: Object.fromEntries(['backdrop-filter: blur(2px)', 'translate: 1px', 'mask: none', 'inset: 0', 'aspect-ratio: 1'].map((c) => [c.split(':')[0], CSS.supports(c)])),
      };
    }));
    if (shots) await page.screenshot({ path: `${shots}/${name}-map.png` });
    await page.locator('.enter-play').dispatchEvent('click'); // straight to Lakeside
    await page.waitForFunction(() => window.__saptaraGame?.state()[1] > 0, null, { timeout: 180_000 });
    await page.waitForTimeout(6000);
    const at = await page.evaluate(() => window.__saptaraGame.state());
    await page.locator('#saptara-game').focus();
    await page.keyboard.down('KeyW');
    await page.waitForTimeout(5000);
    await page.keyboard.up('KeyW');
    const after = await page.evaluate(() => window.__saptaraGame.state());
    facts.rode = +Math.hypot(after[0] - at[0], after[2] - at[2]).toFixed(1);
    if (!(facts.rode > 1)) problems.push('the scooter did not move');
    facts.fps = await page.evaluate(() => new Promise((done) => {
      let n = 0;
      const start = performance.now();
      const f = (t) => (n++, t - start > 3000 ? done(+((n * 1000) / (t - start)).toFixed(1)) : requestAnimationFrame(f));
      requestAnimationFrame(f);
    }));
    if (shots) await page.screenshot({ path: `${shots}/${name}-ride.png` });
    // Back to the map and in again: the map's graphics memory was given up meanwhile.
    await page.locator('#saptara-game').press('Escape');
    await page.locator('.menu-go.is-leave').dispatchEvent('click');
    await page.waitForTimeout(2500);
    if (shots) await page.screenshot({ path: `${shots}/${name}-back.png` });
    await page.locator('.enter-play').dispatchEvent('click');
    await page.waitForTimeout(5000);
    if (shots) await page.screenshot({ path: `${shots}/${name}-again.png` });
  } catch (e) {
    problems.push(`stopped: ${e.message.slice(0, 1200)}`);
  } finally {
    await browser?.close();
  }
  failed ||= problems.length > 0;
  console.log(name, JSON.stringify(facts, null, 1), problems.length ? `\n  ${[...new Set(problems)].join('\n  ')}` : '\n  no problems');
}
await server.close();
process.exitCode = failed ? 1 : 0;
