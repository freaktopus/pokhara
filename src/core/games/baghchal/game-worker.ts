import { random } from '../../audio.ts';
import { LEVELS, think, type Level } from './search.ts';
import type { Position } from './rules.ts';

// The old man thinks here, off the page's thread.
export interface Ask {
  id: number;
  at: Position;
  seen: number[];
  level: Level;
  /** How often his tiger spares a goat, instead of what the level has. */
  spare?: number;
  seed: number;
}
const post = (globalThis as unknown as { postMessage(m: unknown): void }).postMessage.bind(globalThis);
addEventListener('message', (e: MessageEvent<Ask>) => {
  const { id, at, seen, level, spare, seed } = e.data, s = LEVELS[level][at.turn];
  post({ id, thought: think(at, new Set(seen), { ...s, spare: spare ?? s.spare }, random(seed)) });
});
