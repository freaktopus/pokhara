// Every key of the ride, once: the full list (F1, menu.ts) and the one hint that is worth showing now both read it.
// Hints teach in the moment: each waits until its key first matters, goes when the key is used, and never comes back.

export type Lang = 'en' | 'ne';
type Words = Readonly<Record<Lang, string>>;

/** One line of the list: the keys (`KeyboardEvent.code`), what they do, and the same thing's button by touch (touch.ts). */
export interface KeyRow {
  keys: readonly string[];
  does: Words;
  /** The word on its button on a touch screen, or the stick. */
  touch?: string;
}

export interface KeyGroup {
  /** The engine's vehicle (`state()[5]`) these keys are for; -1 for the ones that always work. */
  vehicle: number;
  name: Words;
  rows: readonly KeyRow[];
}

const FOOT = 3, GLIDER = 5;
/** `KeyGroup.vehicle` for the keys that work whatever you ride. */
export const ALWAYS = -1;

const row = (keys: string, en: string, ne: string, touch?: string): KeyRow => ({ keys: keys.split(' '), does: { en, ne }, touch });

// Nepali strings: please have a native speaker review changes.
export const KEYS: readonly KeyGroup[] = [
  {
    vehicle: 0,
    name: { en: 'On two wheels', ne: 'दुई पाङ्ग्रामा' },
    rows: [
      row('KeyW ArrowUp', 'Ride', 'चलाउने', 'go'),
      row('KeyS ArrowDown Space', 'Brake, then back up', 'ब्रेक, अनि पछाडि', 'brake'),
      row('KeyA KeyD', 'Steer', 'मोड्ने', 'stick'),
      row('KeyH', 'Horn', 'हर्न', 'horn'),
      row('KeyF', 'Get off', 'ओर्लने', 'off'),
    ],
  },
  {
    vehicle: 1,
    name: { en: 'In the car', ne: 'कारमा' },
    rows: [
      row('KeyW ArrowUp', 'Drive', 'चलाउने', 'go'),
      row('KeyS ArrowDown', 'Brake, then reverse', 'ब्रेक, अनि पछाडि', 'brake'),
      row('Space', 'Handbrake', 'ह्यान्डब्रेक'),
      row('KeyA KeyD', 'Steer', 'मोड्ने', 'stick'),
      row('KeyH', 'Horn', 'हर्न', 'horn'),
      row('KeyR', 'Radio: next station', 'रेडियो: अर्को स्टेसन', 'radio'),
      row('KeyF', 'Get out', 'ओर्लने', 'out'),
    ],
  },
  {
    vehicle: FOOT,
    name: { en: 'On foot', ne: 'पैदल' },
    rows: [
      row('KeyW KeyA KeyS KeyD', 'Walk, or swim', 'हिँड्ने, पौडिने', 'stick'),
      row('ShiftLeft', 'Run, or swim faster', 'दौडने, छिटो पौडिने', 'stick'),
      row('Space', 'Jump; in the lake, dive', 'उफ्रने; तालमा डुबुल्की मार्ने', 'jump'),
      row('KeyO', 'Change clothes', 'पहिरन फेर्ने'),
      row('KeyF', 'Take any car, bike or boat, say hello', 'जुनसुकै कार, बाइक वा डुङ्गा लिने, नमस्ते गर्ने', 'on'),
    ],
  },
  {
    vehicle: 4,
    name: { en: 'In a boat', ne: 'डुङ्गामा' },
    rows: [
      row('KeyW KeyS', 'Paddle on, paddle back', 'अगाडि र पछाडि खियाउने', 'paddle'),
      row('KeyA KeyD', 'Turn', 'मोड्ने', 'stick'),
      row('KeyF', 'Step out by the shore, or jump in', 'किनारमा ओर्लने, वा पानीमा हाम फाल्ने', 'off'),
    ],
  },
  {
    vehicle: 2,
    name: { en: 'In a plane', ne: 'विमानमा' },
    rows: [
      row('KeyW KeyS', 'More power, less power', 'शक्ति बढाउने र घटाउने', 'faster'),
      row('ArrowDown ArrowUp', 'Nose up, nose down', 'नाक माथि र तल', 'stick'),
      row('KeyA KeyD', 'Bank and turn', 'ढल्केर मोड्ने', 'stick'),
      row('KeyF', 'Get out, or end the scenic flight', 'ओर्लने, वा दृश्य उडान सक्ने', 'out'),
    ],
  },
  {
    vehicle: GLIDER,
    name: { en: 'Under the wing', ne: 'प्याराग्लाइडरमा' },
    rows: [
      row('KeyW', 'Run to take off, then fly faster', 'दौडेर उड्ने, अनि छिटो उड्ने', 'run'),
      row('KeyA KeyD', 'Turn', 'मोड्ने', 'stick'),
      row('KeyS', 'Both brakes: pull to land softly', 'दुवै ब्रेक: बिस्तारै ओर्लन तान्ने', 'flare'),
      row('KeyV', 'See from the harness', 'आफ्नै आँखाले हेर्ने', 'view'),
      row('KeyF', 'Unclip on the ground', 'भुइँमा फुकाल्ने', 'off'),
    ],
  },
  {
    vehicle: ALWAYS,
    name: { en: 'Any time', ne: 'जुनसुकै बेला' },
    rows: [
      row('Mouse', 'Look round (click first)', 'वरिपरि हेर्ने (पहिले क्लिक गर्ने)', 'look'),
      row('KeyM', 'Map', 'नक्सा', 'map'),
      row('KeyJ', 'Passport', 'राहदानी'),
      row('KeyT Enter', 'Say something', 'केही भन्ने', 'talk'),
      row('Digit1 Digit2 Digit3 Digit4', 'Wave, namaste, dance, cheer', 'हात हल्लाउने, नमस्ते, नाच्ने, खुसी मनाउने', 'more'),
      row('KeyL', 'Best scores', 'उत्कृष्ट स्कोर', 'scores'),
      row('KeyB', 'Take the scooter', 'स्कुटर लिने', 'scooter'),
      row('KeyC', 'Take the car', 'कार लिने', 'car'),
      row('KeyP', 'Take a plane, at the airport', 'विमानस्थलमा विमान लिने', 'plane'),
      row('Escape', 'Pause', 'रोक्ने'),
      row('F1', 'This list (or ?)', 'यो सूची (वा ?)'),
    ],
  },
];

