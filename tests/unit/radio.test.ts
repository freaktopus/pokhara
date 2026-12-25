import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { STATIONS, createRadio, nextStation, type Station } from '../../src/core/radio';

describe('the radio dial', () => {
  it('goes off, each station in turn, then off again', () => {
    const seen = [];
    let at = -1;
    for (let k = 0; k < 4; k++) seen.push((at = nextStation(at, 3)));
    expect(seen).toEqual([0, 1, 2, -1]);
  });

  it('passes over the stations it is told to skip', () => {
    expect(nextStation(-1, 3, (i) => i === 0)).toBe(1);
    expect(nextStation(0, 3, (i) => i === 1)).toBe(2);
    expect(nextStation(-1, 3, () => true)).toBe(-1); // nothing plays: stays off
  });
});

describe('content/radio.json', () => {
  it('lists each station once, with both names and its own https stream and homepage', () => {
    expect(STATIONS.length).toBeGreaterThanOrEqual(3);
    expect(new Set(STATIONS.map((s) => s.id)).size).toBe(STATIONS.length);
    for (const s of STATIONS) {
      expect(s.name.en && s.name.ne && s.city && s.frequency).toBeTruthy();
      expect(s.stream).toMatch(/^https:\/\//); // the game is served over https: no mixed content
      expect(s.homepage).toMatch(/^https:\/\//);
    }
  });
});

/** A stand-in for the browser's <audio>: records what it was asked to play; `fail` fires its error event. */
class FakeAudio {
  static last: FakeAudio;
  static hls = false;
  src = '';
  volume = 1;
  preload = '';
  played: string[] = [];
  private on: Record<string, () => void> = {};
  constructor() {
    FakeAudio.last = this;
  }
  addEventListener(type: string, fn: () => void) {
    this.on[type] = fn;
  }
  canPlayType(type: string) {
    return type.includes('mpegurl') && FakeAudio.hls ? 'maybe' : '';
  }
  play() {
    this.played.push(this.src);
    return Promise.resolve();
  }
  pause() {}
  load() {}
  getAttribute() {
    return this.src || null;
  }
  removeAttribute() {
    this.src = '';
  }
  emit(type: string) {
    this.on[type]?.();
  }
}

const station = (id: string, stream = `https://radio.example/${id}`): Station => ({
  id,
  name: { en: id.toUpperCase(), ne: id },
  city: 'Pokhara',
  frequency: '90 MHz',
  homepage: 'https://radio.example/',
  stream,
});

describe('the radio', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.stubGlobal('Audio', FakeAudio);
    vi.stubGlobal('window', globalThis);
    vi.stubGlobal('document', { hidden: false, addEventListener() {} });
    FakeAudio.hls = false;
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it('tunes each station in turn, says which, and turns off after the last', () => {
    const notes: string[] = [];
    const radio = createRadio((t) => notes.push(t), [station('a'), station('b')]);
    radio.next('en');
    expect(FakeAudio.last.played).toEqual(['https://radio.example/a']);
    radio.next('en');
    radio.next('en');
    expect(notes).toEqual(['A 90 MHz', 'B 90 MHz', 'Radio off']);
    expect(radio.on).toBe(false);
    expect(FakeAudio.last.src).toBe(''); // stopped downloading
  });

  it('ducks the car only during audible playback, not while tuning or paused', () => {
    const radio = createRadio(() => {}, [station('a')]);
    radio.next('en');
    expect(radio.playing).toBe(false);
    FakeAudio.last.emit('playing');
    expect(radio.playing).toBe(true);
    FakeAudio.last.emit('waiting');
    expect(radio.playing).toBe(false);
    FakeAudio.last.emit('playing');
    radio.pause();
    expect(radio.playing).toBe(false);
    radio.resume();
    expect(radio.playing).toBe(false);
    FakeAudio.last.emit('playing');
    radio.off();
    expect(radio.playing).toBe(false);
  });

  it('skips a station that fails, with a note, and leaves it out for a while', () => {
    const notes: string[] = [];
    const radio = createRadio((t) => notes.push(t), [station('a'), station('b'), station('c')]);
    radio.next('en');
    FakeAudio.last.emit('error');
    expect(notes.at(-1)).toBe('A: station offline · B 90 MHz');
    expect(FakeAudio.last.src).toBe('https://radio.example/b');
    radio.next('en'); // c
    radio.next('en'); // off
    radio.next('en'); // a is still offline: straight to b
    expect(notes.at(-1)).toBe('B 90 MHz');
  });

  it('counts a stream that never starts as offline', () => {
    const notes: string[] = [];
    const radio = createRadio((t) => notes.push(t), [station('a'), station('b')]);
    radio.next('en');
    vi.advanceTimersByTime(16000);
    expect(notes.at(-1)).toBe('A: station offline · B 90 MHz');
    FakeAudio.last.emit('playing'); // b starts: no timeout for it
    vi.advanceTimersByTime(20000);
    expect(radio.on).toBe(true);
  });

  it('turns off when every station fails', () => {
    const notes: string[] = [];
    const radio = createRadio((t) => notes.push(t), [station('a')]);
    radio.next('ne');
    FakeAudio.last.emit('error');
    expect(radio.on).toBe(false);
    expect(notes.at(-1)).toBe('a: प्रसारण आइरहेको छैन');
  });

  it('plays HLS stations only where the browser can', () => {
    const notes: string[] = [];
    const list = [station('hls', 'https://radio.example/live/master.m3u8'), station('mp3')];
    createRadio((t) => notes.push(t), list).next('en');
    expect(notes).toEqual(['MP3 90 MHz']);
    FakeAudio.hls = true;
    createRadio((t) => notes.push(t), list).next('en');
    expect(notes.at(-1)).toBe('HLS 90 MHz');
  });

  it('goes quiet on pause and tunes the same station back in on resume', () => {
    const radio = createRadio(() => {}, [station('a'), station('b')]);
    radio.next('en');
    radio.pause();
    expect(FakeAudio.last.src).toBe('');
    radio.resume();
    expect(FakeAudio.last.played).toEqual(['https://radio.example/a', 'https://radio.example/a']);
    radio.off();
    radio.resume();
    expect(FakeAudio.last.played.length).toBe(2); // off stays off
  });
});
