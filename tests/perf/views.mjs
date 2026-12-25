// node tests/perf/views.mjs /tmp/pokhara 5210 street shore north lane ridge plane
// Only the test browser overrides spawn. Keep the production data, camera, flight and city builder.
import { existsSync } from 'node:fs';
import { chromium } from '@playwright/test';
import { project } from '../../src/ui/landing/projection.ts';
import terrain from '../../public/landing/terrain.json' with { type: 'json' };

const [out, port = '5210', ...views] = process.argv.slice(2);
const spots = {
  street: null,
  survey: null,
  shore: [83.95534, 28.20773, 1.7],
  north: [83.95705, 28.20562, 0.28],
  lane: [83.960856, 28.209826, 3.08],
  ridge: [83.94885, 28.2456, -2.42],
  plane: [83.981204, 28.20063, 0],
};
const { lon, lat } = terrain.cities.pokhara;
const [west, north] = project(lon[0], lat[1]);
const executablePath = [process.env.CHROME, '/usr/bin/google-chrome-stable', '/opt/google/chrome/chrome'].find((p) => p && existsSync(p));
const browser = await chromium.launch({
  ...(executablePath ? { executablePath } : { channel: 'chromium' }),
  // Exercise offline play even if a development world server is running.
  args: ['--host-resolver-rules=MAP localhost:7810 127.0.0.1:1', '--use-angle=gl-egl', '--ignore-gpu-blocklist', '--disable-gpu-vsync', '--disable-frame-rate-limit'],
});
try {
  for (const view of views.length ? views : Object.keys(spots)) {
    if (!Object.hasOwn(spots, view)) throw new Error(`Unknown spot: ${view}`);
    const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
    page.on('requestfailed', (r) => console.log(r.url(), r.failure()));
    page.on('pageerror', (e) => console.error(e.message));
    page.on('console', (m) => {
      if (m.type() === 'error' || /city:|shader error|panicked/i.test(m.text())) console.log(m.text().split('color:')[0].slice(0, 240));
    });
    if (spots[view]) {
      const [lon, lat, heading] = spots[view];
      const [x, z] = project(lon, lat);
      await page.route('**/engine/saptara.js', async (route) => {
        await route.fulfill({ contentType: 'text/javascript', body: `
          export * from './saptara.js?real';
          export { default } from './saptara.js?real';
          import { load_city as original } from './saptara.js?real';
          export function load_city(...args) { original(...args.slice(0,5), ${(x - west) * 1000}, ${(z - north) * 1000}, ${heading}); }` });
      });
    }
    await page.addInitScript(() => {
      // Count submissions, including shadow and screen passes, not estimates from visibility.
      const gl = WebGL2RenderingContext.prototype;
      let calls = 0, tris = 0;
      for (const method of ['drawArrays', 'drawArraysInstanced', 'drawElements', 'drawElementsInstanced']) {
        const draw = gl[method];
        const count = method.includes('Arrays') ? 2 : 1;
        gl[method] = function (...args) {
          if (this.canvas.id === 'saptara-game') {
            calls++;
            const n = args[count], instances = method.endsWith('Instanced') ? args.at(-1) : 1;
            tris += instances * (args[0] === this.TRIANGLES ? n / 3 : args[0] === this.TRIANGLE_STRIP ? n - 2 : 0);
          }
          return draw.apply(this, args);
        };
      }
      window.samples = [];
      function frame(t) {
        if (calls) window.samples.push([t, calls, tris]);
        calls = tris = 0;
        requestAnimationFrame(frame);
      }
      requestAnimationFrame(frame);
    });
    await page.goto(`http://localhost:${port}/`);
    await page.waitForFunction(() => window.__saptara?.landing && !document.querySelector('.landing.is-loading'));
    const t = Date.now();
    console.log('Play', view);
    await page.locator('.enter-play').dispatchEvent('click'); // straight to Lakeside
    await page.waitForFunction(() => window.__saptaraGame && window.samples.some(([, , tris]) => tris > 100000), null, { timeout: 120000 });
    console.log(view, 'first city frame ms', Date.now() - t, await page.evaluate(() => {
      const gl = document.querySelector('#saptara-game').getContext('webgl2');
      return [gl.drawingBufferWidth, gl.drawingBufferHeight, gl.getParameter(gl.getExtension('WEBGL_debug_renderer_info').UNMASKED_RENDERER_WEBGL)];
    }));
    const shot = (name) => page.screenshot({ path: `${out}-${name}.png` });
    const sample = async (name) => {
      await page.evaluate(() => { window.samples.length = 0; });
      await page.waitForTimeout(3000);
      const rows = await page.evaluate(() => window.samples);
      const median = (i) => rows.map((r) => r[i]).sort((a, b) => a - b)[Math.floor(rows.length / 2)];
      const fps = (rows.length - 1) * 1000 / (rows.at(-1)[0] - rows[0][0]);
      console.log(name, 'fps', fps.toFixed(1), 'median calls', median(1), 'tris', median(2), 'state', await page.evaluate(() => window.__saptaraGame.state()));
    };
    await page.waitForTimeout(1800);
    if (view === 'plane') {
      await page.locator('.social-item[data-k="2"]').click();
      await page.waitForFunction(() => window.__saptaraGame.state()[5] === 2);
      await page.waitForFunction(() => window.__saptaraGame.state()[1] > 950, null, { timeout: 90000 });
    }
    if (view === 'survey' || view === 'street') {
      // Hold the camera through the public screenshot export. These fixed views
      // keep the same light probe and LOD origin as an actual Lakeside start.
      for (const [name, pose] of Object.entries({
        lakeside: [5419, 803, 9097, 5222, 801, 9122],
        peaks: [5290, 804, 9310, 5170, 865, 8200],
        sarangkot: [4784, 1630, 4910, 7300, 850, 9040],
        valley: [6790, 1340, 10100, 8610, 840, 7410],
      })) {
        await page.evaluate(async (pose) => (await import('/engine/saptara.js')).look(new Float32Array(pose)), pose);
        await page.waitForTimeout(550);
        await shot(name);
      }
      await page.evaluate(async () => (await import('/engine/saptara.js')).look(new Float32Array()));
      await page.waitForTimeout(1300);
    }
    await shot(view);
    if (view === 'street' || view === 'plane') await sample(view);
    if (view === 'street') {
      await page.locator('#saptara-game').focus();
      await page.keyboard.down('KeyW');
      await page.waitForTimeout(3000);
      await sample('riding');
      await page.keyboard.up('KeyW');
      await shot('ride');
    }
    await page.close();
  }
} finally {
  await browser.close();
}
