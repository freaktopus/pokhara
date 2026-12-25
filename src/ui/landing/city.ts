import { fetchWithProgress, HeightGrid, readPixels, type RegionAsset } from './assets';

/**
 * A playable city's close-up terrain: its sharper elevation grid, which the map's heights follow around the city.
 * (The satellite imagery shows the streets and buildings themselves; the game will build its own from OpenStreetMap.)
 */
export interface CityLayers {
  grid: HeightGrid;
}

export async function buildCity(asset: RegionAsset, base: string): Promise<CityLayers> {
  const blob = await fetchWithProgress(base + asset.height, () => {});
  return { grid: HeightGrid.fromRegion(asset, await readPixels(blob)) };
}
