import { saved } from '../../ui/landing/sound';
import { loadAudio, outputBus, playLoop } from '../audio';

// The place games' sounds: recordings from public/audio (pipeline/audio/build-audio.ts), at the player's effects level.

/** Every recording the games play, beside the city's own madal strokes, wind and coin. */
export const GAME_CLIPS = ['stone-1', 'stone-2', 'stone-3', 'brass-1', 'brass-2', 'take', 'kite', 'reel', 'swish'] as const;

export interface GameAudio {
  /** Fetches clips ahead of their first use. */
  load(names: readonly string[]): void;
  /** Plays a clip once. `pan` −1 left … 1 right. */
  play(name: string, gain?: number, rate?: number, pan?: number): void;
  /** A loop that runs until the game is left; set its level and speed as often as you like. */
  loop(name: string): { set(gain: number, rate?: number): void };
  pause(on: boolean): void;
  dispose(): void;
}

let ctx: AudioContext | null = null;
let bus: AudioNode | null = null;

export function createGameAudio(): GameAudio {
  const { on, effects } = saved();
  if (on && !ctx && typeof AudioContext !== 'undefined') {
    const c = (ctx = new AudioContext());
    bus = outputBus(c);
    document.addEventListener('visibilitychange', () => void (document.hidden ? c.suspend() : c.resume()));
  }
  const live = on ? ctx : null;
  void live?.resume();
  const master = live?.createGain();
  if (master) {
    master.gain.value = effects;
    master.connect(bus!);
  }
  const loops: { stop(): void }[] = [];
  let gone = false;
  return {
    load(names) {
      if (live) for (const n of names) void loadAudio(live, n);
    },
    play(name, gain = 1, rate = 1, pan = 0) {
      if (!live) return;
      const asked = live.currentTime;
      void loadAudio(live, name).then((buffer) => {
        if (!buffer || gone || live.currentTime - asked > 0.3) return; // too late to belong to what it was for
        const s = new AudioBufferSourceNode(live, { buffer, playbackRate: rate }), g = new GainNode(live, { gain }), p = new StereoPannerNode(live, { pan: Math.max(-1, Math.min(1, pan)) });
        s.connect(g).connect(p).connect(master!);
        s.start();
      });
    },
    loop(name) {
      let node: AudioBufferSourceNode | null = null;
      const g = live ? new GainNode(live, { gain: 0 }) : null;
      g?.connect(master!);
      if (live) void loadAudio(live, name).then((b) => !gone && (node = playLoop(live, b, g!)));
      loops.push({ stop: () => node?.stop() });
      return {
        set(gain, rate = 1) {
          if (!live || !g) return;
          g.gain.setTargetAtTime(gain, live.currentTime, 0.06);
          node?.playbackRate.setTargetAtTime(rate, live.currentTime, 0.05);
        },
      };
    },
    pause(paused) {
      if (master && live) master.gain.setTargetAtTime(paused ? 0 : effects, live.currentTime, 0.05);
    },
    dispose() {
      gone = true;
      if (!master || !live) return;
      master.gain.setTargetAtTime(0, live.currentTime, 0.08);
      setTimeout(() => {
        for (const l of loops) l.stop();
        master.disconnect();
      }, 500);
    },
  };
}
