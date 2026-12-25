// What one ride weighs, and whether it still fits its budget (weight-budget.json). The gate after a merge, about a minute:
//   npx vite build && node tests/perf/weight.mjs                    dist/ on High: PASS or FAIL, and the biggest things in it
//   node tests/perf/weight.mjs --quality low                        the same on Low
//   node tests/perf/weight.mjs --dist /other/dist --no-budget       another build, only its numbers
//   node tests/perf/weight.mjs --cpu 4 · --soft --size 640x360 · --slow-net · --dpr 3 · --shot out.png · --uncapped · --json out.json
// It counts what the game really hands the GPU, so the same build gives nearly the same draw calls, triangles and
// memory on any machine. Frame times are this machine's, only a guide, and never fail the gate.
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { parseArgs } from 'node:util';
import { chromium } from '@playwright/test';
import { serve } from './serve.mjs';

const { values: o } = parseArgs({
  allowNegative: true,
  options: {
    dist: { type: 'string', default: 'dist' }, quality: { type: 'string', default: 'high' }, cpu: { type: 'string', default: '1' },
    size: { type: 'string', default: '1280x720' }, dpr: { type: 'string', default: '1' }, soft: { type: 'boolean' }, 'slow-net': { type: 'boolean' },
    shot: { type: 'string' }, uncapped: { type: 'boolean' }, budget: { type: 'boolean', default: true }, json: { type: 'string' },
  },
});
const BUDGETS = JSON.parse(readFileSync(new URL('./weight-budget.json', import.meta.url), 'utf8'));
const [width, height] = o.size.split('x').map(Number);
const chrome = [process.env.CHROME, '/usr/bin/google-chrome-stable', '/opt/google/chrome/chrome'].find((p) => p && existsSync(p));
const browser = await chromium.launch({
  ...(chrome ? { executablePath: chrome } : { channel: 'chromium' }),
  args: [
    '--host-resolver-rules=MAP localhost:7810 127.0.0.1:1',
    ...(o.soft ? ['--use-angle=swiftshader', '--enable-unsafe-swiftshader'] : ['--use-angle=gl-egl', '--ignore-gpu-blocklist']),
    ...(o.uncapped ? ['--disable-gpu-vsync', '--disable-frame-rate-limit'] : []),
  ],
});
const server = await serve(o.dist);
const MB = (n) => Math.round((n / 1048576) * 10) / 10;
try {
  const context = await browser.newContext({ viewport: { width, height }, deviceScaleFactor: Number(o.dpr) });
  const page = await context.newPage();
  page.on('pageerror', (e) => console.error('page error:', e.message));
  page.on('console', (m) => (/panicked|shader error/i.test(m.text()) || (process.env.LOG && m.text().includes(process.env.LOG))) && console.error(m.text().slice(0, 400)));
  const cdp = await context.newCDPSession(page);
  await cdp.send('Network.enable');
  // What came down the line, by file; the engine's pieces count as one, and so do the map's pictures and each kind of sound.
  let riding = false;
  const asked = new Map(), files = new Map();
  cdp.on('Network.requestWillBeSent', (e) => asked.set(e.requestId, { name: e.request.url.replace(server.url, '').replace(/^engine\/.*wasm$/, 'the engine').replace(/^landing\/tiles\/.*/, 'the map\'s satellite pictures').replace(/^(audio|voices)\/.*/, '$1').slice(0, 80) || 'index.html', later: riding }));
  cdp.on('Network.loadingFinished', (e) => {
    const { name, later } = asked.get(e.requestId) ?? { name: '?', later: riding };
    const f = files.get(name) ?? files.set(name, { bytes: 0, later }).get(name);
    f.bytes += e.encodedDataLength;
  });
  const sent = (later) => [...files.values()].reduce((n, f) => n + (f.later === later ? f.bytes : 0), 0);
  if (o['slow-net']) await cdp.send('Network.emulateNetworkConditions', { offline: false, latency: 150, downloadThroughput: 5e6 / 8, uploadThroughput: 1e6 / 8 });
  if (Number(o.cpu) > 1) await cdp.send('Emulation.setCPUThrottlingRate', { rate: Number(o.cpu) });
  await page.addInitScript((quality) => {
    localStorage.setItem('saptara.quality', quality);
    const gl = WebGL2RenderingContext.prototype;
    // GPU memory: what each live buffer, texture and renderbuffer was given, by canvas.
    const live = (window.gpuLive = new Map());
    const bound = new WeakMap(); // context -> what is bound where
    const at = (c) => bound.get(c) ?? (bound.set(c, { unit: 0 }), bound.get(c));
    const wrap = (name, after) => {
      const f = gl[name];
      gl[name] = function (...a) {
        const r = f.apply(this, a);
        after.call(this, a, r);
        return r;
      };
    };
    const canvasOf = (c) => c.canvas.id || c.canvas.className || 'other';
    const give = (c, object, kind, size, what = '') => object && live.set(object, { canvas: canvasOf(c), kind, size, what });
    wrap('activeTexture', function (a) { at(this).unit = a[0]; });
    wrap('bindBuffer', function (a) { at(this)[a[0]] = a[1]; });
    wrap('bindVertexArray', function (a) { at(this)[this.ELEMENT_ARRAY_BUFFER] = null; });
    wrap('bindRenderbuffer', function (a) { at(this).rb = a[1]; });
    wrap('bindTexture', function (a) { at(this)[`${at(this).unit}:${a[0]}`] = a[1]; });
    wrap('bufferData', function (a) {
      const b = at(this)[a[0]] ?? this.getParameter(a[0] === this.ELEMENT_ARRAY_BUFFER ? this.ELEMENT_ARRAY_BUFFER_BINDING : this.ARRAY_BUFFER_BINDING);
      give(this, b, 'buffer', typeof a[1] === 'number' ? a[1] : (a[1]?.byteLength ?? 0));
    });
    const texel = (c, f) => ({ [c.RGBA16F]: 8, [c.RGBA32F]: 16, [c.R8]: 1, [c.RG8]: 2, [c.R16F]: 2, [c.RG16F]: 4, [c.DEPTH_COMPONENT16]: 2, [c.DEPTH32F_STENCIL8]: 8, [c.RGB8]: 4 })[f] ?? 4;
    const chain = (levels, w, h) => { let n = 0; for (let k = 0; k < levels; k++) n += Math.max(1, w >> k) * Math.max(1, h >> k); return n; };
    const texture = (c, t) => at(c)[`${at(c).unit}:${t}`];
    wrap('texStorage2D', function ([t, levels, f, w, h]) { give(this, texture(this, t), 'texture', chain(levels, w, h) * texel(this, f) * (t === this.TEXTURE_CUBE_MAP ? 6 : 1), `${w}x${h}`); });
    wrap('texStorage3D', function ([t, levels, f, w, h, d]) { give(this, texture(this, t), 'texture', chain(levels, w, h) * texel(this, f) * d, `${w}x${h}x${d}`); });
    wrap('texImage2D', function (a) {
      if (a[1] !== 0) return; // the mips add a third, counted by generateMipmap
      const [w, h] = a.length >= 9 ? [a[3], a[4]] : [a[5]?.width ?? 0, a[5]?.height ?? 0];
      give(this, texture(this, a[0]), 'texture', w * h * texel(this, a[2]));
    });
    wrap('generateMipmap', function (a) { const x = live.get(texture(this, a[0])); if (x && !x.mips) (x.mips = true), (x.size *= 4 / 3); });
    wrap('renderbufferStorageMultisample', function ([, s, f, w, h]) { give(this, at(this).rb, 'target', Math.max(1, s) * w * h * texel(this, f), `${w}x${h} ${s} samples`); });
    wrap('renderbufferStorage', function ([, f, w, h]) { give(this, at(this).rb, 'target', w * h * texel(this, f)); });
    for (const n of ['deleteBuffer', 'deleteTexture', 'deleteRenderbuffer']) wrap(n, (a) => live.delete(a[0]));
    // A context let go (the map's, while the game runs) takes everything with it.
    window.addEventListener('webglcontextlost', (e) => { for (const [k, v] of live) if (v.canvas === (e.target.id || e.target.className || 'other')) live.delete(k); }, true);
    let calls = 0, tris = 0, programs = 0, uploaded = 0, js = 0;
    wrap('linkProgram', function () { this.canvas.id === 'saptara-game' && programs++; });
    for (const n of ['bufferSubData', 'bufferData']) wrap(n, function (a) { const from = a[n === 'bufferData' ? 1 : 2]; if (this.canvas.id === 'saptara-game' && from?.byteLength) uploaded += a[4] ? a[4] * (from.BYTES_PER_ELEMENT ?? 1) : from.byteLength; });
    for (const method of ['drawArrays', 'drawArraysInstanced', 'drawElements', 'drawElementsInstanced']) {
      wrap(method, function (a) {
        if (this.canvas.id !== 'saptara-game') return;
        calls++;
        const n = a[method.includes('Arrays') ? 2 : 1], instances = method.endsWith('Instanced') ? a.at(-1) : 1;
        tris += instances * (a[0] === this.TRIANGLES ? n / 3 : a[0] === this.TRIANGLE_STRIP ? n - 2 : 0);
      });
    }
    window.programs = () => programs;
    window.samples = [];
    const raf = window.requestAnimationFrame.bind(window);
    window.requestAnimationFrame = (f) => raf((t) => { const s = performance.now(); f(t); js += performance.now() - s; });
    const frame = (t) => { if (calls) window.samples.push([t, calls, tris, js, uploaded]); calls = tris = js = uploaded = 0; raf(frame); };
    raf(frame);
  }, o.quality);
  const began = Date.now();
  await page.goto(`${server.url}`);
  await page.waitForFunction(() => window.__saptara?.landing && !document.querySelector('.landing.is-loading'), null, { timeout: 180_000 });
  const landing = Date.now() - began;
  const t = Date.now();
  await page.locator('.enter-play').dispatchEvent('click'); // straight to Lakeside
  await page.waitForFunction(() => window.__saptaraGame && window.samples.some(([, , tris]) => tris > 20_000), null, { timeout: 180_000 });
  const play = Date.now() - t;
  riding = true;
  // The camera is down on the street, the words that covered it are gone and the city has settled.
  await page.waitForFunction(() => !/is-(arriving|landed)/.test(document.documentElement.className), null, { timeout: 60_000 });
  await page.waitForTimeout(4000);
  const root = await browser.newBrowserCDPSession();
  const processes = async (type) => (await root.send('SystemInfo.getProcessInfo')).processInfo.filter((p) => p.type === type);
  const tab = (await processes('renderer')).sort((a, b) => b.cpuTime - a.cpuTime)[0].id;
  // Milliseconds the page's main thread has really run: unlike a frame's length, busy neighbours don't stretch it much.
  const ran = () => { try { return Number(readFileSync(`/proc/${tab}/task/${tab}/schedstat`, 'utf8').split(' ')[0]) / 1e6; } catch { return NaN; } };
  const sample = async (ms = 4000) => {
    await page.evaluate(() => (window.samples.length = 0));
    const before = ran();
    await page.waitForTimeout(ms);
    const spent = ran() - before;
    return page.evaluate((spent) => {
      const cpu = +(spent / window.samples.length).toFixed(1);
      const rows = window.samples.slice(1);
      const at = (i, q) => rows.map((r) => r[i]).sort((a, b) => a - b)[Math.min(rows.length - 1, Math.floor(rows.length * q))];
      const gaps = rows.slice(1).map((r, k) => r[0] - rows[k][0]).sort((a, b) => a - b);
      return { fps: +((1000 * gaps.length) / gaps.reduce((a, b) => a + b, 0)).toFixed(1), median: +gaps[gaps.length >> 1]?.toFixed(1), slowFrame: +gaps[Math.floor(gaps.length * 0.95)]?.toFixed(1), worst: +gaps.at(-1)?.toFixed(1), js: +at(3, 0.5).toFixed(1), cpu, calls: at(1, 0.5), triangles: Math.round(at(2, 0.5)), uploadKB: Math.round(at(4, 0.5) / 1024) };
    }, spent);
  };
  const look = (pose) => page.evaluate(async (p) => (await import(new URL('engine/saptara.js', document.baseURI).href)).look(new Float32Array(p)), pose);
  const views = {};
  // The start as the player sees it, then two fixed looks: down the busy street, and over the whole valley.
  views.start = await sample();
  await look([5419, 803, 9097, 5222, 801, 9122]);
  await page.waitForTimeout(500);
  views.lakeside = await sample(3000);
  await look([4784, 1630, 4910, 7300, 850, 9040]);
  await page.waitForTimeout(500);
  views.valley = await sample(3000);
  await look([]);
  await page.waitForTimeout(500);
  await page.locator('#saptara-game').focus();
  await page.keyboard.down('KeyW');
  await page.waitForTimeout(500);
  const from = await page.evaluate(() => [...window.__saptaraGame.state()]);
  views.riding = await sample();
  const rode = await page.evaluate((a) => { const b = window.__saptaraGame.state(); return Math.hypot(b[0] - a[0], b[2] - a[2]); }, from);
  if (rode < 5) throw new Error(`the ride did not move (${rode.toFixed(1)} m): its numbers would be another standing view's`);
  if (o.shot) await page.screenshot({ path: o.shot });
  await cdp.send('HeapProfiler.collectGarbage');
  const heap = await cdp.send('Runtime.getHeapUsage');
  const gpu = await page.evaluate(() => {
    const sum = {};
    for (const { canvas, kind, size } of window.gpuLive.values()) sum[`${canvas} ${kind}`] = (sum[`${canvas} ${kind}`] ?? 0) + size;
    return sum;
  });
  const largest = await page.evaluate(() => [...window.gpuLive.values()].sort((a, b) => b.size - a.size).slice(0, 16).map((x) => `${(x.size / 1048576).toFixed(1)} ${x.kind} ${x.what}`));
  const wasm = await page.evaluate(async () => (await (await import(new URL('engine/saptara.js', document.baseURI).href)).default()).memory.buffer.byteLength);
  const screen = await page.evaluate(() => { const c = document.querySelector('#saptara-game'); return [c.width, c.height, window.programs()]; });
  const pss = async (type) => Math.max(0, ...(await processes(type)).map((p) => { try { return Number(/^Pss:\s+(\d+)/m.exec(readFileSync(`/proc/${p.id}/smaps_rollup`, 'utf8'))[1]) * 1024; } catch { return 0; } }));
  const gpuTotal = Object.values(gpu).reduce((a, b) => a + b, 0);
  const first = MB(sent(false));
  const heaviest = [...files].filter(([, f]) => !f.later).sort((a, b) => b[1].bytes - a[1].bytes).slice(0, 8).map(([name, f]) => `${MB(f.bytes)} ${name}`);
  const result = {
    quality: o.quality, canvas: `${screen[0]}x${screen[1]}`, programs: screen[2], seconds: { map: landing / 1000, playToRide: play / 1000 },
    downloadMB: { beforeRide: first, afterwards: MB(sent(true)) }, heaviest, views, largest,
    memoryMB: { jsHeap: MB(heap.usedSize), arrayBuffers: MB(heap.backingStorageSize ?? 0), wasm: MB(wasm), gpu: MB(gpuTotal), gpuParts: Object.fromEntries(Object.entries(gpu).map(([k, v]) => [k, MB(v)])), tabProcess: MB(await pss('renderer')), gpuProcess: MB(await pss('GPU')) },
  };
  if (o.json) writeFileSync(o.json, JSON.stringify(result, null, 1));
  const list = (title, rows) => console.log(`\n${title}\n${rows.map((r) => `  ${r}`).join('\n')}`);
  list('Frames on this machine (a guide, not judged)', Object.entries(views).map(([k, v]) => `${k}: ${v.fps} fps, frames ${v.median} ms, slow ones ${v.slowFrame}, the worst ${v.worst}, processor ${v.cpu} ms a frame, ${v.uploadKB} kB uploaded a frame`));
  list(`Seconds: map ${result.seconds.map}, Play to riding ${result.seconds.playToRide}. Processes, MB: tab ${result.memoryMB.tabProcess}, GPU ${result.memoryMB.gpuProcess}. Heaviest downloads before the ride, MB:`, heaviest);
  list('Largest in graphics memory, MB:', largest.slice(0, 8));
  // [what, value, key in the budget]
  const most = (key) => Math.max(...Object.values(views).map((v) => v[key]));
  const where = (key) => Object.entries(views).sort((a, b) => b[1][key] - a[1][key])[0][0];
  const budget = BUDGETS[o.quality];
  const over = [];
  console.log(`\n${o.quality}, ${result.canvas}`);
  for (const [name, value, key] of [
    [`draw calls (${where('calls')})`, most('calls'), 'calls'], [`triangles (${where('triangles')})`, most('triangles'), 'triangles'],
    [`download, MB (${first} of it before the ride)`, MB(sent(false) + sent(true)), 'downloadMB'], ['graphics memory, MB', MB(gpuTotal), 'gpuMB'], ['engine memory, MB', MB(wasm), 'wasmMB'],
    ['page memory, MB', MB(heap.usedSize + (heap.backingStorageSize ?? 0)), 'pageMB'],
  ]) {
    const limit = o.budget ? budget?.[key] : undefined;
    // NaN is over: a number that can't be read must not pass.
    const heavy = limit !== undefined && !(value <= limit);
    if (heavy) over.push(name);
    console.log(`${heavy ? 'OVER' : '    '} ${String(value).padStart(9)}  ${name}${limit === undefined ? '' : `, at most ${limit}`}`);
  }
  if (o.budget && !budget) throw new Error(`weight-budget.json has no budget for ${o.quality}`);
  if (o.budget) {
    console.log(over.length ? `\nFAIL: too heavy: ${over.join('; ')}` : '\nPASS');
    process.exitCode = over.length ? 1 : 0;
  }
} finally {
  await browser.close();
  await server.close();
}
