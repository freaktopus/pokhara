import { expect, test, type Page } from '@playwright/test';

// The games found in places, in the whole game (docs/specs/place-games.md): the city stays in view, no screen of the
// ride opens over them, and the ride gets its keys back. The rounds themselves: tests/unit and engine/server/tests.
test.describe.configure({ timeout: 300_000 });
test.beforeEach(({ page }) => page.routeWebSocket(/:7810/, (ws) => ws.close())); // offline

const SCREENS = ['.menu', '.game-map', '.wardrobe', '.pass', '.game-hint', '.game-radar', '.game-gear', '.touch'];
const showing = (page: Page, all = SCREENS) => page.evaluate((all) => all.filter((s) => {
  const e = document.querySelector(s);
  return !!e && e.checkVisibility({ checkVisibilityCSS: true });
}), all);

for (const id of ['baghchal', 'changa']) {
  test(`${id}: nothing opens over it, and the keys go back to the ride`, async ({ page }) => {
    await page.goto('/');
    await page.locator('.enter-play').click({ timeout: 90_000 });
    await page.waitForFunction(() => window.__saptaraGame?.state()[1], null, { timeout: 240_000 });
    await expect(page.locator('.veil')).not.toHaveClass(/is-on/, { timeout: 60_000 });
    expect(await page.evaluate((id) => window.__saptaraGame!.jump(`lakeside:${id}`), id)).toBe(true);
    await expect(page.locator('.pg-go')).toBeVisible({ timeout: 60_000 });
    await page.keyboard.press('KeyE');
    await expect(page.locator('.pg-game')).toHaveClass(/is-on/, { timeout: 60_000 });
    for (const key of ['KeyM', 'KeyO', 'KeyJ', 'KeyT', 'KeyL', 'F1', 'Shift+Slash']) await page.keyboard.press(key);
    for (const x of [420, 500, 580, 640, 700]) for (const y of [380, 460, 540, 620]) await page.mouse.click(x, y); // where the player stands
    expect(await showing(page)).toEqual([]);
    expect(await showing(page, ['#saptara-game'])).toEqual(['#saptara-game']); // the city behind it
    await page.keyboard.press('Escape'); // the game's own rest, not the pause menu
    await expect(page.locator('.pg-sheet')).toBeVisible();
    expect(await showing(page)).toEqual([]);
    await page.locator('.pg-sheet .pg-link').click(); // Leave
    await expect(page.locator('.pg-game')).toHaveCount(0);
    await expect(page.locator('#saptara-game')).toBeFocused();
    await page.keyboard.press('KeyM');
    await expect(page.locator('.game-map')).toBeVisible();
    await page.keyboard.press('KeyM');
    await expect(page.locator('.game-map')).toBeHidden();
    await page.keyboard.press('Escape');
    await expect(page.locator('.menu')).toBeVisible();
  });
}
