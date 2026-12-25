// The player's two-wheeler and car: two short lists in the full map (the pause screen), kept between visits.
type Lang = 'en' | 'ne';

/** In the engine's order (rides.rs BIKES and CARS). */
const BIKES: Record<Lang, string[]> = {
  en: ['Scooter', 'Retro 350', 'Roadster 400', 'Commuter 150', 'Orange naked 200'],
  ne: ['स्कुटर', 'रेट्रो ३५०', 'रोडस्टर ४००', 'कम्युटर १५०', 'सुन्तला नेकेड २००'],
};
const CARS: Record<Lang, string[]> = {
  en: ['Small hatchback', 'Electric SUV', 'Electric hatchback', 'Rear-engined coupe', 'Grand tourer'],
  ne: ['सानो ह्याचब्याक', 'विद्युतीय एसयूभी', 'विद्युतीय ह्याचब्याक', 'स्पोर्ट्स कुपे', 'ग्रान्ड टुरर'],
};
const LABELS: Record<Lang, [string, string]> = { en: ['Two-wheeler', 'Car'], ne: ['दुईपाङ्ग्रे', 'कार'] };
const KEY = 'saptara.ride';

/** The saved `[bike, car]`; the first of each for anything missing, unreadable or no longer on the lists. */
export function parseRide(raw: string | null): [number, number] {
  let v: unknown;
  try {
    v = JSON.parse(raw ?? '');
  } catch {
    // nothing saved, or not ours
  }
  const pick = (k: number, n: number) => (Array.isArray(v) && Number.isInteger(v[k]) && v[k] >= 0 && v[k] < n ? (v[k] as number) : 0);
  return [pick(0, BIKES.en.length), pick(1, CARS.en.length)];
}

/** What the player has now, for the other players (`r` in docs/specs/shared-world.md). */
let mine: [number, number] = [0, 0];
export const rideCode = (): number => mine[0] + 16 * mine[1];

export function createGarage(lang: Lang, choose: (bike: number, car: number) => void): HTMLElement {
  let saved: string | null = null;
  try {
    saved = localStorage.getItem(KEY);
  } catch {
    // storage is off: the choice lasts this visit
  }
  const ride = (mine = parseRide(saved));
  choose(...ride);
  const el = document.createElement('div');
  el.className = 'game-garage';
  [BIKES, CARS].forEach((list, k) => {
    const label = document.createElement('label');
    const select = document.createElement('select');
    list[lang].forEach((name, i) => select.add(new Option(name, String(i), false, i === ride[k])));
    select.onchange = () => {
      ride[k] = Number(select.value);
      choose(...ride);
      try {
        localStorage.setItem(KEY, JSON.stringify(ride));
      } catch {
        // as above
      }
    };
    label.append(LABELS[lang][k], select);
    el.append(label);
  });
  return el;
}
