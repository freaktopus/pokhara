import { BufferAttribute, BufferGeometry, NoColorSpace, Texture, type Vector3 } from 'three';
import type { RegionAsset } from './files';
import { project } from './projection';

export * from './files';

/** A region's elevation grid (metres) and its extent in map km, for height queries on the CPU. */
export class HeightGrid {
  constructor(
    readonly metres: Float32Array,
    readonly width: number,
    readonly height: number,
    readonly bounds: [number, number, number, number], // minX, minZ, maxX, maxZ (km)
  ) {}

  static fromRegion(region: RegionAsset, pixels: ImageData) {
    const [x0, z0] = project(region.lon[0], region.lat[1]);
    const [x1, z1] = project(region.lon[1], region.lat[0]);
    const metres = new Float32Array(pixels.width * pixels.height);
    for (let k = 0; k < metres.length; k++) metres[k] = pixels.data[k * 4] * 256 + pixels.data[k * 4 + 1];
    return new HeightGrid(metres, pixels.width, pixels.height, [x0, z0, x1, z1]);
  }

  contains(x: number, z: number) {
    const [x0, z0, x1, z1] = this.bounds;
    return x >= x0 && x <= x1 && z >= z0 && z <= z1;
  }

  /** Bilinear elevation in km at map point (x, z). */
  at(x: number, z: number): number {
    const [x0, z0, x1, z1] = this.bounds;
    const fx = Math.min(this.width - 1.001, Math.max(0, ((x - x0) / (x1 - x0)) * this.width - 0.5));
    const fz = Math.min(this.height - 1.001, Math.max(0, ((z - z0) / (z1 - z0)) * this.height - 0.5));
    const i = Math.floor(fx), j = Math.floor(fz), tx = fx - i, tz = fz - j;
    const m = this.metres, w = this.width, k = j * w + i;
    const top = m[k] * (1 - tx) + m[k + 1] * tx;
    const bottom = m[k + w] * (1 - tx) + m[k + w + 1] * tx;
    return (top * (1 - tz) + bottom * tz) / 1000;
  }

  /** A grid mesh over the region, heights in km times `exaggeration` in position.y. */
  geometry(step: number, exaggeration = 1): BufferGeometry {
    const [x0, z0, x1, z1] = this.bounds;
    const cols = Math.floor((this.width - 1) / step) + 1, rows = Math.floor((this.height - 1) / step) + 1;
    const pos = new Float32Array(cols * rows * 3), uv = new Float32Array(cols * rows * 2);
    for (let r = 0; r < rows; r++) {
      const j = Math.min(this.height - 1, r * step);
      for (let c = 0; c < cols; c++) {
        const i = Math.min(this.width - 1, c * step), v = r * cols + c;
        const u = (i + 0.5) / this.width, t = (j + 0.5) / this.height;
        pos[v * 3] = x0 + u * (x1 - x0);
        pos[v * 3 + 1] = (this.metres[j * this.width + i] / 1000) * exaggeration;
        pos[v * 3 + 2] = z0 + t * (z1 - z0);
        uv[v * 2] = u;
        uv[v * 2 + 1] = t; // textures upload top row first (no flip), so v = 0 is the northern edge
      }
    }
    const index = new Uint32Array((cols - 1) * (rows - 1) * 6);
    let n = 0;
    for (let r = 0; r < rows - 1; r++) {
      for (let c = 0; c < cols - 1; c++) {
        const a = r * cols + c, b = a + 1, d = a + cols, e = d + 1;
        index.set([a, d, b, b, d, e], n);
        n += 6;
      }
    }
    const geo = new BufferGeometry();
    geo.setAttribute('position', new BufferAttribute(pos, 3));
    geo.setAttribute('uv', new BufferAttribute(uv, 2));
    geo.setIndex(new BufferAttribute(index, 1));
    return geo;
  }
}

/**
 * Soft sun shadows baked per vertex: walk from each point toward the sun over the (exaggerated) heightmap and
 * see how close the terrain comes to the ray. Done once at load, so the long Himalayan shadows cost no frame time.
 */
export function sunShadow(grid: HeightGrid, sun: Vector3, exaggeration: number): Float32Array {
  const { width: w, height: h, metres } = grid;
  const [x0, z0, x1, z1] = grid.bounds;
  const dx = (x1 - x0) / (w - 1), dz = (z1 - z0) / (h - 1); // km per pixel
  const flat = Math.hypot(sun.x, sun.z);
  const sx = sun.x / flat, sz = sun.z / flat, rise = sun.y / flat; // per km along the ground
  const stepKm = Math.min(dx, dz);
  let top = 0;
  for (const m of metres) top = Math.max(top, m);
  top = (top / 1000) * exaggeration;
  const lit = new Float32Array(w * h);
  for (let j = 0; j < h; j++) {
    for (let i = 0; i < w; i++) {
      const start = (metres[j * w + i] / 1000) * exaggeration;
      let light = 1;
      for (let t = stepKm; ; t += stepKm) {
        const ray = start + t * rise;
        if (ray > top) break;
        const pi = i + (sx * t) / dx, pj = j + (sz * t) / dz;
        if (pi < 0 || pj < 0 || pi > w - 1 || pj > h - 1) break;
        const ground = (metres[Math.round(pj) * w + Math.round(pi)] / 1000) * exaggeration;
        light = Math.min(light, (ray - ground) / (t * 0.08) + 0.5); // penumbra widens with distance
        if (light <= 0) break;
      }
      lit[j * w + i] = Math.min(1, Math.max(0, light));
    }
  }
  return lit;
}

/** A data texture (no colour management), such as the province mask. */
export async function dataTexture(blob: Blob): Promise<Texture> {
  const bitmap = await createImageBitmap(blob, { colorSpaceConversion: 'none', premultiplyAlpha: 'none' });
  const texture = new Texture(bitmap);
  texture.flipY = false;
  texture.colorSpace = NoColorSpace;
  texture.needsUpdate = true;
  return texture;
}
