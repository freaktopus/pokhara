// How much the game draws: High on every device unless the player picks Medium or Low in the settings (remembered).
// The engine scales what it draws (engine/game/src/quality.rs); this file keeps the choice and sizes the picture, and
// quality-ui.ts shows it.
// Nothing changes by itself, however slow the machine: only the player's choice does (tests/perf/rough.mjs weak).

export const LEVELS = ['high', 'medium', 'low'] as const;
export type Level = (typeof LEVELS)[number];

const KEY = 'saptara.quality';
const TOLD = 'saptara.slow-note';

const read = (key: string) => {
  try {
    return localStorage.getItem(key);
  } catch {
    return null; // storage blocked: the choice lasts for this visit
  }
};
const write = (key: string, value: string) => {
  try {
    localStorage.setItem(key, value);
  } catch {
    // as above
  }
};

const stored = read(KEY);
let level: Level = LEVELS.find((l) => l === stored) ?? 'high';
const listeners = new Set<() => void>();

export const quality = {
  get level(): Level {
    return level;
  },
  /** The level as the engine's `set_quality` takes it. */
  get engine(): number {
    return { low: 0, medium: 1, high: 2 }[level];
  },
  set(next: Level): void {
    level = next;
    write(KEY, next);
    listeners.forEach((f) => f());
  },
  onChange(f: () => void): void {
    listeners.add(f);
  },
};

/**
 * Pixels the game draws per CSS pixel: the screen's own up to 2 on High (a phone's third row of dots is lost on the
 * eye and costs more than twice the work), 1.5 on Medium and 1 on Low.
 */
export const pixelCap = (l: Level) => ({ high: 2, medium: 1.5, low: 1 })[l];

/** True once the frame rate has stayed under 20 for `seconds` in a row; frames over half a second don't count. */
export function createSlowWatch(seconds = 25) {
  let time = 0, frames = 0, slow = 0;
  return (ms: number): boolean => {
    if (ms > 500) return false;
    time += ms;
    frames++;
    if (time < 1000) return false;
    slow = (frames * 1000) / time < 20 ? slow + 1 : 0;
    time = frames = 0;
    return slow >= seconds;
  };
}

/**
 * Sizes the engine's picture inside `view`, the canvas's parent: the engine always fills it at the screen's pixel
 * ratio, so a smaller box stretched back over the screen draws fewer pixels while the HTML over it stays sharp.
 * `frame` is called every animation frame while the game runs.
 */
export function createPicture(view: HTMLElement, slow: () => void) {
  let watch: ReturnType<typeof createSlowWatch> | null = read(TOLD) ? null : createSlowWatch();
  let last = 0, shown = 0;
  const size = () => {
    const ratio = window.devicePixelRatio || 1;
    const s = Math.min(1, pixelCap(level) / ratio);
    if (s === shown) return;
    shown = s;
    view.style.width = view.style.height = `${100 * s}%`;
    view.style.transform = s === 1 ? '' : `scale(${1 / s})`;
  };
  quality.onChange(size);
  size();
  return {
    /** CSS pixels on screen per CSS pixel of the engine's canvas, for places the engine gives in its own. */
    get stretch(): number {
      return 1 / shown;
    },
    frame(now: number): void {
      const ms = now - last;
      last = now;
      if (level !== 'low' && watch?.(ms)) {
        watch = null;
        write(TOLD, '1');
        slow();
      }
      size(); // also follows the window to a screen with another pixel ratio
    },
  };
}