const CAPS: Record<string, string> = { ArrowUp: '↑', ArrowDown: '↓', ArrowLeft: '←', ArrowRight: '→', ShiftLeft: 'Shift', Escape: 'Esc' };
/** What is printed on a key. */
export const cap = (code: string): string => CAPS[code] ?? code.replace(/^(Key|Digit)/, '');

/** Whether the keys belong to something being typed or chosen in, not to the ride. */
export function typing(target: EventTarget | null): boolean {
  const el = target as { tagName?: string; isContentEditable?: boolean; type?: string } | null;
  if (el?.isContentEditable || el?.tagName === 'TEXTAREA' || el?.tagName === 'SELECT') return true;
  return el?.tagName === 'INPUT' && !/^(button|checkbox|radio|range)$/.test(el.type ?? '');
}

// ---- The one hint ------------------------------------------------------------------------------------------------

/** What a hint may look at: the engine's state, seconds on this vehicle, and the wing's own numbers (`glide_state`). */
export interface Moment {
  state: ArrayLike<number>;
  since: number;
  glide?: ArrayLike<number>;
  /** Seconds since somebody was in the way (the engine's knock against a person or a vehicle). */
  bumped: number;
}

export interface Hint {
  id: string;
  on: readonly number[];
  keys: readonly string[];
  says: Words;
  when(m: Moment): boolean;
}

const RIDES = [0, 1];
const slow = (m: Moment) => Math.abs(m.state[3]) < 0.6;
const hint = (id: string, on: readonly number[], keys: string, en: string, ne: string, when: Hint['when']): Hint => ({ id, on, keys: keys.split(' '), says: { en, ne }, when });

