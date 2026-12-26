import { expect, test, type Page } from '@playwright/test';

// Checks the landing page against docs/specs/landing-page.md, and saves screenshots for review.
// Automated visitors see the title at rest and download the ride only on Play, unless the page is opened with ?show.
// The map renders with software WebGL here, so camera moves are slow: tests wait for the view to settle.
const OUT = 'tests/screenshots/__output__';
const GAME_CHUNK = /\/assets\/game-[\w-]+\.js$/;

test.describe.configure({ timeout: 300_000 });

// Offline: a world server running on this machine is kept out, or Play stops at the sign-in.
test.beforeEach(({ page }) => page.routeWebSocket(/:7810/, (ws) => ws.close()));

async function open(page: Page, at = '/') {
  await page.goto(at);
  await page.waitForFunction(() => window.__saptara?.landing, null, { timeout: 90_000 });
  await settle(page);
}

async function openMap(page: Page, at = '/') {
  await open(page, at);
  await page.locator('.to-map').click();
  await expect.poll(() => mode(page), { timeout: 90_000 }).toBe('map');
  await settle(page);
}

const settle = (page: Page) => page.waitForFunction(() => window.__saptara?.landing.idle(), null, { timeout: 240_000 });
const mode = (page: Page) => page.evaluate(() => window.__saptara!.landing.mode());
const star = (page: Page, province: string) => page.locator(`.star[data-province="${province}"]`);
/** From the map into a city: its province's star, then the way down. */
async function goDown(page: Page, province: string) {
  await star(page, province).locator('i').click();
  await page.locator('.region-ride').click();
  await expect.poll(() => mode(page)).toBe('city');
}

function gameRequests(page: Page) {
  const urls: string[] = [];
  // The game chunk and the Rust engine it loads (decision 0016): neither before Play or a city is chosen when automated (R19).
  page.on('request', (r) => (GAME_CHUNK.test(r.url()) || /\/engine\/saptara/.test(r.url())) && urls.push(r.url()));
  return urls;
}

test('opens on the title: the word, the way to the map and one Play, with nothing in the way', async ({ page }) => {
  const requests = gameRequests(page);
  await open(page);
  expect(await mode(page)).toBe('title');
  await expect(page.locator('h1 img')).toHaveAttribute('alt', 'Pokhara');
  await expect(page.locator('.enter-play')).toBeVisible();
  await expect(page.locator('.where')).toHaveText('Pokhara, Nepal');
  expect(requests).toHaveLength(0);
  await expect(page.locator('.credits-text')).toBeHidden();
  await page.locator('.credits-icon').hover();
  await expect(page.locator('.credits-text')).toContainText('OpenStreetMap');
  await expect(page.locator('.credits-text')).toContainText('Ampixa');
  await page.mouse.move(640, 300);
  await page.screenshot({ path: `${OUT}/title.png` });
});

