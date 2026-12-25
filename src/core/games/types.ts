import type { GameAudio } from './sound';
import type { Room } from './rooms';

export type Lang = 'en' | 'ne';
export type GameId = 'baghchal' | 'changa';

/** What the games tell the rest of Saptara (voices, passport). `speak` asks a character for a line; nobody may answer. */
export type GameEvent =
  | { kind: 'speak'; who: 'hajurba' | 'kids'; tag: string }
  | { kind: 'entered' | 'left'; game: GameId }
  /** A round finished. `against` is a player's name, or null for the old man or the neighbours; `count` is goats taken, or kites cut. */
  | { kind: 'finished'; game: GameId; outcome: 'won' | 'lost' | 'even'; against: string | null; level: number; count: number };

export interface Results {
  title: string;
  /** One or two short lines under it. */
  lines: string[];
  /** Starts again; the button's words. */
  again: { label: string; run: () => void };
}

export interface Context {
  /** The game's own layer; the 3D canvas goes in it, then its few words. */
  root: HTMLElement;
  lang: Lang;
  audio: GameAudio;
  /** The room this game is played in with others, or null when playing alone. */
  room: Room | null;
  /** The player's name in the shared world, or null. */
  me: { id: number; name: string } | null;
  emit(e: GameEvent): void;
  results(r: Results | null): void;
  /** Rewrites the line of keys along the foot. */
  keys(text: string): void;
  /** Asks to play this place's game with someone here: waits in a room, or takes an open seat. */
  together(): void;
  /** How many others are here to play with. */
  others(): number;
  /** A game played in the open city (`open` in content/games.json): the engine's camera, and where the player stands. */
  city: {
    /** The player's place on the ground. */
    readonly at: readonly [x: number, y: number, z: number];
    /** Which way the place looks, radians clockwise from north. */
    readonly facing: number;
    /** 0 by day … 1 at night. */
    readonly night: number;
    look(view: Float32Array): void;
  };
  /** The people of the place do an emote (avatars.rs): 3 dance, 4 cheer; 0 rest. */
  folk(emote: number): void;
  /** A round that the server counts: its seed (ours when offline), then its record; `paid` hears of the rupees. */
  round(): Promise<number>;
  finish(log: string, lost: readonly number[], paid: (rupees: number) => void): void;
  /** The sky shared with whoever else flies here, while a round lasts: silent when nobody does. */
  sky: {
    /** Says where the player's kite is. */
    kite(x: number, y: number): void;
    /** `kite`: where another player's is, how worn its line, and how worn they have made ours. `cut`: whose was cut, and by whom. */
    on(kite: (k: { id: number; name: string; x: number; y: number; wear: number; mine: number }) => void, cut: (id: number, by: number) => void): () => void;
  };
}

export interface PlaceGame {
  frame(dt: number, now: number): void;
  /** A key down or up, when it isn't the host's; true when used. */
  key(e: KeyboardEvent, down: boolean): boolean;
  pause(on: boolean): void;
  dispose(): void;
}

const heard = new Set<(e: GameEvent) => void>();
/** Listens to the games (voices.ts, the passport); returns the way to stop. */
export function onGameEvent(fn: (e: GameEvent) => void): () => void {
  heard.add(fn);
  return () => void heard.delete(fn);
}
export function emitGameEvent(e: GameEvent): void {
  for (const fn of heard) fn(e);
}
