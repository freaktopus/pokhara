# Spec: games in real places

Games you find by walking to where people really play them, alone or with others in your world. Content: `content/games.json`. Page: `src/core/games/`. Server: `engine/server/src/rooms.rs`. The first is bagh-chal, the second changa.

## Rules for every place's game

- **P1 In the place.** A person waits there with their name over them; the place is on the full map. Walking up (or rolling up slowly) shows one line, *Sit down to bagh-chal*, and E or a tap opens it. The city rests out of focus behind the game; leaving puts you back where you stood.
- **P2 Loaded when you come near.** A game's code, shapes, surfaces and sounds are fetched when the player walks up, never before (`npm run budget` holds `public/games` to its own limit).
- **P3 Playable at once.** No menu and no page of rules: whoever waits there teaches a rule the first time it matters, once.
- **P4 Everyone.** Keyboard, mouse and touch; from 360 px wide; English and Nepali; reduced motion; bagh-chal also by screen reader.
- **P5 No pressure.** No streaks, countdown offers or paid chance.
- **P6 Rupees only from the server**, and only for rounds it has decided itself. A round of bagh-chal alone pays nothing: its moves can't be proven. A round of changa is flown again by the server, so it can be.

## Bagh-chal

Four tigers start on the corners of a five by five board, twenty goats beside it. Goats move first.

- Every point joins its row and column; every other point, starting with the corners, has the diagonals too.
- Goats: one is placed each turn on any empty point; placed goats stay still until all twenty are down. Then one moves a step along a line.
- Tigers move from the first turn: a step along a line, or a jump in a straight line over one goat to the empty point behind it, which takes the goat. One jump a turn, never over a tiger or two goats. Taking is a choice.
- The tigers win with the fifth goat. The goats win when no tiger can move.
- Once every goat is down, a move may not bring back a position that has already been since the last goat was placed or taken. A player with no other move, or 80 moves in a row without a goat placed or taken, makes the game even.

`src/core/games/baghchal/rules.ts` and `engine/server/src/baghchal.rs` are the same rules; both play `engine/server/tests/baghchal-games.json` move for move. Hajurba (`search.ts`, in a worker) looks ahead by alpha-beta search; his three levels differ in how far he looks, how careless he is and how often his tigers spare a goat (`LEVELS`), and `node tests/perf/baghchal.mjs` plays them against each other. The goats are much the harder side to learn: while you learn he spares most goats, fewer after each round you win and more again after one you lose (`SPARE`), and none is ever taken before the first warning has been seen. A first-time player is shown the first move.

## Changa

Kites from the shore at Lakeside, looking over the water to the Annapurnas, with two children of the neighbourhood beside you. It is played in the open city (`open` in `content/games.json`): the engine goes on, its camera stands behind the player, and the kites are drawn over its picture through the same lens (`changa/sky.ts`).

- The red kite goes where the hand points: mouse, finger or arrow keys. Four neighbours put theirs up one after another, the first already drifting across the player's line, so something happens before anyone has read a word.
- Where two lines cross they rub. Each wears by how fast the *other* kite moves; a worn line shows coral and trembles. The one worn through parts, everyone shouts "चङ्गा चेट!", and the kite sails down over the lake. A cut player has another kite up in two seconds.
- A round is 75 seconds. Neighbours grow bolder and quicker with each kite cut. Nobody is ever hurt and no coated or sharp line is shown or spoken of.

`src/core/games/changa/rules.ts` and `engine/server/src/changa.rs` are the same flight, tick for tick; both fly `engine/server/tests/changa-flights.json` to the same count. The page asks for a round, the server gives its seed; afterwards the page sends where the hand was, and the server flies the round again and pays 2 rupees for each kite cut, at most 30 a round and 100 a day. A record sooner than 73 s after its seed, or without one, counts for nothing.

Whoever else flies there in the same world is in the same sky, up to four together (`Skies` in `changa.rs`). Nobody waits or chooses: each has their own round and their own neighbours, and other players' kites, with their names, come up as they start and go as they end. Each sees the others from across, mirrored, their lines from the right. The server lets the players' lines rub by the same rule, from where each says their kite is, and says whose was cut; a kite cut from another player counts and pays like a neighbour's. Alone, or offline, there are only the neighbours.

| t | Fields | Notes |
| --- | --- | --- |
| `fly` | | a round begins → `fly` with its `seed`, and `sky` when this server has shared skies |
| `kite` | `x`, `y` | where the player's kite is, 10 times a second → to the others in that sky `kite` (`id`, `x`, `y`, `wear`, `mine`: how worn the hearer's line is), and to all of it `cut` (`id`, `by`) when a line parts |
| `flown` | `log`, `lost` | `lost`: the ticks at which other players cut the kite, no more than the server dealt. `log`: 1500 pairs of characters, the hand's step across and up (0–63, `A`–`Z a`–`z 0`–`9 - _`) 20 times a second → `rupees` (`why`: `changa`), or `error` `bad_score` |

## Rooms (WebSocket, beside the messages in shared-world.md)

Client → server, signed in and in a world:

| t | Fields | Notes |
| --- | --- | --- |
| `rooms` | | → `rooms` |
| `sit` | `game`, `room`?, `watch`? | takes a seat, or one's own again after a lost connection. Without `room`: with whoever waits, else a new room. A full room, or `watch`, is watched → `room`, or `error` `no_room` |
| `play` | `m` | a move; bagh-chal's is `[from, to]`, points 0–24 row by row, `from` 25 for a goat placed. A move that isn't allowed changes nothing → `room` |
| `invite` | `id` | asks a player of the world, or everyone (0), to the open seat; once every 20 s |
| `again` | | wants another round; when both do, it starts with sides changed |
| `rise` | | gets up: a round under way goes to the other player |

Server → client:

| t | Fields | Notes |
| --- | --- | --- |
| `rooms` | `list`: `[{ room, game, names, open }]` | on asking, and to the world whenever it changes |
| `room` | `room`, `game`, `seats`: `[{ id, name, side, here }]`, `again`: `[id]`, `state` | everyone in the room, whenever a seat or round changes. Bagh-chal: side 0 goats, 1 tigers; `state` is `{ log: [[from, to], …], over }` |
| `play` | `id`, `m` | a move the server accepted, to everyone in the room, the mover too |
| `over` | `room`, `result` | bagh-chal: `[0 goats, 1 tigers or 2 even; 0 played out, 1 someone left, 2 a turn over three minutes]` |
| `invited` | `room`, `game`, `name` | someone waits for you |

A lost connection keeps its seat for 45 s. Finished rounds pay by `rupees` (`why`: the game's id): 30 for winning, 20 for an even game, 10 for losing one played to its end, to at most 200 a day, and only rounds of 20 moves and a minute or more.