test('one press on Play goes straight to Lakeside, free to move, and the ride comes back to the title', async ({ page }) => {
  test.setTimeout(540_000);
  await open(page);
  await page.keyboard.press('Enter'); // nothing focused: Enter is Play
  await page.waitForFunction(() => window.__saptaraGame, null, { timeout: 240_000 });
  await expect(page.locator('.game')).toHaveClass(/is-on/);
  await expect(page.locator('.veil')).not.toHaveClass(/is-on/, { timeout: 60_000 });
  await expect.poll(() => page.evaluate(() => document.documentElement.className), { timeout: 120_000 }).not.toContain('is-arriving');
  // Nobody speaks first: the ride is the player's straight away.
  await page.keyboard.down('KeyW');
  await expect.poll(() => page.evaluate(() => window.__saptaraGame?.state()[3] ?? 0), { timeout: 240_000 }).toBeGreaterThan(1); // m/s
  await page.keyboard.up('KeyW');
  await expect(page.locator('.game-radar')).toBeVisible();
  await page.screenshot({ path: `${OUT}/game-pokhara.png` });
  // Any spot on the map can be gone to.
  await page.keyboard.press('KeyM');
  await expect(page.locator('.map-chart canvas')).toBeVisible();
  await expect(async () => {
    const chart = (await page.locator('.map-chart canvas').boundingBox())!;
    await page.mouse.click(chart.x + chart.width * 0.8, chart.y + chart.height * 0.3);
    await expect(page.locator('.areas-go')).toBeVisible({ timeout: 1000 });
  }).toPass({ timeout: 30_000 }); // a click in the map's very first frame finds no map yet
  const before = await page.evaluate(() => [...window.__saptaraGame!.state()]);
  await page.screenshot({ path: `${OUT}/map-spot.png` });
  await page.locator('.areas-go').click();
  await expect.poll(() => page.evaluate((a) => { const b = window.__saptaraGame!.state(); return Math.hypot(b[0] - a[0], b[2] - a[2]); }, before), { timeout: 120_000 }).toBeGreaterThan(500);
  await expect(page.locator('.game-map')).toBeHidden({ timeout: 60_000 });
  await page.keyboard.press('Escape'); // the pause menu, and its way out
  await page.locator('.menu-go.is-leave').dispatchEvent('click');
  await expect(page.locator('.landing')).not.toHaveClass(/is-away/);
  expect(await mode(page)).toBe('title');
  await expect(page.locator('.enter-play')).toBeFocused();
});

test('without the film, Play still appears and can be pressed', async ({ page }) => {
  await page.route(/\/landing\/film[\w-]*\.(mp4|webp)$/, (route) => route.abort());
  await page.goto('/?show');
  await expect(page.locator('.enter-play')).toBeEnabled({ timeout: 90_000 });
  await expect(page.locator('.repo')).toHaveAttribute('href', 'https://github.com/freaktopus/pokhara');
  await expect(page.locator('.opening')).toHaveAttribute('poster', /title\.webp$/); // the letters come without the film
});

test('the map shows Nepal with its seven stars, west to east, and Gandaki lit', async ({ page }) => {
  await openMap(page);
  expect(await page.evaluate(() => window.__saptara!.landing.view)).toBe('3d');
  await expect(page.locator('.star span')).toHaveText(['Sudurpashchim', 'Karnali', 'Lumbini', 'Gandaki', 'Bagmati', 'Madhesh', 'Koshi']);
  await expect(page.locator('.star.is-lit')).toContainText('Gandaki');
  await expect(page.locator('.region')).toContainText('Pokhara');
  const { calls } = await page.evaluate(() => window.__saptara!.landing.stats());
  expect(calls).toBeLessThanOrEqual(120); // one per satellite tile in view, plus rivers, roads and landmarks
  await expect(page.locator('canvas.flag')).toBeVisible(); // the flag on the north-western tip
  await page.screenshot({ path: `${OUT}/landing-home.png` });
});

test('zoom is limited and the map moves only as far as the zoom allows', async ({ page }) => {
  test.setTimeout(540_000); // four settles of a software-rendered map, beside other tests
  const requests = gameRequests(page);
  await openMap(page);
  const home = await page.evaluate(() => window.__saptara!.landing.distance());
  const drag = async () => {
    const before = await page.evaluate(() => window.__saptara!.landing.at(84, 28.3));
    await page.mouse.move(640, 330);
    await page.mouse.down();
    await page.mouse.move(440, 400, { steps: 6 });
    await page.mouse.up();
    await settle(page);
    const after = await page.evaluate(() => window.__saptara!.landing.at(84, 28.3));
    return Math.hypot(after.x - before.x, after.y - before.y);
  };
  expect(await drag()).toBeLessThan(10); // zoomed out, the whole country stays framed
  await page.mouse.move(700, 380);
  for (let i = 0; i < 16; i++) await page.mouse.wheel(0, -400);
  await settle(page);
  const zoomed = await page.evaluate(() => window.__saptara!.landing.distance());
  expect(zoomed).toBeLessThan(home * 0.8);
  expect(zoomed).toBeGreaterThan(home * 0.6); // and no further: beyond this, you choose a province
  expect(await drag()).toBeGreaterThan(40);
  for (let i = 0; i < 16; i++) await page.mouse.wheel(0, 400);
  await settle(page);
  expect(await page.evaluate(() => window.__saptara!.landing.distance())).toBeLessThanOrEqual(home * 1.001);
  expect(requests).toHaveLength(0);
});

