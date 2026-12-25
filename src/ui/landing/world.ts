import { BufferAttribute, BufferGeometry, Color, Mesh, ShapeUtils, Vector2 } from 'three';
import type { Features } from './assets';
import { ribbonMaterial } from './style';

/** Seeded random numbers, so generated detail comes out the same on every machine and in every screenshot. */
export function mulberry32(seed: number): () => number {
  return () => {
    seed = (seed + 0x6d2b79f5) | 0;
    let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

type Ground = (x: number, z: number) => number;
const color = new Color();

/** Indexed geometry from plain arrays, with the attribute names the style materials expect. */
function geometry(parts: { position: number[]; color: number[]; index?: number[]; [name: string]: number[] | undefined }, sizes: Record<string, number> = {}) {
  const geo = new BufferGeometry();
  for (const [name, values] of Object.entries(parts)) {
    if (!values || name === 'index') continue;
    geo.setAttribute(name, new BufferAttribute(new Float32Array(values), sizes[name] ?? 3));
  }
  if (parts.index) geo.setIndex(new BufferAttribute(new Uint32Array(parts.index), 1));
  return geo;
}

/** Ribbons for lines (rivers) and flat fills for lakes, sharing the ribbon material. */
function ribbonGeometry(lines: number[][], tone: number, width: number, ground: Ground, lakes: number[][] = []): BufferGeometry {
  const position: number[] = [], col: number[] = [], side: number[] = [], index: number[] = [];
  color.setHex(tone);
  for (const line of lines) {
    const n = line.length / 2;
    if (n < 2) continue;
    const start = position.length / 3;
    for (let i = 0; i < n; i++) {
      const x = line[i * 2], z = line[i * 2 + 1];
      const px = line[Math.max(0, i - 1) * 2], pz = line[Math.max(0, i - 1) * 2 + 1];
      const nx = line[Math.min(n - 1, i + 1) * 2], nz = line[Math.min(n - 1, i + 1) * 2 + 1];
      const len = Math.hypot(nx - px, nz - pz) || 1;
      const sx = -(nz - pz) / len, sz = (nx - px) / len;
      const y = ground(x, z);
      position.push(x, y, z, x, y, z);
      side.push(sx / 2, width, sz / 2, -sx / 2, width, -sz / 2);
      col.push(color.r, color.g, color.b, color.r, color.g, color.b);
      if (i > 0) {
        const v = start + (i - 1) * 2;
        index.push(v, v + 1, v + 2, v + 1, v + 3, v + 2);
      }
    }
  }
  for (const lake of lakes) {
    const ring: Vector2[] = [];
    for (let i = 0; i + 1 < lake.length; i += 2) ring.push(new Vector2(lake[i], lake[i + 1]));
    if (ring.length < 3) continue;
    const shore = ring.map((p) => ground(p.x, p.y)).sort((a, b) => a - b);
    const level = shore[shore.length >> 1];
    const start = position.length / 3;
    for (const p of ring) {
      position.push(p.x, level, p.y);
      side.push(0, 0, 0);
      col.push(color.r, color.g, color.b);
    }
    for (const [a, b, c] of ShapeUtils.triangulateShape(ring, [])) index.push(start + a, start + b, start + c);
  }
  return geometry({ position, color: col, aSide: side, index });
}

/** Rivers and lakes in one mesh, holding the last of the sky's light. */
export function waterways(features: Features, ground: Ground) {
  const water = new Mesh(ribbonGeometry(features.rivers, 0x8d86ac, 0.8, ground, features.lakes), ribbonMaterial());
  water.renderOrder = 1;
  return water;
}
