import { describe, expect, it } from 'vitest';
import { ACTIONS, createKeys, MORE, stickKeys, TEXT } from '../../src/core/touch';
import { dragView } from '../../src/core/map';

// The engine's vehicles (state()[5]), and the page's own: the scenic flight's passenger.
const SCOOTER = 0, CAR = 1, PLANE = 2, FOOT = 3, BOAT = 4, GLIDER = 5, PASSENGER = 6;

describe('the buttons', () => {
  it('give each vehicle the keys the keyboard uses for it', () => {
    const codes = (v: number) => ACTIONS[v].map(([code]) => code);
    expect(codes(SCOOTER)).toEqual(['KeyW', 'KeyS', 'KeyH', 'KeyF']);
    expect(codes(CAR)).toEqual(['KeyW', 'KeyS', 'KeyH', 'KeyR', 'KeyF']); // the radio is in the car only
    expect(codes(PLANE)).toEqual(['KeyW', 'KeyS', 'KeyF']);
    expect(codes(FOOT)).toEqual(['Space', 'KeyF']);
    expect(codes(BOAT)).toEqual(['KeyW', 'KeyS', 'KeyF']);
    expect(codes(GLIDER)).toEqual(['KeyW', 'KeyS', 'KeyV', 'KeyF']);
    expect(codes(PASSENGER)).toEqual(['KeyF']); // a passenger only gets out (or skips to the landing)
  });

  it('name everything in both languages', () => {
    for (const [, word] of [...ACTIONS.flat(), ...MORE]) {
      expect(TEXT.en[word], word).toBeTruthy();
      expect(TEXT.ne[word], word).toMatch(/[\u0900-\u097F]/);
    }
  });
});

describe('the stick', () => {
  it('rests near its middle', () => {
    for (const v of [SCOOTER, FOOT, PLANE]) expect(stickKeys(v, 0.2, -0.15)).toEqual([]);
  });

  it('only steers on wheels and on the lake, however it is pushed', () => {
    expect(stickKeys(SCOOTER, -0.6, 0)).toEqual(['KeyA']);
    expect(stickKeys(CAR, 0.5, -0.9)).toEqual(['KeyD']);
    expect(stickKeys(BOAT, 0.1, -1)).toEqual([]); // the right-hand buttons paddle
  });

  it('walks in eight directions, and runs when pushed far', () => {
    expect(stickKeys(FOOT, 0, -0.5)).toEqual(['KeyW']);
    expect(stickKeys(FOOT, 0.15, -0.6)).toEqual(['KeyW']); // a slightly crooked push still goes straight
    expect(stickKeys(FOOT, 0.5, -0.5)).toEqual(['KeyW', 'KeyD']);
    expect(stickKeys(FOOT, -0.6, 0.1)).toEqual(['KeyA']);
    expect(stickKeys(FOOT, 0, 0.5)).toEqual(['KeyS']);
    expect(stickKeys(FOOT, 0, -1)).toEqual(['KeyW', 'ShiftLeft']);
  });

  it('flies like a joystick: pulled back is nose up', () => {
    expect(stickKeys(PLANE, 0, 0.8)).toEqual(['ArrowDown']); // the keyboard's ↓, nose up
    expect(stickKeys(PLANE, 0, -0.8)).toEqual(['ArrowUp']);
    expect(stickKeys(PLANE, 0.7, 0.7)).toEqual(['ArrowDown', 'KeyD']);
    expect(stickKeys(PASSENGER, 0, 1)).toEqual([]);
  });

  it('flies a paraglider on its lines: up the speed bar, down both brakes, sideways one', () => {
    expect(stickKeys(GLIDER, 0, -0.8)).toEqual(['KeyW']);
    expect(stickKeys(GLIDER, 0, 0.8)).toEqual(['KeyS']);
    expect(stickKeys(GLIDER, -0.8, 0)).toEqual(['KeyA']);
  });
});

describe('holding keys with several fingers', () => {
  const log = () => {
    const sent: string[] = [];
    return {
      sent,
      keys: createKeys((type, code) => sent.push(`${type === 'keydown' ? '+' : '-'}${code}`)),
    };
  };

  it('holds a key from the first finger on it to the last off it', () => {
    const { sent, keys } = log();
    keys.hold(1, ['KeyW']);
    keys.hold(2, ['KeyW', 'KeyA']);
    keys.drop(1);
    expect(sent).toEqual(['+KeyW', '+KeyA']);
    keys.drop(2);
    expect(sent).toEqual(['+KeyW', '+KeyA', '-KeyW', '-KeyA']);
  });

  it('changes only what changed as a finger moves', () => {
    const { sent, keys } = log();
    keys.hold(1, ['KeyW', 'KeyA']);
    keys.hold(1, ['KeyW', 'KeyD']);
    expect(sent).toEqual(['+KeyW', '+KeyA', '-KeyA', '+KeyD']);
  });

  it('lets everything go at once, and nothing twice', () => {
    const { sent, keys } = log();
    keys.hold(1, ['KeyW']);
    keys.hold(2, ['KeyD', 'ShiftLeft']);
    keys.clear();
    keys.clear();
    keys.drop(1); // its finger comes up after all
    expect(sent.filter((s) => s.startsWith('-')).sort()).toEqual(['-KeyD', '-KeyW', '-ShiftLeft']);
    expect(sent).toHaveLength(6);
  });
});

describe('the map by touch', () => {
  const view = { x: 1000, z: 2000, metre: 0.5 };

  it('pans with one finger: the ground under it follows it', () => {
    const v = dragView(view, [100, 50], [160, 20], 0.1, 4);
    expect(v.metre).toBe(0.5);
    // The ground point that was under the finger is under it still.
    expect(v.x + 160 / v.metre).toBeCloseTo(view.x + 100 / view.metre);
    expect(v.z + 20 / v.metre).toBeCloseTo(view.z + 50 / view.metre);
  });

  it('zooms with two, keeping the ground between them where it was', () => {
    const v = dragView(view, [-50, 0, 50, 0], [-100, 10, 100, 10], 0.1, 4);
    expect(v.metre).toBeCloseTo(1); // twice as far apart: twice as close
    expect(v.x).toBeCloseTo(view.x);
    expect(v.z + 10 / v.metre).toBeCloseTo(view.z);
  });

  it('zooms no further than allowed, and still keeps the middle under the fingers', () => {
    const v = dragView(view, [-10, 0, 10, 0], [-400, 0, 400, 0], 0.1, 4);
    expect(v.metre).toBe(4);
    expect(v.x).toBeCloseTo(view.x);
    expect(dragView(view, [-200, 0, 200, 0], [-1, 0, 1, 0], 0.1, 4).metre).toBe(0.1);
  });

  it('survives two fingers on one spot', () => {
    const v = dragView(view, [5, 5, 5, 5], [0, 0, 40, 0], 0.1, 4);
    expect(Number.isFinite(v.metre) && Number.isFinite(v.x) && Number.isFinite(v.z)).toBe(true);
  });
});