test('every province can be pressed; one without a ride tells what it is known for', async ({ page }) => {
  test.setTimeout(540_000);
  const requests = gameRequests(page);
  await openMap(page);
  for (const id of ['sudurpashchim', 'karnali', 'lumbini', 'gandaki', 'bagmati', 'madhesh', 'koshi']) await expect(star(page, id)).toBeEnabled();
  const k = await page.evaluate(() => window.__saptara!.landing.at(82.3, 29.2)); // Karnali
  await page.mouse.move(k.x, k.y);
  await page.mouse.click(k.x, k.y);
  await expect.poll(() => mode(page)).toBe('province');
  await expect(page.locator('.region')).toContainText('Karnali');
  await expect(page.locator('.region-status')).not.toBeEmpty();
  await expect(page.locator('.region-ride')).toBeHidden();
  await settle(page);
  await page.screenshot({ path: `${OUT}/landing-province-karnali.png` });
  expect(requests).toHaveLength(0);
});

test('a click on Gandaki frames it, the way down leads to Pokhara, and another start can be chosen there', async ({ page }) => {
  test.setTimeout(540_000);
  await openMap(page);
  const g = await page.evaluate(() => window.__saptara!.landing.at(84.3, 28.0)); // Gandaki, away from its star
  await page.mouse.move(g.x, g.y);
  await expect(page.locator('.stage')).toHaveClass(/is-pointer/);
  await page.mouse.click(g.x, g.y);
  await expect.poll(() => mode(page)).toBe('province');
  await expect(page.locator('.region')).toContainText('Gandaki Province');
  await settle(page);
  await page.screenshot({ path: `${OUT}/landing-province-gandaki.png` });
  await page.locator('.region-ride').click();
  await expect.poll(() => mode(page)).toBe('city');
  await expect(page.locator('.enter-title')).toHaveText('Pokhara');
  await expect(page.locator('.enter-tip-text')).not.toBeEmpty();
  await expect(page.locator('.enter-play')).toBeVisible();
  await settle(page);
  expect(await page.evaluate(() => window.__saptara!.landing.distance())).toBeLessThan(40); // over the city
  await page.screenshot({ path: `${OUT}/landing-city-pokhara.png` });
  await page.locator('.enter-start').click();
  const lakeside = page.locator('.areas-starts button').first();
  await expect(lakeside).toHaveText('Lakeside', { timeout: 120_000 });
  await page.keyboard.press('Escape');
  await expect(lakeside).toBeHidden();
  expect(await mode(page)).toBe('city');
});

test('a city view lights its famous places one by one, each with a card and photo', async ({ page }) => {
  test.setTimeout(900_000); // the live show needs every frame, which software rendering makes slow
  await page.goto('/?show');
  await page.waitForFunction(() => window.__saptara?.landing, null, { timeout: 90_000 });
  await page.locator('.to-map').click();
  await expect.poll(() => mode(page), { timeout: 90_000 }).toBe('map');
  await goDown(page, 'gandaki');
  await page.waitForFunction(() => window.__saptara!.landing.showing() !== '', null, { timeout: 600_000 });
  const first = await page.evaluate(() => window.__saptara!.landing.showing());
  await expect(page.locator('.place-card')).toContainText(first, { timeout: 120_000 });
  await expect(page.locator('.place-photo')).toHaveAttribute('src', /places\/.+\.webp$/);
  await expect(page.locator('.place-credit')).toContainText('CC');
  await page.screenshot({ path: `${OUT}/landing-city-show.png` });
});

