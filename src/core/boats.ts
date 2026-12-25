// Boating on Phewa (engine/game/src/boats.rs): the boat stands on the Lakeside shore from content/boats.json, and the names painted on the doongas and the rental booths' board, painted with
// the system's fonts into one small atlas. Every name is made up (AGENTS.md rule 12).
import boats from '../../content/boats.json';
import { DEVANAGARI, LATIN, fit } from './signs';

/** The atlas layout the engine reads (boats.rs `NAME_COLS` × `NAME_ROWS`): the boat names, then the board. */
export const ATLAS = { cols: 2, rows: 5, width: 256, height: 64 };

type At = [number, number];
interface CityBoats {
  stands: At[];
}

/** A city's boat places in the ground's metres (`toGround` turns [longitude, latitude] into them), for `load_boats`. */
export function boatPlaces(id: string, toGround: (at: At) => At): Float32Array {
  const city = (boats.cities as unknown as Record<string, CityBoats | undefined>)[id];
  return Float32Array.from((city?.stands ?? []).flatMap((s) => toGround(s)));
}

/** The atlas as RGBA bytes, rows from the top, or null where a canvas can't be had: white names on clear cells. */
export function paintBoatNames(): { rgba: Uint8Array; width: number; height: number } | null {
  const { cols, rows, width: W, height: H } = ATLAS;
  const canvas = document.createElement('canvas');
  canvas.width = cols * W;
  canvas.height = rows * H;
  const g = canvas.getContext('2d', { willReadFrequently: true });
  if (!g) return null;
  g.textAlign = 'center';
  g.textBaseline = 'middle';
  const at = (k: number): At => [(k % cols) * W, Math.floor(k / cols) * H];
  boats.names.forEach((name, k) => {
    const [x, y] = at(k);
    g.fillStyle = '#fbfaf2';
    fit(g, name, x + W / 2, y + H / 2 + 3, W - 12, 50, DEVANAGARI);
  });
  // The booth's board: white on blue.
  const [x, y] = at(boats.names.length);
  g.fillStyle = '#0b5fa5';
  g.fillRect(x, y, W, H);
  g.fillStyle = '#ffffff';
  fit(g, boats.booth.ne, x + W / 2, y + 24, W - 16, 32, DEVANAGARI);
  fit(g, boats.booth.en, x + W / 2, y + 52, W - 40, 15, LATIN);
  const data = g.getImageData(0, 0, canvas.width, canvas.height).data;
  return { rgba: new Uint8Array(data.buffer, data.byteOffset, data.byteLength), width: canvas.width, height: canvas.height };
}
