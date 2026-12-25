import type { Net, ServerMsg } from '../net';
import type { GameId } from './types';

// Playing a place's game with others (docs/specs/place-games.md, "Rooms"): the server seats players, checks every
// move, relays it and says who won.

export interface Seat {
  id: number;
  name: string;
  side: number;
  /** False while a player who lost the connection may still come back. */
  here: boolean;
}
export interface RoomInfo {
  room: number;
  game: GameId;
  names: string[];
  /** Room for another player. */
  open: boolean;
}
type RoomMsg = Extract<ServerMsg, { t: 'room' }>;

export interface Room {
  readonly id: number;
  readonly game: GameId;
  readonly seats: readonly Seat[];
  /** The server's state of the game, as its rules file describes. */
  readonly state: RoomMsg['state'];
  /** Who has asked for another round. */
  readonly again: readonly number[];
  readonly watching: boolean;
  send(m: readonly number[]): void;
  rematch(): void;
  invite(player: number): void;
  leave(): void;
  /** The seats or the whole state changed (someone sat down, a new round, coming back). */
  onRoom(fn: () => void): void;
  /** An accepted move, from anyone in the room including this player. */
  onPlay(fn: (id: number, m: number[]) => void): void;
  /** The round's result, in the game's own terms. */
  onOver(fn: (result: number[]) => void): void;
  /** Rupees the server paid for the round. */
  onPaid(fn: (rupees: number) => void): void;
}

/** Takes a seat (or a place to watch) and resolves with the room, or null when it can't. */
export function sit(net: Net, game: GameId, room?: number, watch = false): Promise<Room | null> {
  return new Promise((resolve) => {
    let at: RoomMsg | null = null;
    let changed: () => void = () => {}, played: (id: number, m: number[]) => void = () => {}, over: (r: number[]) => void = () => {}, paid: (n: number) => void = () => {};
    let moving = false; // our room closed while we were away: the next one is ours
    const me = net.me?.id;
    const off = [
      net.on('room', (msg) => {
        if (msg.game !== game || (at && msg.room !== at.room && !moving)) return;
        moving = false;
        const first = !at;
        at = msg;
        if (first) {
          clearTimeout(timer);
          resolve(view);
        } else changed();
      }),
      net.on('play', (msg) => at && played(msg.id, msg.m)),
      net.on('over', (msg) => at && msg.room === at.room && over(msg.result)),
      net.on('rupees', (msg) => at && msg.why === game && msg.delta && paid(msg.delta)),
      // Back after a lost connection: the server keeps the seat a while.
      net.on('joined', () => at && net.send({ t: 'sit', game, room: at.room, watch: view.watching })),
      net.on('error', (msg) => {
        if (msg.code !== 'no_room') return;
        if (!at) fail();
        else if (view.watching) {
          at = { ...at, seats: [] };
          changed();
        } else {
          moving = true;
          net.send({ t: 'sit', game });
        }
      }),
    ];
    const fail = () => {
      clearTimeout(timer);
      for (const f of off) f();
      resolve(null);
    };
    const timer = setTimeout(fail, 5000);
    const view: Room = {
      get id() {
        return at!.room;
      },
      game,
      get seats() {
        return at!.seats;
      },
      get state() {
        return at!.state;
      },
      get again() {
        return at!.again;
      },
      get watching() {
        return !at!.seats.some((s) => s.id === me);
      },
      send: (m) => net.send({ t: 'play', m: [...m] }),
      rematch: () => net.send({ t: 'again' }),
      invite: (id) => net.send({ t: 'invite', id }),
      leave() {
        net.send({ t: 'rise' });
        for (const f of off) f();
      },
      onRoom: (fn) => void (changed = fn),
      onPlay: (fn) => void (played = fn),
      onOver: (fn) => void (over = fn),
      onPaid: (fn) => void (paid = fn),
    };
    net.send({ t: 'sit', game, ...(room ? { room } : {}), ...(watch ? { watch } : {}) });
  });
}
