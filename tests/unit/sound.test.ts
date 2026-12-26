import { describe, expect, it } from 'vitest';
import {
  ANSWER,
  GAPS,
  altitudeFade,
  BELT,
  createScheduler,
  crossfade,
  propRpm,
  revs,
  loopMix,
  shiftGear,
  throttleFrom,
  waterDistance,
  cadence,
  createJump,
  type Ambient,
  type AmbientEvent,
} from '../../src/core/sound';

describe('engine revs', () => {
  it('reads the throttle from the acceleration', () => {
    expect(throttleFrom(-0.6)).toBe(0); // coasting
    expect(throttleFrom(-9)).toBe(0); // braking
    expect(throttleFrom(3)).toBe(1); // pulling hard
    expect(throttleFrom(0)).toBeGreaterThan(0.3); // holding speed is part throttle
    expect(throttleFrom(0)).toBeLessThan(0.9);
  });

  it('guesses a scooter from its speed: the throttle sets the revs until the belt runs out', () => {
    expect(revs(0, 0, 0, BELT)).toBe(1650); // idle
    expect(revs(3, 0, 1, BELT)).toBe(7050); // flat out, whatever the speed
    expect(revs(12, 0, 0, BELT)).toBeCloseTo(3865, -1); // rolling, the road turns it
  });

  it('shifts the car up one gear at a time as it speeds up, and back down as it stops', () => {
    const box = { gear: 0, since: 1 };
    const dt = 1 / 60;
    let speed = 0, shifts = 0, sinceLast = Infinity;
    for (let t = 0; t < 30; t += dt) {
      const before = box.gear;
      speed = Math.min(33, speed + 2.5 * dt);
      const throttle = speed < 33 ? 1 : 0.6; // flat out, then cruising
      shiftGear(box, speed, throttle, dt);
      if (box.gear !== before) {
        expect(box.gear).toBe(before + 1);
        expect(sinceLast).toBeGreaterThanOrEqual(0.6);
        sinceLast = 0;
        shifts++;
      }
      sinceLast += dt;
      const rpm = revs(speed, box.gear, throttle);
      expect(rpm).toBeGreaterThanOrEqual(850);
      expect(rpm).toBeLessThan(5200); // shifted before it screams
    }
    expect(box.gear).toBe(4);
    expect(shifts).toBe(4);
    for (let t = 0; t < 10; t += dt) {
      const before = box.gear;
      speed = Math.max(0, speed - 6 * dt);
      shiftGear(box, speed, 0, dt);
      expect(box.gear).toBeGreaterThanOrEqual(before - 1);
      expect(box.gear).toBeLessThanOrEqual(before);
    }
    expect(box.gear).toBe(0);
    expect(revs(0, 0, 0)).toBe(850); // idle
    // Pulling away in first, the revs never dip while the clutch bites.
    let prev = 0;
    for (let v = 0; v < 8; v += 0.1) {
      expect(revs(v, 0, 1)).toBeGreaterThanOrEqual(prev);
      prev = revs(v, 0, 1);
    }
  });

  it('shifts a gentle driver up sooner than a hard one', () => {
    const shiftSpeed = (throttle: number) => {
      const box = { gear: 0, since: 1 };
      let v = 0;
      while (box.gear === 0) shiftGear(box, (v += 0.05), throttle, 0.1);
      return v;
    };
    expect(shiftSpeed(0.2)).toBeLessThan(shiftSpeed(1));
  });

  it('winds the prop up with airspeed and throttle, within its range', () => {
    expect(propRpm(0, 0)).toBe(1100);
    expect(propRpm(50, 1)).toBeLessThanOrEqual(2700);
    expect(propRpm(40, 1)).toBeGreaterThan(propRpm(40, 0));
    expect(propRpm(40, 0.5)).toBeGreaterThan(propRpm(20, 0.5));
  });
});

describe('crossfade', () => {
  const sum = (w: number[]) => w.reduce((a, b) => a + b, 0);

  it('moves to the new vehicle over the fade time, keeping the sum at 1', () => {
    const w = [1, 0, 0];
    for (let t = 0; t < 0.4; t += 0.01) {
      crossfade(w, 1, 0.01);
      expect(sum(w)).toBeCloseTo(1, 9);
    }
    expect(w[0]).toBeGreaterThan(0.4);
    expect(w[0]).toBeLessThan(0.6);
    for (let t = 0; t < 0.5; t += 0.01) crossfade(w, 1, 0.01);
    expect(w).toEqual([0, 1, 0]);
  });

  it('fades every engine out on foot (vehicle 3)', () => {
    const w = [0, 0, 1];
    for (let t = 0; t < 1; t += 0.01) crossfade(w, 3, 0.01);
    expect(w).toEqual([0, 0, 0]);
  });

  it('stays within 0..1 when the vehicle changes again mid-fade', () => {
    const w = [1, 0, 0];
    for (let k = 0; k < 200; k++) {
      crossfade(w, k < 30 ? 1 : k < 50 ? 2 : 0, 1 / 60);
      expect(sum(w)).toBeCloseTo(1, 9);
      for (const x of w) {
        expect(x).toBeGreaterThanOrEqual(0);
        expect(x).toBeLessThanOrEqual(1);
      }
    }
    expect(w).toEqual([1, 0, 0]);
  });
});

