// Poly Haven (https://polyhaven.com, CC0 1.0) files for the texture builders, kept in pipeline/.cache/polyhaven/.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

export const CACHE = new URL('../.cache/polyhaven/', import.meta.url).pathname;
const HEADERS = { 'user-agent': 'game-texture-pipeline' };

interface File {
  url: string;
  include?: Record<string, { url: string }>;
}

async function cached(path: string, url: string): Promise<string> {
  const file = join(CACHE, path);
  if (!existsSync(file)) {
    const res = await fetch(url, { headers: HEADERS });
    if (!res.ok) throw new Error(`${url}: HTTP ${res.status}`);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, Buffer.from(await res.arrayBuffer()));
  }
  return file;
}

async function files(id: string): Promise<Record<string, Record<string, Record<string, File>>>> {
  return JSON.parse(readFileSync(await cached(`${id}/files.json`, `https://api.polyhaven.com/files/${id}`), 'utf8'));
}

/** One of a texture's maps (`Diffuse`, `nor_gl`, `Rough`, `AO`) at 1k, as a file on disk. */
export async function map(id: string, kind: string): Promise<string> {
  const f = (await files(id))[kind]?.['1k'];
  const type = f?.jpg ? 'jpg' : 'png';
  if (!f?.[type]) throw new Error(`Poly Haven ${id} has no ${kind} at 1k`);
  return cached(`${id}/${kind}.${type}`, f[type].url);
}

/** A model's glTF at 1k with everything it includes, as the path of the .gltf on disk. */
export async function model(id: string): Promise<string> {
  const f = (await files(id)).gltf['1k'].gltf;
  for (const [path, inc] of Object.entries(f.include ?? {})) await cached(`${id}/${path}`, inc.url);
  return cached(`${id}/${id}.gltf`, f.url);
}
