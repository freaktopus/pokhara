// Every outfit of the wardrobe in the real game, front and back, on one contact sheet; then the panel itself, opened by
// a click on the person, on a desktop and a phone, in both languages.
// Needs a preview server (`npx vite preview`).
// Usage: node tests/perf/wardrobe.mjs <out-prefix> [port] [sheet,panel]
import { mkdirSync, readFileSync } from 'node:fs';
import { dirname } from 'node:path';
import sharp from 'sharp';
import { chromium } from '@playwright/test';
const [out = 'wardrobe', port = '4173', parts = 'sheet,panel'] = process.argv.slice(2);
mkdirSync(dirname(out), { recursive: true });
const { outfits } = JSON.parse(readFileSync(new URL('../../content/wardrobe.json', import.meta.url), 'utf8'));
const browser = await chromium.launch({ executablePath: process.env.CHROME ?? '/usr/bin/google-chrome-stable', args: ['--host-resolver-rules=MAP localhost:7810 127.0.0.1:1', '--use-angle=gl-egl', '--ignore-gpu-blocklist'] });
async function start(viewport, lang, touch = false) {
  const page = await (await browser.newContext({ viewport, hasTouch: touch, isMobile: touch })).newPage();
  page.on('pageerror', (e) => console.log('pageerror:', String(e).slice(0, 300)));
  page.on('console', (m) => (m.type() === 'error' || /panicked/.test(m.text())) && !/WebSocket|ERR_CONNECTION/.test(m.text()) && console.log('console:', m.text().slice(0, 600)));
  await page.addInitScript((l) => localStorage.setItem('saptara.lang', l), lang);
  await page.goto(`http://localhost:${port}/`);
  await page.waitForFunction(() => window.__saptara?.landing && !document.querySelector('.landing.is-loading'), null, { timeout: 120_000 });
  await page.locator('.pin[data-city="pokhara"] .pin-dot').dispatchEvent('click');
  await page.waitForFunction(() => window.__saptara?.landing.idle(), null, { timeout: 240_000 });
  await page.locator('.enter-play').dispatchEvent('click');
  await page.locator('.areas-starts button').first().dispatchEvent('click', undefined, { timeout: 180_000 });
  await page.waitForFunction(() => window.__saptaraGame?.state()[1] > 0, null, { timeout: 300_000 });
  await page.waitForTimeout(6000);
  await page.locator('#saptara-game').focus();
  await page.keyboard.press('KeyF');
  await page.waitForTimeout(1500);
  return page;
}
const call = (page, fn, ...a) => page.evaluate(async ([fn, a]) => { const r = (await import(new URL('engine/saptara.js', document.baseURI).href))[fn](...a.map((x) => (Array.isArray(x) ? new Float32Array(x) : x))); return r && [...r]; }, [fn, a]);
if (parts.includes('sheet')) {
  const page = await start({ width: 1280, height: 720 }, 'en');
  await page.evaluate(() => window.__saptaraGame.sky(11, 1));
  const [W, H] = [250, 520];
  const tiles = [];
  const clip = { x: 515, y: 100, width: W, height: H };
  for (const [i, o] of outfits.entries()) {
    await call(page, 'wear', i, i % 6, (i * 3) % 7, outfits[i].en.startsWith('Lungi and') ? 2 : 0, 0);
    for (const [k, turn] of [Math.PI * 0.9, 0.15].entries()) {
      const [x, y, z, , h] = await page.evaluate(() => window.__saptaraGame.state());
      const a = h + turn; // where the camera stands: behind them at 0
      await call(page, 'look', [x + Math.sin(a) * 2.9, y + 1.25, z + Math.cos(a) * 2.9, x, y + 0.9, z]);
      await page.waitForTimeout(700);
      const label = `<svg width="${W}" height="24"><rect width="${W}" height="24" fill="#111"/><text x="4" y="17" font-size="13" fill="#fff">${i} ${o.of ? o.of.en + ': ' : ''}${o.en}</text></svg>`;
      tiles.push({ left: ((i % 6) * 2 + k) * W, top: Math.floor(i / 6) * H, input: await sharp(await page.screenshot({ clip })).composite([{ input: Buffer.from(label), top: H - 24, left: 0 }]).png().toBuffer() });
    }
  }
  // Six other players in looks they chose, as the server's messages hand them over, and one who changes.
  const [x, y, z, , h] = await page.evaluate(() => window.__saptaraGame.state());
  const [f, r] = [[-Math.sin(h), -Math.cos(h)], [Math.cos(h), -Math.sin(h)]];
  const others = [11, 12, 13, 15, 17, 19].map((o, k) => [100 + k, x + f[0] * 5 + r[0] * (k - 2.5) * 0.9, y, z + f[1] * 5 + r[1] * (k - 2.5) * 0.9, h + Math.PI, 3, 0, k === 2 ? 2 : 0]);
  await call(page, 'set_looks', [11, 12, 13, 15, 17, 19].flatMap((o, k) => [100 + k, o, k % 6, k % 7, 0, 0]));
  for (let k = 0; k < 15; k++) await call(page, 'set_others', others.flat()), await page.waitForTimeout(100);
  await page.screenshot({ path: `${out}-others.png` });
  await call(page, 'set_looks', [11, 12, 13, 15, 17, 20].flatMap((o, k) => [100 + k, o, k % 6, k % 7, 0, 0]));
  for (let k = 0; k < 15; k++) await call(page, 'set_others', others.flat()), await page.waitForTimeout(100);
  await page.screenshot({ path: `${out}-changed.png` });
  await sharp({ create: { width: 12 * W, height: Math.ceil(outfits.length / 6) * H, channels: 3, background: '#222' } }).composite(tiles).jpeg({ quality: 88 }).toFile(`${out}-sheet.jpg`);
  await page.context().close();
}
if (parts.includes('panel')) {
  for (const [name, size, lang, touch] of [['desktop', { width: 1280, height: 720 }, 'en', false], ['phone', { width: 390, height: 780 }, 'ne', true]]) {
    const page = await start(size, lang, touch);
    const [l, t, r, b] = await call(page, 'player_on_screen');
    const at = [(l + r) / 2, (t + b) / 2];
    await (touch ? page.touchscreen.tap(...at) : page.mouse.click(...at));
    await page.waitForTimeout(800);
    console.log(name, 'opened by the person at', at.map(Math.round), await page.locator('.wardrobe').isVisible());
    // Every button is on top where it is drawn, and turning turns them.
    const covered = () => page.evaluate(() => [...document.querySelectorAll('.wardrobe button')].filter((b) => { const r = b.getBoundingClientRect(); return document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2) !== b || r.right > innerWidth || r.bottom > innerHeight || r.width < 44 || r.height < 44; }).map((b) => b.getAttribute('aria-label') ?? b.textContent));
    console.log(name, 'buttons covered, cut off or under 44 px:', await covered());
    await page.screenshot({ path: `${out}-${name}-open.png` });
    const turnTo = await page.locator('[data-turn="1"]').boundingBox();
    const [tx, ty] = [turnTo.x + turnTo.width / 2, turnTo.y + turnTo.height / 2];
    if (touch) await page.touchscreen.tap(tx, ty);
    else { await page.mouse.move(tx, ty); await page.mouse.down(); await page.waitForTimeout(700); await page.mouse.up(); }
    await page.waitForTimeout(500);
    await page.screenshot({ path: `${out}-${name}-turned.png` });
    await page.locator('.wardrobe input:checked').last().focus();
    await page.keyboard.press('ArrowDown'); // the next outfit
    await page.waitForTimeout(900);
    console.log(name, 'arrow key chose', await page.evaluate(() => localStorage.getItem('saptara.look')));
    await page.locator('.wardrobe label', { hasText: lang === 'ne' ? 'गुरुङ' : 'Gurung' }).first().click();
    await page.waitForTimeout(1200);
    await page.screenshot({ path: `${out}-${name}.png` });
    console.log(name, 'click chose', await page.evaluate(() => localStorage.getItem('saptara.look')));
    await page.keyboard.press('Escape');
    console.log(name, 'closed by Escape', !(await page.locator('.wardrobe').isVisible()));
    await page.keyboard.press('KeyO');
    console.log(name, 'opened by O', await page.locator('.wardrobe').isVisible());
    await (touch ? page.locator('.wardrobe-done').tap() : page.locator('.wardrobe-done').click());
    console.log(name, 'closed by Done', !(await page.locator('.wardrobe').isVisible()));
    await page.context().close();
  }
}
await browser.close();