describe('engine loops', () => {
  const rpms = [840, 2040, 2550];

  it('plays the nearest recorded loop alone at or beyond the ends', () => {
    const g = [0, 0, 0];
    loopMix(rpms, 600, g);
    expect(g).toEqual([1, 0, 0]);
    loopMix(rpms, 840, g);
    expect(g).toEqual([1, 0, 0]);
    loopMix(rpms, 4000, g);
    expect(g).toEqual([0, 0, 1]);
    loopMix(rpms, 2040, g);
    expect(g[1]).toBeCloseTo(1, 9);
  });

  it('crosses two neighbours by equal power, smoothly, as the revs climb', () => {
    const g = [0, 0, 0], prev = [1, 0, 0];
    for (let rpm = 840; rpm <= 2550; rpm += 5) {
      loopMix(rpms, rpm, g);
      expect(g[0] ** 2 + g[1] ** 2 + g[2] ** 2).toBeCloseTo(1, 9);
      expect(g.filter((x) => x > 0).length).toBeLessThanOrEqual(2);
      for (let i = 0; i < 3; i++) expect(Math.abs(g[i] - prev[i])).toBeLessThan(0.02); // no jumps
      prev.splice(0, 3, ...g);
    }
    loopMix(rpms, Math.sqrt(840 * 2040), g); // halfway by ratio: both alike
    expect(g[0]).toBeCloseTo(g[1], 9);
  });
});

describe('ambience', () => {
  const all = (seed: number, until: number, slice: number) => {
    const s = createScheduler(seed, 10), out: AmbientEvent[] = [], got: AmbientEvent[] = [];
    for (let t = 10; t <= until; t += slice) got.push(...s.take(t, out));
    return got;
  };

  it('gives the same timetable for the same seed, however finely it is read', () => {
    const coarse = all(7, 610, 600);
    expect(all(7, 610, 1 / 60)).toEqual(coarse);
    expect(all(7, 610, 0.25)).toEqual(coarse);
    expect(all(8, 610, 600)).not.toEqual(coarse);
  });

  it('keeps every kind of sound within its gaps, in time order', () => {
    const events = all(3, 3610, 1);
    for (let k = 1; k < events.length; k++) expect(events[k].at).toBeGreaterThanOrEqual(events[k - 1].at);
    const byKind = new Map<Ambient, number[]>();
    for (const e of events) byKind.set(e.kind, [...(byKind.get(e.kind) ?? []), e.at]);
    for (const [kind, [lo, hi]] of Object.entries(GAPS) as [Ambient, readonly [number, number]][]) {
      const times = byKind.get(kind)!;
      expect(times[0]).toBeGreaterThanOrEqual(10);
      expect(times[0]).toBeLessThanOrEqual(10 + hi);
      const gaps = times.slice(1).map((t, k) => t - times[k]);
      expect(Math.max(...gaps)).toBeLessThanOrEqual(hi);
      expect(Math.min(...gaps)).toBeGreaterThanOrEqual(kind === 'honk' ? 0.4 : lo);
    }
    // Honks are steady but tasteful: in an hour, between one every 9 s and one a second.
    const honks = byKind.get('honk')!.length;
    expect(honks).toBeGreaterThan(3600 / 9);
    expect(honks).toBeLessThan(3600);
    // And some of them answer each other.
    const quick = byKind.get('honk')!.slice(1).filter((t, k) => t - byKind.get('honk')![k] < 1.6).length;
    expect(quick / honks).toBeGreaterThan(ANSWER * 0.6);
    // Every event carries its own seed.
    expect(new Set(events.map((e) => e.seed)).size).toBeGreaterThan(events.length * 0.99);
  });

  it('hushes the town as the plane climbs', () => {
    expect(altitudeFade(0)).toBe(1);
    expect(altitudeFade(15)).toBe(1);
    expect(altitudeFade(100)).toBeGreaterThan(0.5);
    expect(altitudeFade(300)).toBeLessThan(0.2);
    expect(altitudeFade(600)).toBeLessThan(altitudeFade(300));
  });

  it('matches the walking and running stride, with slower strokes on water', () => {
    expect(cadence(3, 0)).toBe(0);
    expect(cadence(3, 1.4)).toBeCloseTo(2.8 / 1.25);
    expect(cadence(3, 2)).toBeCloseTo(4 / 1.494);
    expect(cadence(3, 4)).toBeCloseTo(2.1 + 4 / 6);
    expect(cadence(3, 6)).toBeCloseTo(3.1);
    expect(cadence(4, 3)).toBeLessThan(1);
    expect(cadence(4, 0)).toBe(0);
    expect(cadence(0, 10)).toBe(0);
  });

  it('measures the way to the nearest water', () => {
    const lake = [new Float32Array([0, 0, 100, 0, 100, 100]), new Float32Array([500, 500, 510, 500])];
    expect(waterDistance(lake, 100, 130)).toBeCloseTo(30); // past a corner
    expect(waterDistance(lake, 50, -20)).toBeCloseTo(20); // beside a long edge, far from both its corners
    expect(waterDistance(lake, 20, 60)).toBeCloseTo(40 / Math.SQRT2); // to the closing edge, the line z = x
    expect(waterDistance(lake, 505, 497)).toBeCloseTo(3);
    expect(waterDistance([], 0, 0)).toBe(Infinity);
    // Open roads don't have a closing diagonal across the fields.
    expect(waterDistance(lake, 20, 60, false)).toBe(60);
  });
});

it('hears a jump on foot land once, and no hill', () => {
  const landings = (y: (t: number) => number) => {
    const jump = createJump();
    let n = 0;
    for (let i = 0; i < 120; i++) if (jump(y(i / 60), 1 / 60)) n++;
    expect(jump.aloft()).toBe(false);
    return n;
  };
  expect(landings((t) => (t > 0.5 && t < 1.3 ? 4 * (t - 0.5) - 5 * (t - 0.5) ** 2 : 0))).toBe(1);
  expect(landings((t) => t * 1.4)).toBe(0); // running up a steep lane
  expect(landings((t) => -t * 1.4)).toBe(0);
});
