import { digits } from '../../../ui/landing/i18n';
import type { Context, PlaceGame, Lang } from '../types';
import type { Ask } from './game-worker';
import { HAND, JUMPS, legal, make, newGame, trapped, undo, has, type Game, type Move, type Result, type Side } from './rules';
import { createBoardScene } from './scene';
import type { Level, Thought } from './search';

// Bagh-chal with the old man, or with another player over the server. The board says nearly everything; one line of
// words says whose turn it is, and he teaches a rule the first time it matters.

const TEXT = {
  en: {
    goats: 'Goats',
    tigers: 'Tigers',
    levels: ['Learning', 'Steady', 'Master'],
    place: 'Your turn. Place a goat.',
    moveGoat: 'Your turn. Move a goat.',
    moveTiger: 'Your turn. Move a tiger.',
    thinks: '{name} is thinking',
    oldMan: 'Hajurba (computer)',
    against: 'Against {name}',
    count: '{taken} of 5 goats taken',
    left: '{n} goats to place',
    leftOne: '1 goat to place',
    caught: '{n} of 4 tigers caught',
    undo: 'Take back',
    hint: 'Ask Hajurba',
    together: 'Play someone here',
    waiting: 'Waiting for someone to sit down. Hajurba will play you meanwhile.',
    satGoats: '{name} plays the tigers. You have the goats.',
    satTigers: '{name} plays the goats. You have the tigers.',
    call: 'Call the others',
    called: 'Called.',
    keys: 'Arrows and Enter · U take back · H ask · Esc rest',
    won: 'You won',
    lost: '{name} won',
    even: 'Even',
    goatsWon: 'Every tiger is shut in.',
    tigersWon: 'Five goats taken.',
    evenWhy: 'Nobody could get through. Well played, both.',
    leftWhy: '{name} had to go.',
    slowWhy: '{name} took more than three minutes over a move.',
    slowMe: 'More than three minutes went by without your move.',
    adviceGoat: [
      'A goat with something behind it can’t be jumped. Start along the edges.',
      'Leave the middle for last: a goat there can be jumped from every side.',
      'Shut one tiger into its corner first, then the next.',
    ],
    adviceTiger: ['Keep your tigers in the middle. In a corner they are easily shut in.'],
    paid: '+रु {n}',
    asks: '{name} wants to play again.',
    asked: 'Asking {name} for another game.',
    gone: 'The other seat was given up while you were away. Hajurba will play you.',
    againWon: 'Again, a little harder',
    again: 'Again',
    swap: 'Again, other side',
    tipGoat: 'Shut all four tigers in. They jump over goats, and five taken is too many.',
    tipJump: 'That tiger can jump your goat. Fill the point behind it, or back it up.',
    tipTiger: 'Take five goats. A tiger walks along the lines, or jumps a goat into an empty point.',
    tipDown: 'All twenty are down. Now walk them along the lines and shut the tigers in.',
    tipCaught: 'That one can’t move now. Three more.',
    tipRepeat: 'That would bring back an earlier position, so it isn’t allowed.',
    watching: '{a} (goats) and {b} (tigers)',
    away: '{name} lost the connection. Keeping the seat for a moment.',
    empty: 'empty',
    goat: 'goat',
    tiger: 'tiger',
    placed: 'goat on {to}',
    moved: '{who} from {from} to {to}',
    jumped: 'tiger from {from} over a goat to {to}',
  },
  // Nepali strings: please have a native speaker review changes.
  ne: {
    goats: 'बाख्रा',
    tigers: 'बाघ',
    levels: ['सिक्दै', 'बराबरी', 'उस्ताद'],
    place: 'तपाईंको पालो। बाख्रा राख्नुहोस्।',
    moveGoat: 'तपाईंको पालो। बाख्रा सार्नुहोस्।',
    moveTiger: 'तपाईंको पालो। बाघ सार्नुहोस्।',
    thinks: '{name} सोच्दै हुनुहुन्छ',
    oldMan: 'हजुरबा (कम्प्युटर)',
    against: '{name}सँग खेल्दै',
    count: '५ मध्ये {taken} बाख्रा लगियो',
    left: '{n} बाख्रा राख्न बाँकी',
    leftOne: '{n} बाख्रा राख्न बाँकी',
    caught: '४ मध्ये {n} बाघ थुनिए',
    undo: 'फिर्ता लिनुहोस्',
    hint: 'हजुरबालाई सोध्नुहोस्',
    together: 'यहाँका साथीसँग खेल्नुहोस्',
    waiting: 'कोही बस्न आउला। त्यतिन्जेल हजुरबासँग खेल्नुहोस्।',
    satGoats: '{name}का बाघ, तपाईंका बाख्रा।',
    satTigers: '{name}का बाख्रा, तपाईंका बाघ।',
    call: 'साथीहरूलाई बोलाउनुहोस्',
    called: 'बोलाइयो।',
    keys: 'तीर र Enter · U फिर्ता · H सोध्न · Esc आराम',
    won: 'तपाईंले जित्नुभयो',
    lost: '{name}ले जित्नुभयो',
    even: 'बराबर',
    goatsWon: 'चारै बाघ थुनिए।',
    tigersWon: 'बाघले पाँच बाख्रा लगे।',
    evenWhy: 'कसैले बाटो पाएनन्। दुवैले राम्रो खेल्नुभयो।',
    leftWhy: '{name} जानुपर्‍यो।',
    slowWhy: '{name}ले एउटा चालमा तीन मिनेटभन्दा बढी लगाउनुभयो।',
    slowMe: 'तीन मिनेटसम्म तपाईंको चाल आएन।',
    adviceGoat: [
      'पछाडि भरिएको बाख्रा नाघ्न मिल्दैन। किनारबाट सुरु गर्नुहोस्।',
      'बीचमा अन्तिममा राख्नुहोस्। त्यहाँको बाख्रा जताबाट पनि नाघ्न सकिन्छ।',
      'पहिले एउटा बाघ कुनामै थुन्नुहोस्, अनि अर्को।',
    ],
    adviceTiger: ['बाघ बीचमा राख्नुहोस्। कुनामा सजिलै थुनिन्छ।'],
    paid: '+रु {n}',
    asks: '{name} फेरि खेल्न चाहनुहुन्छ।',
    asked: '{name}लाई फेरि खेल्न सोध्दै।',
    gone: 'तपाईं नहुँदा अर्को ठाउँ खाली भयो। अब हजुरबासँग खेल्नुहोस्।',
    againWon: 'फेरि, अलि गाह्रो',
    again: 'फेरि',
    swap: 'फेरि, पक्ष साटेर',
    tipGoat: 'चारै बाघ थुन्नुहोस्। बाघ बाख्रा नाघ्छ; पाँचवटा लगे बाघले जित्छ।',
    tipJump: 'त्यो बाघले बाख्रा नाघ्न सक्छ। पछाडिको ठाउँ भर्नुहोस्।',
    tipTiger: 'पाँच बाख्रा लिनुहोस्। बाघ रेखामा हिँड्छ, वा बाख्रा नाघेर खाली ठाउँमा जान्छ।',
    tipDown: 'बीसै बाख्रा राखिए। अब रेखामा सार्दै बाघ थुन्नुहोस्।',
    tipCaught: 'त्यो बाघ अब हल्लिन सक्दैन। अझै तीन।',
    tipRepeat: 'यसले पहिलेकै अवस्था फर्काउँछ, त्यसैले मिल्दैन।',
    watching: '{a} (बाख्रा) र {b} (बाघ)',
    away: '{name}को सम्पर्क टुट्यो। एकछिन ठाउँ राखिएको छ।',
    empty: 'खाली',
    goat: 'बाख्रा',
    tiger: 'बाघ',
    placed: '{to} मा बाख्रा',
    moved: '{from} बाट {to} मा {who}',
    jumped: 'बाघ {from} बाट बाख्रा नाघेर {to} मा',
  },
} satisfies Record<Lang, Record<string, string | string[]>>;

