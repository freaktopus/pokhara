import '../../src/ui/landing/landing.css';
import '../../src/core/game.css';
import { createGames } from '../../src/core/games/host';
import { onGameEvent, type GameId } from '../../src/core/games/types';
import { createNet } from '../../src/core/net';
import data from '../../content/games.json';

// A bench for the place games without the city's engine: ?game=baghchal&lang=ne, and ?server=ws://…&name=… to play with
// others in the first world. Used by tests/perf/games.mjs.
const q = new URLSearchParams(location.search);
const lang = q.get('lang') === 'ne' ? 'ne' : 'en';
const game = (q.get('game') ?? 'baghchal') as GameId;
const place = data.places.findIndex((p) => p.id === game);
const url = q.get('server') ?? 'ws://127.0.0.1:1';
const net = createNet(url, WebSocket, null);
const events: unknown[] = [];
onGameEvent((e) => events.push(e));
if (q.get('server')) {
  const name = q.get('name') ?? 'Asha';
  await net.connect();
  await net.login(name, 'momo-lover-1').catch(() => net.register(name, 'momo-lover-1'));
  await net.join('phewa');
}
const lab = document.querySelector<HTMLElement>('#lab')!;
lab.className = 'game is-on';
const none = new Float32Array(0);
const games = createGames(
  { set_others: () => {}, set_rides: () => {}, others_on_screen: () => none, set_emote: () => {}, take_events: () => none, choose_flight: () => {}, look: () => {}, respawn: () => {}, sky_state: () => none },
  'pokhara', lang, (at) => [at[0] * 1e5, at[1] * 1e5], net, () => {},
);
lab.append(games.el);
const at = data.places[place].at;
const state = [at[0] * 1e5, 0, at[1] * 1e5, 0, 0, 3];
const frame = () => {
  games.update(state);
  requestAnimationFrame(frame);
};
frame();
addEventListener('keydown', (e) => games.key(e));
if (!q.has('wait')) setTimeout(() => dispatchEvent(new KeyboardEvent('keydown', { code: 'KeyE' })), 50);
Object.assign(window, { games, events, net });
