import { existsSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { HOST, createGuide, type Scene } from '../../src/core/host';

const scene = (s: Partial<Scene> = {}): Scene => ({ vehicle: 3, swimming: false, night: false, rain: false, ...s });

describe('the host', () => {
  it('has a voice for every line', () => {
    expect(new Set(HOST.map((l) => l.id)).size).toBe(HOST.length);
    for (const l of HOST) expect(existsSync(`public/voices/${l.id}.mp3`), l.id).toBe(true);
  });

  it('speaks of a ride once a visit, and not of the one the visit starts on', () => {
    const g = createGuide();
    expect(g.take(0, scene({ vehicle: 0 }), true)).toBe(null);
    expect(g.take(1, scene(), true)).toBe(null);
    expect(g.take(2, scene({ vehicle: 1 }), true)).toBe('car');
    g.take(3, scene(), true);
    expect(g.take(4, scene({ vehicle: 1 }), true)).toBe(null);
  });

  it('leaves quiet between two moments, and lets a stale one go', () => {
    const g = createGuide();
    g.take(0, scene(), true);
    expect(g.take(1, scene({ swimming: true }), true)).toBe('swim');
    g.rest(3);
    g.note('dive', 4);
    expect(g.take(5, scene({ swimming: true }), true)).toBe(null);
    expect(g.take(20, scene({ swimming: true }), true)).toBe(null);
    g.note('dive', 21); // it was never said, so the next dive may be
    expect(g.take(21, scene({ swimming: true }), true)).toBe('dive');
  });

  it('never talks over anyone, and mentions a crash again only much later', () => {
    const g = createGuide();
    g.take(0, scene(), true);
    g.note('crash', 1);
    expect(g.take(1, scene(), false)).toBe(null);
    expect(g.take(2, scene(), true)).toBe('crash');
    g.note('crash', 30);
    expect(g.take(30, scene(), true)).toBe(null);
    g.note('crash', 100);
    expect(g.take(100, scene(), true)).toBe('crash');
  });
});
