import { describe, expect, it } from 'vitest';
import { ALWAYS, HINTS, KEYS, cap, createTeacher, typing, type Moment } from '../../src/core/keys';
import { ACTIONS, TEXT } from '../../src/core/touch';

const rows = (vehicle: number) => KEYS.filter((g) => g.vehicle === vehicle || g.vehicle === ALWAYS).flatMap((g) => g.rows);

describe('the list of keys', () => {
  it('has every key once for whatever you ride', () => {
    for (const { vehicle } of KEYS) {
      if (vehicle === ALWAYS) continue;
      const keys = rows(vehicle).flatMap((r) => r.keys);
      expect(new Set(keys).size, String(vehicle)).toBe(keys.length);
    }
  });

  it('has every button of the touch screen, by its own word', () => {
    ACTIONS.slice(0, 6).forEach((actions, vehicle) => {
      for (const [code] of actions) expect(rows(vehicle).flatMap((r) => r.keys), String(vehicle)).toContain(code);
    });
    for (const r of KEYS.flatMap((g) => g.rows)) if (r.touch && r.touch !== 'stick') expect(TEXT.ne).toHaveProperty(r.touch);
  });

  it('names what is printed on the keys', () => {
    expect(['KeyW', 'Digit1', 'ArrowUp', 'ShiftLeft', 'Escape', 'F1'].map(cap)).toEqual(['W', '1', '↑', 'Shift', 'Esc', 'F1']);
  });

  it('leaves the letters to a text field, and keeps them for the ride on a button', () => {
    expect(typing({ tagName: 'INPUT', type: 'search' } as unknown as EventTarget)).toBe(true);
    expect(typing({ tagName: 'INPUT', type: 'range' } as unknown as EventTarget)).toBe(false);
    expect(typing({ tagName: 'BUTTON' } as unknown as EventTarget)).toBe(false);
    expect(typing(null)).toBe(false);
  });
});

describe('the one hint', () => {
  const at = (vehicle: number, speed: number, since: number, more: Partial<Moment> = {}): Moment => ({ state: [0, 1, 0, speed, 0, vehicle], since, bumped: Infinity, ...more });
  const memory = () => {
    const kept = new Map<string, string>();
    return { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => void kept.set(k, v) };
  };

  it('comes when it matters, goes when the key is used, and never comes back', () => {
    const store = memory();
    const teacher = createTeacher(store);
    expect(teacher.next(at(0, 0, 0.5), 0.1)).toBeNull();
    expect(teacher.next(at(0, 0, 2), 0.1)?.id).toBe('go');
    teacher.used('KeyW', 0);
    expect(teacher.next(at(0, 1, 3), 0.1)).toBeNull();
    expect(createTeacher(store).next(at(0, 0, 2), 0.1)).toBeNull();
  });

  it('has been seen after a while, and leaves the ride alone between two', () => {
    const teacher = createTeacher(memory());
    teacher.next(at(0, 0, 2), 0.1);
    expect(teacher.next(at(0, 0, 12), 10)).toBeNull();
    expect(teacher.next(at(0, 5, 13), 1)).toBeNull();
    expect(teacher.next(at(0, 5, 18), 5)?.id).toBe('steer');
  });

  it('teaches the horn when somebody is in the way', () => {
    const teacher = createTeacher(memory());
    for (const k of ['KeyW', 'KeyA', 'KeyS']) teacher.used(k, 0);
    expect(teacher.next(at(0, 5, 5), 0.1)).toBeNull();
    expect(teacher.next(at(0, 5, 5, { bumped: 1 }), 0.1)?.id).toBe('horn');
  });

  it('speaks of keys that are on the list', () => {
    for (const h of HINTS) for (const v of h.on) expect(rows(v).flatMap((r) => r.keys), h.id).toEqual(expect.arrayContaining([...h.keys]));
  });

  it('survives a broken store', () => {
    expect(createTeacher({ getItem: () => '{', setItem: () => { throw new Error('full'); } }).next(at(0, 0, 2), 0.1)?.id).toBe('go');
  });
});
