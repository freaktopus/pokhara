import { fetchWithProgress } from '../ui/landing/files';

// The game's downloads before the first ride: counted, so the loading bar shows what has really arrived, and the
// engine in pieces (vite.config.ts), each tried again by itself. A connection that breaks costs one piece, and after
// a reload the finished ones come from the browser's cache.

declare const __ENGINE__: string[]; // the engine's pieces, in order; none from the dev server
declare const __BYTES__: Record<string, number>; // how big each file is, unpacked

const AT_ONCE = 4; // pieces on their way together: on a slow line each answer takes a second or two to start

const arrived = new Map<string, number>(); // bytes of each file so far
let tell = () => {};

/** The files a game in `city` waits for: the engine's and the city's own. */
export const gameFiles = (city: string): string[] => [...__ENGINE__, ...Object.keys(__BYTES__).filter((f) => f.startsWith(`landing/${city}-`) || f.startsWith('people/') || f.startsWith('textures/'))];

/** `f` hears how much (0..1) of `files` has arrived, now and each time more does; the last caller is the one that hears. */
export function follow(files: readonly string[], f: (share: number) => void): void {
  const sum = (bytes: (file: string) => number | undefined) => files.reduce((n, file) => n + (bytes(file) ?? 0), 0);
  const all = sum((file) => __BYTES__[file]);
  tell = () => f(all ? sum((file) => arrived.get(file)) / all : 1);
  tell();
}

/** One of the game's files (its path under the page). A broken download is tried again a few times. */
export function load(file: string): Promise<Blob> {
  arrived.set(file, 0);
  return fetchWithProgress(import.meta.env.BASE_URL + file, (n) => {
    arrived.set(file, arrived.get(file)! + n);
    tell();
  });
}

/** `files` one after another as one stream, a few of them on their way at once. */
export function join(files: readonly string[], get = load): ReadableStream<Uint8Array> {
  const coming: Promise<Blob>[] = [];
  let next = 0;
  return new ReadableStream({
    async pull(out) {
      while (next < files.length && coming.length < AT_ONCE) {
        const piece = get(files[next++]);
        piece.catch(() => {}); // heard when its turn comes
        coming.push(piece);
      }
      const piece = coming.shift();
      if (piece) out.enqueue(new Uint8Array(await (await piece).arrayBuffer()));
      else out.close();
    },
  });
}

/** The engine's code, compiled as it arrives; undefined from the dev server, whose engine loads itself. */
export const engineCode = (): Response | undefined =>
  __ENGINE__.length ? new Response(join(__ENGINE__), { headers: { 'Content-Type': 'application/wasm' } }) : undefined;