const PREFS = 'saptara.baghchal';
/** While you learn, his tigers spare a goat this often: less with each round you win, more again when you lose. */
const SPARE = [0.85, 0.65, 0.45, 0.25];
interface Prefs {
  side: Side;
  level: Level;
  /** How far into SPARE. */
  step: number;
  taught: string[];
}
function load(): Prefs {
  try {
    const p = JSON.parse(localStorage.getItem(PREFS) ?? '{}') as Partial<Prefs>;
    return { side: p.side === 'tiger' ? 'tiger' : 'goat', level: ([1, 2, 3] as const).find((l) => l === p.level) ?? 1, step: SPARE[Number(p.step)] ? Number(p.step) : 0, taught: Array.isArray(p.taught) ? p.taught.filter((x) => typeof x === 'string') : [] };
  } catch {
    return { side: 'goat', level: 1, step: 0, taught: [] };
  }
}

/** Goats the tigers could take right now. */
export const threatened = (g: Game): number[] =>
  Array.from({ length: 25 }, (_, p) => p).filter((over) => has(g.at.goats, over) && JUMPS.some((js, t) => has(g.at.tigers, t) && js.some(([o, to]) => o === over && !has(g.at.goats | g.at.tigers, to))));

export async function create(c: Context): Promise<PlaceGame> {
  const t = TEXT[c.lang];
  const say = (s: string, vars: Record<string, string | number> = {}) => s.replace(/\{(\w+)\}/g, (_, k: string) => String(vars[k] ?? ''));
  const prefs = load();
  const save = () => {
    try {
      localStorage.setItem(PREFS, JSON.stringify(prefs));
    } catch {
      // blocked storage: he forgets what he taught you
    }
  };
  c.audio.load(['stone-1', 'stone-2', 'stone-3', 'brass-1', 'brass-2', 'take', 'madal-dhin', 'madal-taang']);
  const scene = await createBoardScene(c.root);
  c.audio.loop('hills').set(0.55); // the birds in the pipal
  const bar = document.createElement('div');
  bar.className = 'bc gloss';
  bar.innerHTML = `
    <p class="bc-foe"></p>
    <p class="bc-turn" aria-live="polite"></p>
    <p class="bc-tip" aria-live="polite"></p>
    <p class="sr-only" aria-live="assertive"></p>
    <div class="bc-set">
      <div class="bc-choice" role="group" data-k="side"></div>
      <div class="bc-choice" role="group" data-k="level"></div>
      <button type="button" class="pg-link" data-k="undo"></button>
      <button type="button" class="pg-link" data-k="hint"></button>
      <button type="button" class="pg-link" data-k="together"></button>
    </div>`;
  c.root.append(bar);
  const $ = <T extends HTMLElement>(s: string) => bar.querySelector<T>(s)!;
  const foeLine = $('.bc-foe'), turnLine = $('.bc-turn'), tipLine = $('.bc-tip'), undoButton = $<HTMLButtonElement>('[data-k=undo]'), hintButton = $<HTMLButtonElement>('[data-k=hint]'), togetherButton = $<HTMLButtonElement>('[data-k=together]');
  const spoken = $('.sr-only');
  undoButton.textContent = t.undo;
  hintButton.textContent = t.hint;
  c.keys(t.keys);

  const worker = new Worker(new URL('./game-worker.ts', import.meta.url), { type: 'module' });
  let asked = 0;
  const waiting = new Map<number, (th: Thought | null) => void>();
  worker.onmessage = (e: MessageEvent<{ id: number; thought: Thought | null }>) => {
    waiting.get(e.data.id)?.(e.data.thought);
    waiting.delete(e.data.id);
  };
  const ask = (level: Level, spare?: number) =>
    new Promise<Thought | null>((done) => {
      waiting.set(++asked, done);
      worker.postMessage({ id: asked, at: g.at, seen: [...g.seen], level, spare, seed: (Math.random() * 2 ** 32) >>> 0 } satisfies Ask);
    });

  let g = newGame();
  let me: Side = prefs.side;
  let cursor = 12, keys = false; // the keyboard's point, shown once the keys are used
  let held = -1; // the piece picked up
  let busy = false; // a piece is in the air
  let round = 0; // moves of an earlier round are forgotten
  let down: { p: number; x: number; y: number; was: number } | null = null;
  let paused = false, over = false;
  let sent = false; // our move is with the server
  let ending: { result: Result; why: number } | null = null, paid = 0, table = ''; // the round that ended, and who sits where
  const queue: [number, number][] = []; // the other player's moves that came while a piece was in the air

  const shared = () => (c.room && c.room.seats.length === 2 ? c.room : null);
  const foe = () => shared()?.seats.find((s) => s.id !== c.me?.id)?.name ?? t.oldMan;
  const mine = () => !over && !sent && !g.result && !c.room?.watching && g.at.turn === me;

  function tip(id: string, text: string, once = true): void {
    if (once && prefs.taught.includes(id)) return;
    if (once) prefs.taught.push(id), save();
    tipLine.textContent = text;
    c.emit({ kind: 'speak', who: 'hajurba', tag: `teach-${id}` });
  }

  function refresh(): void {
    const room = shared();
    const tigersCaught = Array.from({ length: 25 }, (_, p) => p).filter((p) => has(g.at.tigers, p) && trapped(g.at, p)).length;
    foeLine.textContent = c.room?.watching ? '' : say(t.against, { name: foe() });
    turnLine.replaceChildren(
      Object.assign(document.createElement('b'), { textContent: g.result ? '' : c.room?.watching ? (ending ? headline() : room ? say(t.watching, { a: seatName(0), b: seatName(1) }) : '') : mine() ? (me === 'tiger' ? t.moveTiger : g.at.hand ? t.place : t.moveGoat) : say(t.thinks, { name: foe() }) }),
      Object.assign(document.createElement('span'), { innerHTML: [g.at.hand ? say(g.at.hand === 1 ? t.leftOne : t.left, { n: num(g.at.hand) }) : '', say(t.count, { taken: num(g.at.taken) }), tigersCaught ? say(t.caught, { n: num(tigersCaught) }) : ''].filter(Boolean).map((x) => `<em>${x}</em>`).join('<i> · </i>') }),
    );
    for (const b of bar.querySelectorAll<HTMLButtonElement>('.bc-choice button')) b.setAttribute('aria-pressed', String(b.dataset.v === (b.parentElement!.dataset.k === 'side' ? me : String(prefs.level))));
    for (const el of bar.querySelectorAll<HTMLElement>('.bc-choice')) el.hidden = !!room || !!c.room?.watching;
    undoButton.disabled = busy || g.log.length < (me === 'goat' ? 1 : 2);
    hintButton.disabled = busy || !mine();
    const sitting = c.room && !c.room.watching;
    undoButton.hidden = hintButton.hidden = !!room || !!c.room?.watching;
    togetherButton.hidden = !!room || (!c.room && !c.others());
    togetherButton.textContent = sitting ? t.call : t.together;
    scene.warn(mine() && me === 'goat' && !room && prefs.level === 1 ? threatened(g) : []);
  }
  const num = (n: number) => digits(c.lang, n); // not toLocaleString: Chrome may know no Nepali
  /** A point's name for a screen reader: A1 is the near left corner. */
  const named = (p: number) => 'ABCDE'[p % 5] + num(5 - Math.floor(p / 5));
  const spell = (m: Move, by: Side) => say(m.from === HAND ? t.placed : m.over >= 0 ? t.jumped : t.moved, { who: t[by], from: m.from === HAND ? '' : named(m.from), to: named(m.to) });
  const seatName = (side: number) => c.room?.seats.find((s) => s.side === side)?.name ?? '';

  function drop(): void {
    held = -1;
    scene.pick(-1, []);
  }
  function pick(p: number): boolean {
    const to = legal(g).filter((m) => m.from === p).map((m) => m.to);
    if (!to.length) return false;
    held = p;
    scene.pick(p, to);
    c.audio.play(me === 'tiger' ? 'brass-2' : 'stone-2', 0.25, 1.25);
    return true;
  }

  /** Plays a move on the board and lets the other side answer. */
  async function go(from: number, to: number): Promise<void> {
    const r = round, before = g.at;
    if (!make(g, from, to)) return;
    const m = g.log[g.log.length - 1];
    busy = true;
    drop();
    scene.cursor(-1);
    if (!tipLine.dataset.keep) tipLine.textContent = '';
    delete tipLine.dataset.keep;
    refresh();
    spoken.textContent = spell(m, before.turn);
    await scene.move(m, g.at);
    if (r !== round) return;
    busy = false;
    react(m, before.taken);
    if (g.result) return finish(g.result, 0);
    refresh();
    const next = queue.shift();
    if (next) return go(...next);
    if (!c.room?.watching && !shared() && g.at.turn !== me) void reply();
  }
  function react(m: Move, taken: number): void {
    if (g.at.taken > taken) c.emit({ kind: 'speak', who: 'hajurba', tag: me === 'tiger' ? 'lost-goat' : 'took-goat' });
    if (shared()) return;
    if (me === 'goat' && g.at.turn === 'goat' && threatened(g).length) tip('jump', t.tipJump);
    else if (me === 'goat' && !g.at.hand && m.from !== HAND) tip('down', t.tipDown);
    if (me === 'goat' && Array.from({ length: 25 }, (_, p) => p).some((p) => has(g.at.tigers, p) && trapped(g.at, p))) tip('caught', t.tipCaught);
  }

  async function reply(): Promise<void> {
    const r = round, since = performance.now();
    // Until you have seen what a jump threatens, he never takes: the ember and his word come first.
    const th = await ask(prefs.level, me === 'goat' && prefs.level === 1 ? (prefs.taught.includes('jump') ? SPARE[prefs.step] : 1) : undefined);
    // He takes a moment even when it's easy, longer when he sees trouble.
    const pause = Math.max(0, 420 + (th && th.score < -300 ? 500 : 0) + Math.random() * 350 - (performance.now() - since));
    await new Promise((done) => setTimeout(done, pause));
    while (paused && r === round) await new Promise((done) => setTimeout(done, 120));
    if (r === round && th && !shared()) await go(th.move.from, th.move.to);
  }

  const outcome = (result: Result) => (result === 'draw' ? 'even' : result === me ? 'won' : 'lost');
  function headline(): string {
    const { result } = ending!;
    if (result === 'draw') return t.even;
    if (c.room?.watching) return say(t.lost, { name: seatName(result === 'goat' ? 0 : 1) });
    return result === me ? t.won : say(t.lost, { name: foe() });
  }
  /** `why`: 0 played out, 1 the other player left, 2 a turn that never ended. */
  function finish(result: Result, why: number): void {
    over = true;
    ending = { result, why };
    refresh();
    scene.end(result);
    const room = shared(), how = outcome(result), name = foe(), r = round;
    if (c.room?.watching) return;
    c.emit({ kind: 'finished', game: 'baghchal', outcome: how, against: room ? name : null, level: prefs.level, count: g.at.taken });
    if (!room) c.emit({ kind: 'speak', who: 'hajurba', tag: how === 'won' ? 'beaten' : how === 'lost' ? 'won' : 'even' });
    for (const [k, at] of (how === 'lost' ? [0] : [0, 180, 300, 520]).entries()) setTimeout(() => c.audio.play(k === 1 || k === 2 ? 'madal-taang' : 'madal-dhin', 0.5), at);
    const reason = why === 1 ? say(t.leftWhy, { name }) : why === 2 ? (how === 'won' ? say(t.slowWhy, { name }) : t.slowMe) : result === 'draw' ? t.evenWhy : result === 'goat' ? t.goatsWon : t.tigersWon;
    const title = headline(), harder = !room && how === 'won' && prefs.level < 3;
    const learning = !room && me === 'goat' && prefs.level === 1;
    if (learning && how === 'lost') prefs.step = Math.max(0, prefs.step - 1), save();
    const advice = me === 'goat' ? t.adviceGoat : t.adviceTiger, word = !room && how === 'lost' ? advice[Math.floor(Math.random() * advice.length)] : '';
    sheet = () => {
      if (r !== round) return;
      const asks = shared()?.again.some((id) => id !== c.me?.id);
      c.results({
        title,
        lines: [reason, word, paid ? say(t.paid, { n: num(paid) }) : '', asks ? say(t.asks, { name }) : ''].filter(Boolean),
        again: {
          label: harder ? t.againWon : shared() ? t.swap : t.again,
          run() {
            sheet = null;
            const still = shared();
            if (still) {
              tipLine.textContent = say(t.asked, { name });
              return still.rematch();
            }
            if (harder && learning && prefs.step < SPARE.length - 1) prefs.step++;
            else if (harder) prefs.level = (prefs.level + 1) as Level;
            save();
            start();
          },
        },
      });
    };
    setTimeout(() => sheet?.(), 1300);
  }
  let sheet: (() => void) | null = null; // shows the end of the round, or shows it again with what's new

  const sides: Result[] = ['goat', 'tiger', 'draw'];
  const record = () => c.room?.state as { log?: unknown; over?: unknown } | null | undefined;
  const logOf = () => (Array.isArray(record()?.log) ? (record()!.log as unknown[]) : []);
  const seated = () => shared()?.seats.map((s) => `${s.id}:${s.side}`).join() ?? '';

  function start(note = ''): void {
    const r = ++round;
    g = newGame();
    busy = over = sent = false;
    ending = sheet = null;
    paid = 0;
    queue.length = 0;
    held = -1;
    tipLine.textContent = '';
    const room = shared(), fresh = seated() !== table;
    let first = false;
    table = seated();
    if (room) {
      me = room.watching || room.seats.find((s) => s.id === c.me?.id)?.side === 0 ? 'goat' : 'tiger';
      for (const m of logOf()) if (Array.isArray(m)) make(g, Number(m[0]), Number(m[1]));
      if (fresh && !room.watching) tipLine.textContent = say(me === 'goat' ? t.satGoats : t.satTigers, { name: foe() });
      away();
    } else {
      me = prefs.side;
      first = !c.room && !prefs.taught.includes(me);
      if (note || c.room) tipLine.textContent = note || t.waiting;
      else if (me === 'tiger') tip('tiger', t.tipTiger);
      else tip('goat', t.tipGoat);
    }
    if (tipLine.textContent) tipLine.dataset.keep = '1';
    c.results(null);
    scene.set(g.at, me);
    refresh();
    const done = record()?.over;
    if (room && Array.isArray(done)) return finish(sides[Number(done[0])] ?? 'draw', Number(done[1]));
    if (!room && !c.room?.watching && g.at.turn !== me) void reply();
    if (!room) c.emit({ kind: 'speak', who: 'hajurba', tag: 'begin' });
    // Someone who has never sat here is shown the first move, once they have had a look at the board.
    if (first) setTimeout(() => g.log.length < (me === 'goat' ? 1 : 2) && r === round && void help(), 2200);
  }
  /** Says when the other player's connection is lost, and stops saying it when they're back. */
  function away(): void {
    const gone = shared()?.seats.find((s) => !s.here);
    if (gone) tipLine.textContent = say(t.away, { name: gone.name });
    else if (tipLine.dataset.away) tipLine.textContent = '';
    if (gone) tipLine.dataset.away = '1';
    else delete tipLine.dataset.away;
  }

  /** A point chosen by finger, mouse or key. */
  function choose(p: number): void {
    if (!mine() || busy || p < 0) return;
    if (g.at.turn === 'goat' && g.at.hand) return play(HAND, p);
    if (held >= 0 && p !== held && !has(me === 'goat' ? g.at.goats : g.at.tigers, p)) return play(held, p);
    if (p === held) return drop();
    if (!pick(p)) drop();
  }
  function play(from: number, to: number): void {
    if (!legal(g).some((m) => m.from === from && m.to === to)) {
      // Only a repeated position needs explaining; other points simply don't take a piece.
      const steps = Math.max(Math.abs((from % 5) - (to % 5)), Math.abs(Math.floor(from / 5) - Math.floor(to / 5)));
      if (from !== HAND && steps === 1 && !has(g.at.goats | g.at.tigers, to) && ((from % 5) === (to % 5) || Math.floor(from / 5) === Math.floor(to / 5) || from % 2 === 0)) tipLine.textContent = t.tipRepeat;
      return drop();
    }
    const room = shared();
    if (room) {
      sent = true;
      room.send([from, to]);
      drop();
      refresh();
    } else void go(from, to);
  }

  scene.onLand((what, x) => {
    const pan = x / 6, any = 1 + Math.floor(Math.random() * 3), rate = 0.94 + Math.random() * 0.12;
    if (what === 'goat') c.audio.play(`stone-${any}`, 0.6, rate, pan);
    else c.audio.play(`brass-${1 + (any % 2)}`, 0.6, rate, pan);
    if (what === 'take') c.audio.play('take', 0.7, 1, pan);
  });
  const canvas = scene.stage.canvas;
  const spot = (e: PointerEvent) => {
    const r = canvas.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top] as const;
  };
  canvas.addEventListener('pointerdown', (e) => {
    if (e.button || busy) return;
    keys = false;
    const [x, y] = spot(e), p = scene.point(x, y);
    down = { p, x, y, was: held };
    canvas.setPointerCapture(e.pointerId);
    const own = mine() && !(me === 'goat' && g.at.hand) && p >= 0 && has(me === 'goat' ? g.at.goats : g.at.tigers, p);
    if (own && p !== held && !pick(p)) drop();
  });
  canvas.addEventListener('pointermove', (e) => {
    const [x, y] = spot(e);
    if (down && held >= 0 && held === down.p && Math.hypot(x - down.x, y - down.y) > 9) scene.drag(x, y);
    else if (e.pointerType === 'mouse' && !busy) {
      const p = scene.point(x, y);
      const fits = mine() && p >= 0 && (me === 'goat' && g.at.hand ? !has(g.at.goats | g.at.tigers, p) : held >= 0 ? legal(g).some((m) => m.from === held && m.to === p) : has(me === 'goat' ? g.at.goats : g.at.tigers, p));
      scene.cursor(fits ? p : -1);
      canvas.style.cursor = fits ? 'pointer' : '';
    }
  });
  const up = (e: PointerEvent) => {
    if (!down) return;
    const [x, y] = spot(e), p = scene.point(x, y), start = down;
    down = null;
    if (e.type === 'pointercancel') return drop();
    if (p !== start.p && held === start.p && held >= 0) {
      if (Math.hypot(x - start.x, y - start.y) > 9) return p >= 0 ? play(held, p) : drop(); // let go over a point
    } else if (p === start.p && !(held === p && start.was !== p)) choose(p); // a tap; the press already picked a piece up
  };
  canvas.addEventListener('pointerup', up);
  canvas.addEventListener('pointercancel', up);

  const choices = (k: 'side' | 'level', items: [string, string][]) =>
    $(`[data-k=${k}]`).append(
      ...items.map(([v, label]) => {
        const b = document.createElement('button');
        b.type = 'button';
        b.dataset.v = v;
        b.textContent = label;
        b.onclick = () => {
          if (k === 'side') prefs.side = v as Side;
          else prefs.level = Number(v) as Level;
          save();
          // A new side is a new game; a new strength starts with his next move.
          if (k === 'side' || over || !g.log.length) start();
          else refresh();
          c.root.focus({ preventScroll: true });
        };
        return b;
      }),
    );
  choices('side', [['goat', t.goats], ['tiger', t.tigers]]);
  choices('level', t.levels.map((l, i) => [String(i + 1), l]));
  function takeBack(): void {
    if (shared() || busy) return;
    // Back to the player's own last choice.
    const n = g.at.turn === me ? 2 : 1;
    if (g.log.length < n) return;
    round++;
    g = undo(g, n);
    over = false;
    c.results(null);
    drop();
    scene.set(g.at, me);
    refresh();
    c.audio.play('stone-2', 0.4, 0.9);
    if (g.at.turn !== me) void reply();
  }
  async function help(): Promise<void> {
    if (!mine() || busy || shared()) return;
    const r = round, n = g.log.length;
    c.emit({ kind: 'speak', who: 'hajurba', tag: 'hint' });
    const th = await ask(3);
    if (r === round && n === g.log.length && th) scene.show(th.move);
  }
  undoButton.onclick = () => (takeBack(), c.root.focus({ preventScroll: true }));
  hintButton.onclick = () => (void help(), c.root.focus({ preventScroll: true }));
  togetherButton.onclick = () => {
    if (!c.room || c.room.watching) return c.together();
    c.room.invite(0);
    tipLine.textContent = t.called;
    tipLine.dataset.keep = '1';
    c.root.focus({ preventScroll: true });
  };

  c.room?.onRoom(() => {
    sent = false;
    // The server's record is the game: a new pair, a new round, or a board that isn't ours is set up afresh.
    if (shared()) {
      if (seated() !== table || logOf().length !== g.log.length + queue.length) return start();
      away();
      refresh();
      if (sheet && c.room!.again.length) sheet();
    } else if (c.room!.watching) {
      over = true;
      refresh();
    } else if (over) refresh(); // they left after the round: the sheet still stands
    else if (table) start(t.gone);
  });
  c.room?.onPlay((id, m) => {
    if (id === c.me?.id) sent = false;
    if (busy) queue.push([m[0], m[1]]);
    else void go(m[0], m[1]);
  });
  c.room?.onOver((r) => {
    if (r[1] && !over) finish(sides[r[0]] ?? 'draw', r[1]);
  });
  c.room?.onPaid((n) => {
    paid = n;
    sheet?.();
  });
  let company = c.others();
  start();
  // Test hook (tests/perf/games.mjs): the old man's advice, and a move by point.
  (window as { __bagh?: unknown }).__bagh = {
    best: () => ask(3).then((th) => th && [th.move.from, th.move.to]),
    play: (from: number, to: number) => play(from, to),
    tap: choose,
    where: scene.where,
    mine: () => mine() && !busy,
  };

  return {
    frame(dt, now) {
      if (c.others() !== company) {
        company = c.others(); // someone to play came or went
        refresh();
      }
      scene.frame(dt, now);
    },
    key(e, isDown) {
      if (!isDown) return false;
      const step = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -5, ArrowDown: 5, KeyA: -1, KeyD: 1, KeyW: -5, KeyS: 5 }[e.code];
      if (step) {
        const x = (cursor % 5) + (step % 5), y = Math.floor(cursor / 5) + (Math.abs(step) === 5 ? step / 5 : 0);
        if (keys && x >= 0 && x < 5 && y >= 0 && y < 5) cursor = y * 5 + x;
        keys = true;
        scene.cursor(cursor);
        spoken.textContent = `${named(cursor)}, ${has(g.at.tigers, cursor) ? t.tiger : has(g.at.goats, cursor) ? t.goat : t.empty}`;
      } else if (e.code === 'Enter' || e.code === 'Space') {
        if (!e.repeat) choose(cursor);
        if (keys) scene.cursor(cursor);
      } else if (e.code === 'KeyU' || e.code === 'Backspace') takeBack();
      else if (e.code === 'KeyH') void help();
      else return false;
      return true;
    },
    pause: (on) => void (paused = on),
    dispose() {
      round++;
      worker.terminate();
      scene.dispose();
    },
  };
}
