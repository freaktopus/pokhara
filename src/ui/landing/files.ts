// Fetching and reading the page's files, without three.js: the opening and the game need these before any map does.

/** Files written by pipeline/landing-map/build-terrain.ts. */
export interface RegionAsset {
  lon: [number, number];
  lat: [number, number];
  height: string;
  heightSize: [number, number];
  bytes: number;
}
export interface TerrainManifest {
  attribution: string[];
  country: RegionAsset & { mask: string; maskSize: [number, number]; features: string };
  context: RegionAsset;
  /** `skyline` is the wider grid the game draws the mountains from. */
  cities: Record<string, RegionAsset & { skyline?: RegionAsset }>;
}
/** Written by pipeline/landing-map/build-features.ts: flat [x0, z0, x1, z1, …] lines and rings in map km. */
export interface Features {
  rivers: number[][];
  lakes: number[][];
  highways: number[][];
}

export const ASSETS = `${import.meta.env.BASE_URL}landing/`;

/** Retries a flaky network read a few times, a little later each time (6 s in all), before giving up. */
export async function withRetries<T>(read: () => Promise<T>, tries = 5): Promise<T> {
  for (let i = 1; ; i++) {
    try {
      return await read();
    } catch (err) {
      if (i === tries) throw err;
      await new Promise((r) => setTimeout(r, 200 * 2 ** i));
    }
  }
}

const STALLED = 20_000; // ms without a byte: a phone between two masts can wait forever on a line that is gone
let heard = 0; // when any file last got a byte: on a slow line one can wait its turn behind the others far longer

/** Fetches a file, reporting bytes as they arrive (and taking them back when a broken download starts again). */
export async function fetchWithProgress(url: string, onBytes: (n: number) => void): Promise<Blob> {
  return withRetries(async () => {
    const line = new AbortController();
    const started = Date.now();
    const alive = setInterval(() => Date.now() - Math.max(started, heard) >= STALLED && line.abort(), 1000);
    let got = 0;
    try {
      const res = await fetch(url, { signal: line.signal });
      if (!res.ok || !res.body) throw new Error(`${url}: HTTP ${res.status}`);
      const reader = res.body.getReader();
      const chunks: Uint8Array<ArrayBuffer>[] = [];
      for (;;) {
        const { done, value } = await reader.read();
        if (done) return new Blob(chunks);
        heard = Date.now();
        chunks.push(value as Uint8Array<ArrayBuffer>);
        got += value.length;
        onBytes(value.length);
      }
    } catch (err) {
      onBytes(-got);
      throw err;
    } finally {
      clearInterval(alive);
    }
  });
}

/** Exact pixel values of an image (no colour management), for data such as heights and masks. */
export async function readPixels(blob: Blob): Promise<ImageData> {
  const bitmap = await createImageBitmap(blob, { colorSpaceConversion: 'none', premultiplyAlpha: 'none' });
  const canvas = document.createElement('canvas');
  canvas.width = bitmap.width;
  canvas.height = bitmap.height;
  const ctx = canvas.getContext('2d', { willReadFrequently: true });
  if (!ctx) throw new Error('2D canvas unavailable');
  ctx.drawImage(bitmap, 0, 0);
  bitmap.close();
  return ctx.getImageData(0, 0, canvas.width, canvas.height);
}
