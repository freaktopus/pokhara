import { describe, expect, it } from 'vitest';
import places from '../../content/soundscape.json';
import { buildSound, bustle, CLIPS, HOURS } from '../../src/core/sound';

/** Just enough of an audio context to count the recordings that play. */
function fakeContext() {
  const playing: unknown[] = [];
  const param = () => ({ value: 0, setTargetAtTime() {}, setValueAtTime() {}, linearRampToValueAtTime() {} });
  const node = (): object => new Proxy({ connect() {}, disconnect() {}, stop() {} } as Record<string, unknown>, { get: (t, k: string) => (k in t ? t[k] : k === 'onended' ? null : (t[k] = param())) });
  const source = () => Object.assign(Object.create(null), { connect() {}, stop() {}, playbackRate: param(), start(this: { buffer: unknown }) { playing.push(this.buffer); } });
  const buffer = (name: string, length = 24000) => ({ name, length, sampleRate: 48000, numberOfChannels: 1, getChannelData: () => new Float32Array(length) });
  const ctx = new Proxy({ sampleRate: 48000, currentTime: 0, destination: {}, createBufferSource: source, createBuffer: (_: number, n: number) => buffer('made', n) } as Record<string, unknown>, { get: (t, k: string) => t[k] ?? node });
  return { ctx: ctx as unknown as BaseAudioContext, buffer: buffer as unknown as (name: string) => AudioBuffer, playing: playing as { name: string }[] };
}

describe('places and hours', () => {
  it('plays a recording that arrives after the start, and asks for the rare ones only when they are due', () => {
    const { ctx, buffer, playing } = fakeContext(), clips = new Map<string, AudioBuffer | null>(), asked: string[] = [];
    const s = buildSound(ctx, clips, 1, (name) => asked.push(name));
    s.water([], [], [{ sound: 'cafes', x: 0, z: 0, radius: 100 }]);
    const noon = { night: 0, rain: 0, hour: 6 }, evening = { night: 1, rain: 0.8, hour: 20 };
    s.update([0, 0, 0, 0, 0, 3], 1, 0.1, false, false, noon);
    expect(asked).toEqual([]);
    for (const name of ['rain', 'town']) {
      clips.set(name, buffer(name));
      s.arrived(name);
    }
    expect(playing.map((b) => b.name)).toEqual(['rain', 'town']);
    s.update([0, 0, 0, 0, 0, 3], 2, 0.1, false, false, evening);
    s.update([0, 0, 0, 0, 0, 3], 3, 0.1, false, false, evening);
    expect([...asked].sort()).toEqual(['cafes', 'dog-1', 'dog-2', 'night', 'thunder']); // once each
    for (const name of asked) expect(CLIPS).toContain(name);
  });

  it('answers a press once, and gives the fast cars their own engine', () => {
    const { ctx, buffer, playing } = fakeContext(), clips = new Map<string, AudioBuffer | null>(['tap', 'page', 'latch'].map((n) => [n, buffer(n)])), asked: string[] = [];
    const s = buildSound(ctx, clips, 1, (name) => asked.push(name));
    s.cue('close', 1);
    s.cue('tap', 1); // the same click, on its way up the page
    s.cue('tap', 2);
    expect(playing.map((b) => b.name)).toEqual(['page', 'tap']);
    s.car(1);
    s.update([0, 0, 0, 0, 0, 1], 3, 0.1);
    expect(asked).toEqual([]);
    s.car(3);
    s.update([0, 0, 0, 0, 0, 1], 4, 0.1);
    expect(asked).toEqual(['v8-idle', 'v8-pull', 'v8-coast']);
  });

  it('keeps the hours of the city', () => {
    expect(HOURS.aarti(12)).toBe(0);
    expect(HOURS.aarti(5.8)).toBe(1);
    expect(HOURS.aarti(18.6)).toBe(1);
    expect(HOURS.bazaar(2)).toBe(0);
    expect(HOURS.cafes(20)).toBeGreaterThan(2 * HOURS.cafes(11));
    expect(bustle(3)).toBeLessThan(0.4 * bustle(12));
    for (const p of places.places) expect(Object.keys(HOURS)).toContain(p.sound);
  });
});
