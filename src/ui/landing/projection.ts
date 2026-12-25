// Map projection shared by the landing page and its pipeline: equirectangular around the middle of Nepal,
// which is plenty for a country this size. x points east and z points south (north is -z, Y is up), in km.
export const LON0 = 84.1;
export const LAT0 = 28.4;
export const KM_PER_DEG_LON = 111.32 * Math.cos((LAT0 * Math.PI) / 180);
export const KM_PER_DEG_LAT = 110.57;

/** Longitude/latitude in degrees → map km. */
export function project(lon: number, lat: number): [number, number] {
  return [(lon - LON0) * KM_PER_DEG_LON, -(lat - LAT0) * KM_PER_DEG_LAT];
}

/** Map km → longitude/latitude in degrees. */
export function unproject(x: number, z: number): [number, number] {
  return [x / KM_PER_DEG_LON + LON0, LAT0 - z / KM_PER_DEG_LAT];
}
