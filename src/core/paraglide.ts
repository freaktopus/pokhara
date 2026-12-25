// Paragliding from Sarangkot, the page's side (engine/game/src/paraglide.rs, docs/specs/shared-world.md S12): the
// places from content/paragliding.json for the engine, the panel at the launch and the landing field, the flight
// instrument (climb, heights, time, the way to the target), and the score.
import './paraglide.css';
import places from '../../content/paragliding.json';
import type { ClientMsg } from './net';
import type { Cue } from './sound';

type Lang = 'en' | 'ne';
type At = [number, number];

export const GLIDER = 5;
export const GLIDE_GAME = 'paragliding';
/** content/areas.json's spot at the launch. */
export const LAUNCH_SPOT = 'sarangkot:paragliding';

/** A city's paragliding in the ground's metres, as `load_glide` takes it; empty for a city without. */
export function glidePlaces(city: string, toGround: (at: At) => At): Float32Array {
  if (city !== places.city) return new Float32Array(0);
  const rad = (deg: number) => (deg * Math.PI) / 180;
  const to = rad(places.wind.from + 180); // the engine wants where it blows
  return Float32Array.from([
    ...toGround(places.launch.at as At),
    -rad(places.launch.facing),
    ...toGround(places.landing.at as At),
    Math.sin(to) * places.wind.speed,
    -Math.cos(to) * places.wind.speed,
    ...toGround(places.lookout as At),
    ...places.thermals.flatMap((t) => toGround(t as At)),
  ]);
}

/**
 * A flight's points, as the server counts them (engine/server/src/rules.rs `glide_points`): up to 100 for landing by
 * the target's middle (2 off for every metre), one for every 10 s in the air and every 10 m over the take-off, at
 * most 60 each.
 */
export function glidePoints(time: number, gain: number, dist: number): number {
  const clamp = (v: number, hi: number) => Math.min(hi, Math.max(0, Math.floor(v)));
  return clamp(100 - 2 * dist, 100) + clamp(time / 10, 60) + clamp(gain / 10, 60);
}

/** Flights shorter than this (s) aren't scored: a hop down the hill. */
export const SHORTEST = 20;

const EN = {
  launch: 'Sarangkot launch',
  field: 'Phewa landing field',
  fly: 'Fly yourself',
  flyAbout: 'Run, lift off and ride the rising air',
  tandem: 'Fly with a local pilot',
  tandemAbout: 'Sit back: over the lake and down to the target',
  again: 'Back up to the launch',
  againAbout: 'Catch a jeep up to Sarangkot',
  hint: 'F to choose · Esc to close',
  run: 'Hold W to raise the wing, and keep running',
  away: 'You’re flying! Look for circling birds: the air is rising there',
  riding: 'Enjoy the view. F skips to the landing',
  landed: 'Landed {m} m from the target: {p} points',
  bullseye: 'Bullseye! {m} m from the middle: {p} points',
  soft: 'Down safely at Phewa',
  splash: 'Splash! A boat brings you to the landing field',
  bump: 'Careful! Back on your feet, nothing broken',
  climb: 'm/s',
  above: 'Above ground',
  gained: 'Gained',
  time: 'In the air',
  target: 'Target',
  m: 'm',
  km: 'km',
};
/** The same words in Nepali (please have a native speaker review changes): the type makes sure none is missing. */
const TEXT: Record<Lang, typeof EN> = {
  en: EN,
  ne: {
    launch: 'सराङकोट टेकअफ',
    field: 'फेवा ल्यान्डिङ मैदान',
    fly: 'आफैँ उड्नुहोस्',
    flyAbout: 'दौडिनुहोस्, उड्नुहोस् र माथि उठ्ने हावामा चढ्नुहोस्',
    tandem: 'स्थानीय पाइलटसँग उड्नुहोस्',
    tandemAbout: 'आरामले बस्नुहोस्: तालमाथि हुँदै मैदानसम्म',
    again: 'फेरि टेकअफमा जानुहोस्',
    againAbout: 'जिप चढेर सराङकोट',
    hint: 'छान्न F · बन्द गर्न Esc',
    run: 'W थिचिरहनुहोस्: पखेटा उठ्छ, अनि दौडिरहनुहोस्',
    away: 'तपाईं उड्दै हुनुहुन्छ! चरा घुमेको ठाउँमा हावा माथि उठ्छ',
    riding: 'दृश्य हेर्नुहोस्। F ले सिधै ओर्लने ठाउँमा पुर्‍याउँछ',
    landed: 'लक्ष्यबाट {m} मि. मा ओर्लनुभयो: {p} अङ्क',
    bullseye: 'ठ्याक्कै बीचमा! {m} मि.: {p} अङ्क',
    soft: 'फेवामा सुरक्षित ओर्लनुभयो',
    splash: 'छ्याप्प! डुङ्गाले मैदानमा पुर्‍याउँदै छ',
    bump: 'होसियार! केही भएन, फेरि उठ्नुभयो',
    climb: 'मि./से.',
    above: 'जमिनबाट',
    gained: 'चढेको',
    time: 'हावामा',
    target: 'लक्ष्य',
    m: 'मि.',
    km: 'कि.मि.',
  },
};

