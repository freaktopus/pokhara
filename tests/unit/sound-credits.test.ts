import { readdirSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { LANDING_CLIPS } from '../../src/ui/landing/sound';
import { CLIPS } from '../../src/core/sound';
import { GAME_CLIPS } from '../../src/core/games/sound';

const root = new URL('../../', import.meta.url);
const files = readdirSync(new URL('public/audio/', root));
const SONG = 'pokhara-song.m4a';
const credits = readFileSync(new URL('CREDITS.md', root), 'utf8');

describe('recorded sound', () => {
  it('credits every file in public/audio with a free licence (ADR 0009)', () => {
    expect(files.length).toBeGreaterThan(0);
    for (const f of files) {
      const row = credits.split('\n').find((l) => l.includes(`\`public/audio/${f}\``));
      expect(row, f).toBeDefined();
      const [, , source, licence, edits] = row!.split('|').map((c) => c.trim());
      expect(source, f).toMatch(/\[.+\]\(https:\/\/.+\) by .+/);
      expect(edits, f).toMatch(f === SONG ? /.+; AAC$/ : /.+; Opus$/);
      expect(licence, f).toMatch(/^(CC0 1\.0|CC BY [34]\.0|Public domain)$/);
    }
  });

  it('has every file the game plays, as small Ogg Opus, but for the song, which streams', () => {
    const used = new Set([...CLIPS, ...LANDING_CLIPS, ...GAME_CLIPS].map((name) => (name.includes('.') ? name : name + '.ogg')));
    expect(new Set(files)).toEqual(used);
    for (const f of files.filter((f) => f !== SONG)) {
      expect(f).toMatch(/\.ogg$/);
      expect(readFileSync(new URL(`public/audio/${f}`, root)).subarray(28, 36).toString('latin1')).toBe('OpusHead');
    }
  });
});
