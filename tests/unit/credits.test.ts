import { expect, it } from 'vitest';
import { CREDITS } from '../../src/core/credits';
import { TEXT } from '../../src/core/game';

it("keeps OpenStreetMap's credit beside the radar, and every licence's notice in the menu", () => {
  for (const lang of ['en', 'ne'] as const) expect(TEXT[lang].credit).toContain('© OpenStreetMap');
  const all = CREDITS.map((c) => `${c.who} ${c.licence}`).join('\n');
  for (const notice of ['© OpenStreetMap contributors', 'Overture Maps Foundation', '© DLR e.V. 2010-2014 and © Airbus Defence and Space GmbH 2014-2018', 'do not incur any liability', '© ESA WorldCover project 2021', 'OpenSLR 43']) expect(all).toContain(notice);
  for (const c of CREDITS) {
    expect(c.url).toMatch(/^https:/);
    expect(c.what.ne).toMatch(/[\u0900-\u097F]/);
  }
});
