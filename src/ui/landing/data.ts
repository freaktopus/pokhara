import content from '../../../content/provinces.json';
import { loadShapes, type ProvinceShape } from './geo';

export type Lang = 'en' | 'ne';
export type Text = Readonly<Record<Lang, string>>;

export interface Landmark {
  id: string;
  name: Text;
  about: Text;
  at: [number, number];
}

export interface City {
  id: string;
  name: Text;
  about: Text;
  at: [number, number];
  /** Where Play starts the game, facing north; `at` if missing. */
  spawn?: [number, number];
}

export interface Province {
  id: string;
  geoId: string;
  name: Text;
  /** Where the province label goes, [longitude, latitude]. */
  label: [number, number];
  city?: City;
  /** The place its chapter will open in, while there is no city yet. */
  next: Text;
  landmarks: Landmark[];
}

export const PROVINCES = content.provinces as Province[];

/** Province boundaries in the same order as PROVINCES. */
export function provinceShapes(): ProvinceShape[] {
  const byId = loadShapes();
  return PROVINCES.map((p) => {
    const shape = byId.get(p.geoId);
    if (!shape) throw new Error(`No boundary data for province ${p.id} (${p.geoId})`);
    return shape;
  });
}