/** In order of need: the first that matters now is the one shown. */
export const HINTS: readonly Hint[] = [
  hint('go', RIDES, 'KeyW', 'Hold to ride', 'चलाउन थिचिराख्नुहोस्', (m) => slow(m) && m.since > 1.5),
  hint('walk', [FOOT], 'KeyW', 'Hold to walk', 'हिँड्न थिचिराख्नुहोस्', (m) => slow(m) && m.since > 1.5),
  hint('paddle', [4], 'KeyW', 'Hold to paddle', 'खियाउन थिचिराख्नुहोस्', (m) => m.since > 1),
  hint('power', [2], 'KeyW', 'Hold for power', 'शक्ति बढाउन थिचिराख्नुहोस्', (m) => slow(m) && m.since > 1),
  hint('run', [GLIDER], 'KeyW', 'Hold to run off the hill', 'डाँडाबाट दौडन थिचिराख्नुहोस्', (m) => m.glide?.[0] === 0 && !m.glide[7]),
  hint('steer', RIDES, 'KeyA KeyD', 'Steer', 'मोड्न', (m) => m.state[3] > 3),
  hint('brake', RIDES, 'KeyS', 'Brake', 'ब्रेक लगाउन', (m) => m.state[3] > 9),
  hint('horn', RIDES, 'KeyH', 'Honk, and they make way', 'हर्न बजाउनुहोस्, बाटो छाड्छन्', (m) => m.bumped < 4),
  hint('nose', [2], 'ArrowDown', 'Hold to lift off', 'उड्न थिचिराख्नुहोस्', (m) => m.state[3] > 24),
  hint('bank', [4, 2, GLIDER], 'KeyA KeyD', 'Turn', 'मोड्न', (m) => m.since > 6 && Math.abs(m.state[3]) > 1 && !m.glide?.[7]),
  hint('flare', [GLIDER], 'KeyS', 'Pull just before you touch down', 'भुइँ छुनुअघि तान्नुहोस्', (m) => m.glide?.[0] === 1 && !m.glide[7] && m.glide[1] < 14),
  hint('radio', [1], 'KeyR', 'Turn on the radio', 'रेडियो खोल्नुहोस्', (m) => m.since > 8 && m.state[3] > 4),
  hint('off', RIDES, 'KeyF', 'Get off and look round', 'ओर्लेर वरिपरि हेर्नुहोस्', (m) => slow(m) && m.since > 40),
  hint('on', [FOOT], 'KeyF', 'Take any car, bike or boat you are near', 'नजिकको जुनसुकै कार, बाइक वा डुङ्गा लिनुहोस्', (m) => m.since > 14),
  hint('look', [...RIDES, FOOT, 4], 'Mouse', 'Click, then look round', 'क्लिक गरेर वरिपरि हेर्नुहोस्', (m) => m.since > 5),
  hint('dash', [FOOT], 'ShiftLeft', 'Hold while walking to run', 'दौडन, हिँड्दै थिचिराख्नुहोस्', (m) => m.since > 7 && m.state[3] > 1),
  hint('view', [GLIDER], 'KeyV', 'See it with your own eyes', 'आफ्नै आँखाले हेर्नुहोस्', (m) => m.glide?.[0] === 1 && m.glide[3] > 15),
  hint('map', [...RIDES, FOOT], 'KeyM', 'See where you are', 'आफू कहाँ छु हेर्नुहोस्', (m) => m.since > 28),
  hint('help', [...RIDES, FOOT], 'F1', 'Every key, whenever you want it', 'सबै किहरू, चाहिएको बेला', (m) => m.since > 75),
];

const KEY = 'saptara.learned';
const SHOWN_S = 9; // then it has been seen, used or not
const GAP_S = 5; // between two hints, the ride alone

export interface Teacher {
  /** The hint to show now, or null. `dt` in seconds. */
  next(m: Moment, dt: number): Hint | null;
  /** A key went down on `vehicle`: what it teaches is known from now on. */
  used(code: string, vehicle: number): void;
}

/** Decides which hint matters. What was learned is kept in `store` ("saptara.learned"). */
export function createTeacher(store: Pick<Storage, 'getItem' | 'setItem'> | null): Teacher {
  let known: Set<string>;
  try {
    const saved: unknown = JSON.parse(store?.getItem(KEY) ?? '[]');
    known = new Set(Array.isArray(saved) ? saved.filter((v) => typeof v === 'string') : []);
  } catch {
    known = new Set(); // unreadable: start again
  }
  let now: Hint | null = null;
  let shown = 0, rest = 0;
  const learn = (id: string) => {
    known.add(id);
    try {
      store?.setItem(KEY, JSON.stringify([...known]));
    } catch {
      // storage is off or full: known for this visit
    }
  };
  return {
    next(m, dt) {
      const vehicle = m.state[5];
      if (now) {
        shown += dt;
        if (known.has(now.id) || shown > SHOWN_S || !now.on.includes(vehicle)) {
          if (shown > SHOWN_S) learn(now.id);
          now = null;
          rest = GAP_S;
        }
        return now;
      }
      if ((rest -= dt) > 0) return null;
      now = HINTS.find((h) => !known.has(h.id) && h.on.includes(vehicle) && h.when(m)) ?? null;
      shown = 0;
      return now;
    },
    used(code, vehicle) {
      for (const h of HINTS) if (h.keys.includes(code) && h.on.includes(vehicle) && !known.has(h.id)) learn(h.id);
    },
  };
}
