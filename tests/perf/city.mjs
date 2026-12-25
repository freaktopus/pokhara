// The city's look from fixed spots, in Chromium on this machine's real GPU: Lakeside Road, a side street, a shop
// front, a tree, the shore, the hills, the city from Sarangkot and from the air; then frame rate, draw calls and
// triangles at the Lakeside start. Needs a preview server (`npx vite preview`).
// Usage: node tests/perf/city.mjs <out-prefix> [port] [spot ...]   (no spots: all of them, then the frame rate;
// `fps [spot ...]` measures only, at the start and the spots; a spot "x,z,h,ax,az,ah[,px,pz]" looks from h m above the ground there, the player at px, pz)
// SKY=16.1w1,20.1w3   each spot at these hours and weathers (sky.mjs; default the game's own)
import { existsSync, readFileSync } from 'node:fs';
import { chromium } from '@playwright/test';
import sharp from 'sharp';
import { project } from '../../src/ui/landing/projection.ts';
import terrain from '../../public/landing/terrain.json' with { type: 'json' };

const [out = 'city', port = '4173', ...wanted] = process.argv.slice(2);
/** From [x, z, metres above the ground] to [x, z, metres above the ground], in the ground's metres, and where the player stands if not near the start. */
const SPOTS = {
  road: [5598, 8778, 1.7, 5575, 8850, 1.5],
  road2: [5540, 8990, 1.7, 5490, 9060, 2],
  lane: [5650, 8816, 1.7, 5727, 8797, 1.6],
  park: [5540, 8990, 1.7, 5470, 8980, 4],
  bazaar: [8303, 6596, 1.8, 8215, 6549, 3],
  hillroad: [4682, 5024, 1.8, 4642, 4933, 3],
  far: [5385, 8905, 1.6, 4700, 9500, 90],
  shore: [5440, 8771, 1.8, 5380, 8700, 0.5],
  hills: [5410, 9097, 3, 4600, 9500, 60],
  sarangkot: [4784, 4910, 12, 7300, 9040, 0, 4784, 4827],
  air: [6790, 10100, 500, 8000, 8000, 0],
};
const { lon, lat, height } = terrain.cities.pokhara;
const [x0, z0] = project(lon[0], lat[1]);
const [x1, z1] = project(lon[1], lat[0]);
const grid = await sharp(readFileSync(new URL(`../../public/landing/${height}`, import.meta.url))).raw().toBuffer({ resolveWithObject: true });
const { width: W, height: H, channels: C } = grid.info;
const cell = [((x1 - x0) * 1000) / W, ((z1 - z0) * 1000) / H];
const metres = (i, j) => {
  const k = (Math.min(H - 1, Math.max(0, j)) * W + Math.min(W - 1, Math.max(0, i))) * C;
  return grid.data[k] * 256 + grid.data[k + 1];
};
const ground = (x, z) => {
  const [u, v] = [x / cell[0] - 0.5, z / cell[1] - 0.5];
  const [i, j] = [Math.floor(u), Math.floor(v)];
  const [a, b] = [u - i, v - j];
  return (metres(i, j) * (1 - a) + metres(i + 1, j) * a) * (1 - b) + (metres(i, j + 1) * (1 - a) + metres(i + 1, j + 1) * a) * b;
};
const executablePath = [process.env.CHROME, '/usr/bin/google-chrome-stable', '/opt/google/chrome/chrome'].find((p) => p && existsSync(p));
const browser = await chromium.launch({
  ...(executablePath ? { executablePath } : { channel: 'chromium' }),
  args: ['--host-resolver-rules=MAP localhost:7810 127.0.0.1:1', '--use-angle=gl-egl', '--ignore-gpu-blocklist', '--disable-gpu-vsync', '--disable-frame-rate-limit'],
});
try {
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  page.on('pageerror', (e) => console.error('pageerror', e.message.slice(0, 300)));
  page.on('console', (m) => {
    if ((m.type() === 'error' && !m.text().includes('WebSocket')) || /city: (built|a frame|\d+ far)|shader error|panicked/i.test(m.text())) console.log(m.text().split('color:')[0].slice(0, 600));
  });
  await page.addInitScript(() => {
    const gl = WebGL2RenderingContext.prototype;
    let calls = 0, tris = 0;
    for (const method of ['drawArrays', 'drawArraysInstanced', 'drawElements', 'drawElementsInstanced']) {
      const draw = gl[method];
      const count = method.includes('Arrays') ? 2 : 1;
      gl[method] = function (...args) {
        if (this.canvas.id === 'saptara-game') {
          calls++;
          tris += ((method.endsWith('Instanced') ? args.at(-1) : 1) * args[count]) / 3;
        }
        return draw.apply(this, args);
      };
    }
    window.samples = [];
    const frame = (t) => {
      if (calls) window.samples.push([t, calls, tris]);
      calls = tris = 0;
      requestAnimationFrame(frame);
    };
    requestAnimationFrame(frame);
  });
  await page.goto(`http://localhost:${port}/`);
  await page.waitForFunction(() => window.__saptara?.landing && !document.querySelector('.landing.is-loading'));
  const t = Date.now();
  await page.locator('.enter-play').click({ timeout: 60_000 });
  await page.waitForFunction(() => window.__saptaraGame && window.samples.some(([, , tris]) => tris > 100000), null, { timeout: 120000 });
  console.log('first city frame after', Date.now() - t, 'ms');
  await page.waitForTimeout(2500);
  const measure = async () => {
    await page.evaluate(() => { window.samples.length = 0; });
    await page.waitForTimeout(5000);
    const rows = await page.evaluate(() => window.samples);
    const median = (i) => rows.map((r) => r[i]).sort((a, b) => a - b)[Math.floor(rows.length / 2)];
    console.log('fps', (((rows.length - 1) * 1000) / (rows.at(-1)[0] - rows[0][0])).toFixed(1), 'calls', median(1), 'triangles', Math.round(median(2)));
  };
  const go = async (name) => {
    const s = SPOTS[name] ?? name.split(',').map(Number);
    const [x, z, h, ax, az, ah, px = x, pz = z] = s;
    await page.evaluate(
      async ([view, px, pz]) => {
        const m = await import(new URL('engine/saptara.js', document.baseURI).href);
        const st = m.state();
        if (Math.hypot(st[0] - px, st[2] - pz) > 60) m.respawn(px, pz, 0, 3);
        m.look(new Float32Array(view));
      },
      [[x, ground(x, z) + h, z, ax, ground(ax, az) + ah, az], px, pz],
    );
    await page.waitForTimeout(400);
    await page.waitForFunction(() => window.__saptaraGame.state()[6] === 0, null, { timeout: 60000 });
    await page.waitForTimeout(900);
  };
  if (wanted[0] === 'fps') {
    await measure();
    for (const name of wanted.slice(1)) {
      await go(name);
      console.log(name);
      await measure();
    }
  } else {
    await page.addStyleTag({ content: '.game > :not(.game-view) { visibility: hidden !important }' });
    const names = wanted.length ? wanted : ['start', ...Object.keys(SPOTS)];
    for (const [n, name] of names.entries()) {
      if (name !== 'start') await go(name);
      for (const sky of process.env.SKY?.split(',') ?? ['']) {
        if (sky) {
          await page.evaluate(([h, w]) => window.__saptaraGame.sky(h, w), sky.split('w').map(Number));
          await page.waitForTimeout(5000); // the light map is baked, the air has followed
        }
        await page.screenshot({ path: `${out}-${SPOTS[name] || name === 'start' ? name : `at${n}`}${sky && `-${sky}`}.png` });
      }
    }
    if (!wanted.length) {
      await page.evaluate(async () => {
        const m = await import(new URL('engine/saptara.js', document.baseURI).href);
        m.look(new Float32Array());
      });
      await page.evaluate(() => window.__saptaraGame.jump('lakeside'));
      await page.waitForTimeout(3000);
      await measure();
    }
  }
} finally {
  await browser.close();
}