const fill = (s: string, vars: Record<string, string | number>) => s.replace(/\{(\w+)\}/g, (_, k: string) => String(vars[k] ?? ''));

/** The engine's paragliding exports (engine/game/src/paraglide.rs). */
export interface GlideEngine {
  choose_glide(kind: number): void;
  glide_state(): Float32Array;
}

export interface GlideHost {
  /** Gets the keys back when the panel closes. */
  game: HTMLElement;
  toast(text: string, cue?: Cue, kind?: string): void;
  send(msg: ClientMsg): void;
  /** The jump back up to the launch. */
  relaunch(): void;
  fade(dark: boolean): void;
  /** Every frame in the harness: the climb for the variometer's beep (m/s, 0 on the ground), and whether on the ground. */
  sound(climb: number, grounded: boolean): void;
}

export interface Glide {
  el: HTMLElement;
  /** Acts on the engine's `take_events()` records of kinds 20 to 26 (the spec's engine ↔ page list). */
  events(ev: ArrayLike<number>): void;
  /** Once a frame with the engine's `state()`. */
  frame(state: ArrayLike<number>): void;
}

export function createGlide(m: GlideEngine, lang: Lang, host: GlideHost): Glide {
  const t = TEXT[lang];
  const el = document.createElement('div');
  el.className = 'glide social'; // the shared world's panel looks (social.css)
  el.lang = lang;
  el.innerHTML = `
    <div class="glide-dial gloss" hidden>
      <div class="glide-bar" aria-hidden="true"><i></i></div>
      <p class="glide-climb"><b></b> <small></small></p>
      <dl><div><dt></dt><dd></dd></div><div><dt></dt><dd></dd></div><div><dt></dt><dd></dd></div><div><dt></dt><dd><span class="glide-way" aria-hidden="true"></span><span></span></dd></div></dl>
    </div>
    <section class="social-panel social-airport glide-panel gloss" role="dialog" aria-labelledby="glide-title" hidden>
      <h2 id="glide-title"></h2><div class="social-list"></div><p class="social-hint"></p>
    </section>`;
  const dial = el.querySelector<HTMLElement>('.glide-dial')!;
  const climbText = dial.querySelector('b')!;
  dial.querySelector('small')!.textContent = t.climb;
  dial.querySelectorAll('dt').forEach((dt, k) => (dt.textContent = [t.above, t.gained, t.time, t.target][k]));
  const values = [...dial.querySelectorAll<HTMLElement>('dd')];
  values[3] = dial.querySelector<HTMLElement>('.glide-way + span')!;
  const way = dial.querySelector<HTMLElement>('.glide-way')!;
  const panel = el.querySelector<HTMLElement>('.glide-panel')!;
  const list = panel.querySelector<HTMLElement>('.social-list')!;
  panel.querySelector('.social-hint')!.textContent = t.hint;

  function close(refocus = true): void {
    if (panel.hidden) return;
    panel.hidden = true;
    if (refocus) host.game.focus();
  }
  function open(title: string, items: { name: string; about: string; icon: string; pick(): void }[], focus: boolean): void {
    panel.querySelector('h2')!.textContent = title;
    list.replaceChildren(
      ...items.map(({ name, about, icon, pick }, k) => {
        const b = document.createElement('button');
        b.type = 'button';
        b.className = 'social-item';
        b.dataset.k = icon;
        b.innerHTML = `<kbd>${k + 1}</kbd><span><b></b><small></small></span>`;
        b.querySelector('b')!.textContent = name;
        b.querySelector('small')!.textContent = about;
        b.onclick = () => {
          close();
          pick();
        };
        return b;
      }),
    );
    panel.hidden = false;
    if (focus) list.querySelector<HTMLElement>('button')!.focus();
  }
  panel.addEventListener('keydown', (e) => {
    e.stopPropagation(); // the panel has the keys, not the game
    const items = [...list.querySelectorAll<HTMLElement>('button')];
    const n = Number(/^(?:Digit|Numpad)([1-9])$/.exec(e.code)?.[1]);
    const step = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[e.key];
    if (items[n - 1]) items[n - 1].click();
    else if (e.key === 'Escape' || e.code === 'KeyF') close();
    else if (step) items[(items.indexOf(document.activeElement as HTMLElement) + step + items.length) % items.length].focus();
    else return;
    e.preventDefault();
  });

  const clip = (kind: number) => {
    m.choose_glide(kind);
    if (kind === 1) host.toast(t.run);
  };
  const shown = ['', '', '', '', ''];
  const set = (k: number, node: Element, text: string) => {
    if (shown[k] !== text) node.textContent = shown[k] = text;
  };
  let dark = false;

  return {
    el,
    events(ev) {
      for (let k = 0; k + 2 < ev.length; k += 3) {
        const a = ev[k + 1];
        switch (ev[k]) {
          case 20: // at the launch; b = 1 when F asked
            open(t.launch, [
              { name: t.fly, about: t.flyAbout, icon: 'wing', pick: () => clip(1) },
              { name: t.tandem, about: t.tandemAbout, icon: '2', pick: () => clip(2) },
            ], ev[k + 2] === 1);
            break;
          case 25: // on the landing field
            open(t.field, [{ name: t.again, about: t.againAbout, icon: 'wing', pick: host.relaunch }], ev[k + 2] === 1);
            break;
          case 21:
          case 26:
            close(panel.contains(document.activeElement));
            break;
          case 22: // airborne
            host.toast(m.glide_state()[7] ? t.riding : t.away, 'ring', 'toast');
            break;
          case 23: {
            // Down: a metres from the target.
            const s = m.glide_state();
            const [time, gain] = [Math.round(s[3] * 1000) / 1000, Math.round(s[4] * 10) / 10];
            if (s[7] || time < SHORTEST) {
              host.toast(t.soft);
              break;
            }
            const dist = Math.round(a * 10) / 10;
            host.send({ t: 'score', game: GLIDE_GAME, time, gain, dist });
            host.toast(fill(dist <= 2 ? t.bullseye : t.landed, { m: dist < 10 ? dist : Math.round(dist), p: glidePoints(time, gain, dist) }), 'finish', 'finish');
            break;
          }
          case 24: // a soft reset: a = 1 the lake, 2 a wall
            dark = true;
            host.fade(true);
            host.toast(a === 1 ? t.splash : t.bump);
            break;
        }
      }
    },
    frame(state) {
      const on = state[5] === GLIDER;
      if (dark && !on && !state[6]) {
        dark = false;
        host.fade(false);
      }
      if (dial.hidden === on) dial.hidden = !on;
      if (!on) return;
      if (!panel.hidden) close(); // chosen some other way
      const s = m.glide_state();
      const climb = s[2];
      host.sound(climb, s[0] !== 1);
      const tenths = Math.round(climb * 10) / 10;
      set(0, climbText, `${tenths > 0 ? '+' : tenths < 0 ? '−' : ''}${Math.abs(tenths).toFixed(1)}`);
      dial.classList.toggle('is-up', tenths > 0.1);
      dial.style.setProperty('--climb', String(Math.max(-1, Math.min(1, climb / 4)).toFixed(2)));
      set(1, values[0], `${Math.round(s[1])} ${t.m}`);
      set(2, values[1], `${Math.round(s[4])} ${t.m}`);
      set(3, values[2], `${Math.floor(s[3] / 60)}:${String(Math.floor(s[3] % 60)).padStart(2, '0')}`);
      set(4, values[3], s[5] < 995 ? `${Math.round(s[5])} ${t.m}` : `${(s[5] / 1000).toFixed(1)} ${t.km}`);
      way.style.rotate = `${(-s[6]).toFixed(2)}rad`;
    },
  };
}

/**
 * The variometer's beep: short tones while climbing, quicker and higher the faster the climb, as a pilot's own
 * instrument sings; silent otherwise. `at` is the audio clock in seconds.
 */
export function createVario(ctx: BaseAudioContext, to: AudioNode) {
  let osc: OscillatorNode | null = null;
  let gain: GainNode | null = null;
  let next = 0;
  return (climb: number, at: number): void => {
    if (climb < 0.25 || at < next) return;
    if (!osc || !gain) {
      osc = ctx.createOscillator();
      gain = ctx.createGain();
      gain.gain.value = 0;
      osc.connect(gain).connect(to);
      osc.start();
    }
    const [pitch, gap] = varioTone(climb);
    osc.frequency.setValueAtTime(pitch, at);
    gain.gain.setTargetAtTime(0.045, at, 0.008);
    gain.gain.setTargetAtTime(0, at + gap * 0.45, 0.012);
    next = at + gap;
  };
}

/** A climb's tone (Hz) and the seconds from one beep to the next. */
export function varioTone(climb: number): [number, number] {
  const c = Math.min(5, Math.max(0, climb));
  return [520 + 130 * c, 0.62 - 0.09 * c];
}
