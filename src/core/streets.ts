// How a city's buildings travel in public/landing/<city>-osm.json (pipeline/landing-map/build-cities.ts writes
// them, the game reads them): one flat list, `[n, height, x, z, …]` per building, where each point is the step
// from the point before it, and a building's first point the step from the previous building's first. Sorted so
// neighbours follow each other, the steps are small numbers and compress well (ADR 0020).

/** Buildings `[height, x, z, x, z, …]` (whole metres) → the packed list. */
export function packBuildings(buildings: number[][]): number[] {
  const out: number[] = [];
  let [px, pz] = [0, 0];
  for (const b of buildings) {
    out.push((b.length - 1) / 2, b[0], b[1] - px, b[2] - pz);
    [px, pz] = [b[1], b[2]];
    for (let k = 3; k < b.length; k++) out.push(b[k] - b[k - 2]);
  }
  return out;
}

/** The packed list → buildings `[height, x, z, x, z, …]`. Older files list the buildings as they are: kept. */
export function unpackBuildings(packed: number[] | number[][]): number[][] {
  if (!packed.length || Array.isArray(packed[0])) return packed as number[][];
  const flat = packed as number[];
  const out: number[][] = [];
  let [px, pz] = [0, 0];
  for (let k = 0; k < flat.length; ) {
    const n = flat[k];
    if (!(n >= 3) || k + 2 + n * 2 > flat.length) break; // a short record is a bug upstream: keep what came before
    const b = [flat[k + 1], px + flat[k + 2], pz + flat[k + 3]];
    [px, pz] = [b[1], b[2]];
    for (let i = 1; i < n; i++) b.push(b[b.length - 2] + flat[k + 2 + i * 2], b[b.length - 1] + flat[k + 3 + i * 2]);
    out.push(b);
    k += 2 + n * 2;
  }
  return out;
}