test('keyboard alone: the map, a province, a city and back out again', async ({ page }) => {
  test.setTimeout(540_000);
  await open(page);
  await page.keyboard.press('Tab');
  await expect(page.locator('.to-map')).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(star(page, 'gandaki')).toBeFocused({ timeout: 90_000 });
  await expect(star(page, 'gandaki')).toHaveAttribute('aria-label', /Pokhara/);
  await page.keyboard.press('Enter');
  await expect(page.locator('.region-ride')).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.locator('.enter-title')).toHaveText('Pokhara');
  await expect(page.locator('.enter-play')).toBeFocused();
  await page.keyboard.press('Escape');
  await expect.poll(() => mode(page)).toBe('map');
  await expect(star(page, 'gandaki')).toBeFocused();
  await page.keyboard.press('Escape');
  await expect.poll(() => mode(page)).toBe('title');
  await expect(page.locator('.to-map')).toBeFocused();
});

test('with reduced motion, the camera jumps to the city instead of flying', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await openMap(page);
  await goDown(page, 'gandaki');
  await expect.poll(() => page.evaluate(() => window.__saptara!.landing.distance()), { timeout: 5_000 }).toBeLessThan(40);
});

test('falls back to a flat map with the same stars and clicks when WebGL fails', async ({ page }) => {
  await page.addInitScript(() => {
    const getContext = HTMLCanvasElement.prototype.getContext;
    // @ts-expect-error: test-only override that refuses WebGL
    HTMLCanvasElement.prototype.getContext = function (type: string, ...rest: unknown[]) {
      return type.startsWith('webgl') ? null : getContext.call(this, type as '2d', ...(rest as []));
    };
  });
  await open(page);
  await expect(page.locator('.logo')).toBeVisible();
  await page.screenshot({ path: `${OUT}/title-no-webgl.png` });
  await page.locator('.to-map').click();
  await expect.poll(() => mode(page)).toBe('map');
  expect(await page.evaluate(() => window.__saptara!.landing.view)).toBe('2d');
  await expect(page.locator('svg.map2d .map2d-province')).toHaveCount(7);
  await page.screenshot({ path: `${OUT}/landing-flat.png` });
  await goDown(page, 'gandaki');
  await expect(page.locator('.enter')).toContainText('Pokhara');
  await page.locator('.enter-play').click();
  await expect(page.locator('.game-stub')).toContainText('Pokhara');
});

test('a failed game download shows an error with a working retry', async ({ page }) => {
  test.setTimeout(540_000); // the retry downloads and boots the engine in software
  await page.route(GAME_CHUNK, (route) => route.abort());
  await open(page);
  await page.locator('.enter-play').click();
  const toast = page.locator('.toast');
  await expect(toast).toBeVisible();
  await expect(toast).toContainText("Couldn't load Pokhara");
  await expect(page.locator('.toast-retry')).toBeFocused();
  await page.unroute(GAME_CHUNK);
  await page.locator('.toast-retry').dispatchEvent('click');
  await page.waitForFunction(() => window.__saptaraGame, null, { timeout: 240_000 });
  await expect(page.locator('.game')).toHaveClass(/is-on/);
});

test('a failed map download says so and offers a retry', async ({ page }) => {
  await page.route(/\/landing\/nepal-height\.png$/, (route) => route.abort());
  await open(page);
  await page.locator('.to-map').click();
  await expect(page.locator('.toast')).toContainText("Couldn't load the map", { timeout: 60_000 });
  await expect(page.locator('.enter-play')).toBeVisible(); // the ride is still there
  await expect(page.locator('.toast-retry')).toBeVisible();
});

test('the settings gear opens sound controls, which are remembered', async ({ page }) => {
  await open(page);
  await expect(page.locator('.settings-panel')).toBeHidden();
  await page.locator('.settings-toggle').click();
  await expect(page.locator('.settings-toggle')).toHaveAttribute('aria-expanded', 'true');
  await expect(page.locator('.sound-on')).toBeChecked();
  await page.screenshot({ path: `${OUT}/landing-settings.png` });
  await page.locator('.sound-on').click();
  await expect(page.locator('.music')).toBeDisabled();
  await page.keyboard.press('Escape');
  await expect(page.locator('.settings-panel')).toBeHidden();
  await page.reload();
  await page.locator('.settings-toggle').click();
  await expect(page.locator('.sound-on')).not.toBeChecked();
});
