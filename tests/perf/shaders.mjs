// Records the shader programs the engine makes at the start of the story, for src/core/warm.ts to make ahead of it.
// After every engine build:
//   npx vite build && node tests/perf/shaders.mjs         writes public/engine/shaders.json, and the same into dist/
import { existsSync, writeFileSync } from 'node:fs';
import { gzipSync } from 'node:zlib';
import { chromium } from '@playwright/test';
import { serve } from './serve.mjs';
const server = await serve('dist');
const executablePath = [process.env.CHROME, '/usr/bin/google-chrome-stable', '/opt/google/chrome/chrome'].find((p) => p && existsSync(p));
const browser = await chromium.launch({ ...(executablePath ? { executablePath } : { channel: 'chromium' }), args: ['--host-resolver-rules=MAP localhost:7810 127.0.0.1:1', '--use-angle=gl-egl', '--ignore-gpu-blocklist'] });
const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
await page.route('**/engine/shaders.json', (r) => r.abort());
await page.addInitScript(() => {
  const G = WebGL2RenderingContext.prototype, source = new Map(), parts = new Map();
  const { shaderSource, attachShader, linkProgram } = G;
  window.__made = [];
  G.shaderSource = function (s, text) { source.set(s, text); shaderSource.call(this, s, text); };
  G.attachShader = function (p, s) { parts.set(p, [...(parts.get(p) ?? []), s]); attachShader.call(this, p, s); };
  G.linkProgram = function (p) {
    const one = (type) => source.get(parts.get(p).find((s) => this.getShaderParameter(s, this.SHADER_TYPE) === type));
    if (this.canvas.closest?.('#saptara-game') || this.canvas.id === 'saptara-game') window.__made.push([one(this.VERTEX_SHADER), one(this.FRAGMENT_SHADER)]);
    linkProgram.call(this, p);
  };
});
await page.goto(server.url);
await page.waitForFunction(() => window.__saptara?.landing && !document.querySelector('.landing.is-loading'), null, { timeout: 60_000 });
await page.locator('.enter-play').click();
await page.waitForFunction(() => window.__saptaraGame?.state()[6] === 0, null, { timeout: 120_000 });
// Until nothing new has been made for a while: a busy computer takes longer over the first pictures.
for (let n = -1, calm = 0; calm < 6; ) {
  await page.waitForTimeout(1000);
  const now = await page.evaluate(() => window.__made.length);
  calm = now === n ? calm + 1 : 0;
  n = now;
}
const made = await page.evaluate(() => window.__made);
await browser.close();
await server.close();
const shaders = [...new Set(made.flat())];
const programs = [...new Set(made.map((p) => p.map((s) => shaders.indexOf(s)).join()))].map((p) => p.split(',').map(Number));
if (programs.length < 10) throw new Error(`only ${programs.length} programs seen`);
const text = JSON.stringify({ shaders, programs });
for (const dir of ['public', 'dist']) writeFileSync(`${dir}/engine/shaders.json`, text);
console.log(`${programs.length} programs of ${shaders.length} shaders, ${(gzipSync(text).length / 1000).toFixed(0)} kB compressed`);
