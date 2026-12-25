import { Box3, BufferAttribute, BufferGeometry, Frustum, Matrix4, Mesh, SRGBColorSpace, Texture, Vector3, Vector4, type PerspectiveCamera, type ShaderMaterial, type WebGLRenderer } from 'three';

/** Written by pipeline/landing-map/build-imagery.ts: a quadtree of 512 px satellite tiles over a square in map km. */
export interface TileIndex {
  attribution: string;
  origin: [number, number];
  span: number;
  tile: number;
  /** Height samples per side of a tile's elevation grid, and the first level that has them. */
  grid: number;
  heightsFrom: number;
  levels: Record<string, string[]>;
}

const SEGMENTS = 64; // grid cells per patch side
const MAX_TEXTURES = 140; // about 200 MB of GPU memory at most
const MAX_PATCHES = 260;
const PARALLEL = 6;

interface Node {
  level: number;
  i: number;
  j: number;
  texture: Texture | null;
  heights: Float32Array | null; // km, exaggerated, on the tile's grid × grid samples
  loading: boolean;
  used: number; // frame last drawn, for eviction
}

/**
 * Satellite imagery on the terrain, sharp at any zoom: each frame picks, per area, the coarsest tile whose texels
 * aren't magnified on screen, and draws it as a patch of terrain. A tile still loading is drawn from its nearest
 * loaded ancestor. Patches share edges' heights and hang a short skirt below their edges, so seams never show.
 */
export function createTiles(
  index: TileIndex,
  base: string,
  exaggeration: number,
  ground: (x: number, z: number) => number, // km, already exaggerated; where no tile has heights yet
  shadow: (x: number, z: number) => number, // 0 … 1 sunlight
  material: (map: Texture, uvRect: Vector4) => ShaderMaterial,
  renderer: WebGLRenderer,
  onLoad: () => void,
) {
  const exists = Object.fromEntries(Object.entries(index.levels).map(([l, list]) => [l, new Set(list)]));
  const nodes = new Map<string, Node>();
  const patches = new Map<string, { mesh: Mesh; used: number }>();
  const anisotropy = Math.min(8, renderer.capabilities.getMaxAnisotropy());
  let frame = 0;
  let queue: Node[] = [];
  let active = 0;

  const key = (l: number, i: number, j: number) => `${l}/${i}_${j}`;
  const has = (l: number, i: number, j: number) => exists[l]?.has(`${i}_${j}`) ?? false;
  const rect = (l: number, i: number, j: number) => {
    const size = index.span / 2 ** l;
    return [index.origin[0] + i * size, index.origin[1] + j * size, size] as const;
  };
  function node(l: number, i: number, j: number): Node {
    const k = key(l, i, j);
    let n = nodes.get(k);
    if (!n) nodes.set(k, (n = { level: l, i, j, texture: null, heights: null, loading: false, used: 0 }));
    return n;
  }

  function request(n: Node): void {
    if (n.texture || n.loading) return;
    n.loading = true;
    queue.push(n);
    pump();
  }
  function pump(): void {
    // Coarse tiles first: they fill the most screen per byte.
    queue.sort((a, b) => a.level - b.level);
    while (active < PARALLEL && queue.length) {
      const n = queue.shift()!;
      active++;
      const file = `${base}tiles/${n.level}/${n.i}_${n.j}`;
      const get = (url: string) =>
        fetch(url).then((res) => {
          if (!res.ok) throw new Error(`${url}: HTTP ${res.status}`);
          return res.blob();
        });
      // The elevation grid comes with the imagery from heightsFrom down; without it, the coarse terrain stands in.
      const grid = n.level >= index.heightsFrom ? get(`${file}.h.png`).then(decodeHeights).catch(() => null) : Promise.resolve(null);
      Promise.all([get(`${file}.webp`).then((blob) => createImageBitmap(blob)), grid])
        .then(([bitmap, heights]) => {
          n.heights = heights;
          const t = new Texture(bitmap);
          t.flipY = false; // row 0 of a tile is its north edge, like the map's z
          t.colorSpace = SRGBColorSpace;
          t.anisotropy = anisotropy;
          t.needsUpdate = true;
          n.texture = t;
          onLoad();
        })
        .catch((err) => console.warn(err))
        .finally(() => {
          n.loading = false;
          active--;
          pump();
        });
    }
  }

  async function decodeHeights(blob: Blob): Promise<Float32Array> {
    const bitmap = await createImageBitmap(blob);
    const canvas = new OffscreenCanvas(bitmap.width, bitmap.height);
    const ctx = canvas.getContext('2d')!;
    ctx.drawImage(bitmap, 0, 0);
    const px = ctx.getImageData(0, 0, bitmap.width, bitmap.height).data;
    const out = new Float32Array(bitmap.width * bitmap.height);
    for (let k = 0; k < out.length; k++) out[k] = ((px[k * 4] * 256 + px[k * 4 + 1]) / 1000) * exaggeration;
    return out;
  }

  /** Height at a point from a node's own grid (bilinear). */
  function sampleNode(n: Node, x: number, z: number): number {
    const [x0, z0, size] = rect(n.level, n.i, n.j);
    const g = index.grid, last = g - 1.0001;
    const fx = Math.min(last, Math.max(0, ((x - x0) / size) * (g - 1))), fz = Math.min(last, Math.max(0, ((z - z0) / size) * (g - 1)));
    const i = Math.floor(fx), j = Math.floor(fz), u = fx - i, v = fz - j, h = n.heights!, k = j * g + i;
    return (h[k] * (1 - u) + h[k + 1] * u) * (1 - v) + (h[k + g] * (1 - u) + h[k + g + 1] * u) * v;
  }

  /** The sharpest loaded height at a point, or null where no tile with heights has arrived yet. */
  function heightAt(x: number, z: number): number | null {
    let best: Node | null = null;
    let l = 0, i = 0, j = 0;
    for (;;) {
      const n = nodes.get(key(l, i, j));
      if (!n) break;
      if (n.heights) best = n;
      const size = index.span / 2 ** (l + 1);
      const ci = Math.floor((x - index.origin[0]) / size), cj = Math.floor((z - index.origin[1]) / size);
      if (!has(l + 1, ci, cj)) break;
      l++;
      i = ci;
      j = cj;
    }
    return best ? sampleNode(best, x, z) : null;
  }

  /**
   * Terrain under a square of the map: a grid whose heights come from the sharpest elevation grid covering it,
   * normals from those heights, sun shadow, and a skirt around its edge.
   */
  function geometry(x0: number, z0: number, size: number, source: Node | null): BufferGeometry {
    const n = SEGMENTS, side = n + 3; // one extra ring each side for the skirt
    const position = new Float32Array(side * side * 3);
    const normal = new Float32Array(side * side * 3);
    const uv = new Float32Array(side * side * 2);
    const sun = new Float32Array(side * side);
    const d = size / n, skirt = size * 0.02 + 0.3;
    const h = new Float32Array((n + 1) * (n + 1));
    for (let b = 0; b <= n; b++) for (let a = 0; a <= n; a++) h[b * (n + 1) + a] = source ? sampleNode(source, x0 + a * d, z0 + b * d) : ground(x0 + a * d, z0 + b * d);
    const H = (a: number, b: number) => h[Math.min(n, Math.max(0, b)) * (n + 1) + Math.min(n, Math.max(0, a))];
    for (let b = 0; b < side; b++) {
      for (let a = 0; a < side; a++) {
        const ia = Math.min(n, Math.max(0, a - 1)), ib = Math.min(n, Math.max(0, b - 1));
        const x = x0 + ia * d, z = z0 + ib * d;
        const edge = a === 0 || b === 0 || a === side - 1 || b === side - 1;
        const k = b * side + a;
        position.set([x, H(ia, ib) - (edge ? skirt : 0), z], k * 3);
        const nx = -(H(ia + 1, ib) - H(ia - 1, ib)) / (2 * d), nz = -(H(ia, ib + 1) - H(ia, ib - 1)) / (2 * d);
        const l = Math.hypot(nx, 1, nz);
        normal.set([nx / l, 1 / l, nz / l], k * 3);
        uv.set([ia / n, ib / n], k * 2);
        sun[k] = shadow(x, z);
      }
    }
    const indices: number[] = [];
    for (let b = 0; b < side - 1; b++) {
      for (let a = 0; a < side - 1; a++) {
        const k = b * side + a;
        indices.push(k, k + side, k + 1, k + 1, k + side, k + side + 1);
      }
    }
    const g = new BufferGeometry();
    g.setAttribute('position', new BufferAttribute(position, 3));
    g.setAttribute('normal', new BufferAttribute(normal, 3));
    g.setAttribute('uv', new BufferAttribute(uv, 2));
    g.setAttribute('aShadow', new BufferAttribute(sun, 1));
    g.setIndex(indices);
    return g;
  }

  const frustum = new Frustum();
  const m = new Matrix4();
  const centre = new Vector3();
  let drawn: Mesh[] = [];
  const wanted = new Set<string>(); // tile files a prefetch pass would like (level/i_j)

  /** A patch: the square (x0, z0, size) textured from node `tex` (which may be an ancestor covering it). */
  function patch(x0: number, z0: number, size: number, tex: Node): Mesh {
    const k = `${x0.toFixed(3)},${z0.toFixed(3)},${size}|${key(tex.level, tex.i, tex.j)}`;
    let p = patches.get(k);
    if (!p) {
      const [tx, tz, ts] = rect(tex.level, tex.i, tex.j);
      const uvRect = new Vector4((x0 - tx) / ts, (z0 - tz) / ts, size / ts, size / ts);
      // Heights from the texture's node, or its nearest ancestor that has them.
      let source: Node | null = tex;
      while (source && !source.heights) source = source.level > 0 ? nodes.get(key(source.level - 1, source.i >> 1, source.j >> 1)) ?? null : null;
      const mesh = new Mesh(geometry(x0, z0, size, source), material(tex.texture!, uvRect));
      mesh.frustumCulled = false;
      patches.set(k, (p = { mesh, used: frame }));
    }
    p.used = frame;
    tex.used = frame;
    return p.mesh;
  }

  const box = new Box3();
  function visible(x0: number, z0: number, size: number, top: number): boolean {
    box.min.set(x0, -2, z0);
    box.max.set(x0 + size, top, z0 + size);
    return frustum.intersectsBox(box);
  }

  return {
    /** The meshes to draw this frame for this camera; requests the tiles it would like to have. */
    /**
     * The meshes to draw this frame for this camera, requesting the tiles it would like. With `mode`, nothing is
     * drawn: 'request' loads those tiles now (a flight's destination); 'prefetch' only lists their files, for
     * `prefetch` to fetch into the browser's cache in quiet moments.
     */
    select(camera: PerspectiveCamera, viewportPx: number, relief: number, mode: 'draw' | 'request' | 'prefetch' = 'draw'): Mesh[] {
      const warmOnly = mode !== 'draw';
      if (!warmOnly) frame++;
      frustum.setFromProjectionMatrix(m.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse));
      const pxPerKm = viewportPx / (2 * Math.tan((camera.fov * Math.PI) / 360));
      drawn = [];
      const visit = (l: number, i: number, j: number, fallback: Node | null): void => {
        const [x0, z0, size] = rect(l, i, j);
        if (!visible(x0, z0, size, 25 * relief)) return;
        const n = node(l, i, j);
        if (mode === 'prefetch') {
          if (!n.texture) wanted.add(`${l}/${i}_${j}`);
        } else request(n);
        const tex = n.texture ? n : fallback;
        // Refine while a texel would cover more than about a screen pixel.
        centre.set(x0 + size / 2, ground(x0 + size / 2, z0 + size / 2) * relief, z0 + size / 2);
        const dist = Math.max(0.5, camera.position.distanceTo(centre) - size * 0.72);
        const texelPx = ((size / index.tile) * pxPerKm) / dist;
        const children = [0, 1, 2, 3].map((q) => [l + 1, i * 2 + (q & 1), j * 2 + (q >> 1)] as const);
        if (texelPx > 1.1 && children.some((c) => has(...c))) {
          for (const c of children) {
            if (has(...c)) visit(...c, tex);
            else if (tex && !warmOnly) {
              const [cx, cz, cs] = rect(...c);
              if (visible(cx, cz, cs, 25 * relief)) drawn.push(patch(cx, cz, cs, tex));
            }
          }
          return;
        }
        if (tex && !warmOnly) drawn.push(patch(x0, z0, size, tex));
      };
      visit(0, 0, 0, null);
      if (warmOnly) return [];
      evict();
      return drawn;
    },
    heightAt,
    /** Fetches the files `select(…, 'prefetch')` listed into the browser cache, a few at a time, when idle. */
    prefetch(): Promise<void> {
      const files = [...wanted].flatMap((k) => [`${base}tiles/${k}.webp`, ...(Number(k.split('/')[0]) >= index.heightsFrom ? [`${base}tiles/${k}.h.png`] : [])]);
      wanted.clear();
      let next = 0;
      const worker = async () => {
        while (next < files.length) {
          const url = files[next++];
          await new Promise((r) => ('requestIdleCallback' in window ? requestIdleCallback(r, { timeout: 2000 }) : setTimeout(r, 50)));
          await fetch(url, { priority: 'low' } as RequestInit).then((r) => r.blob()).catch(() => {});
        }
      };
      return Promise.all([worker(), worker(), worker()]).then(() => {});
    },
    /** Starts loading the coarse levels the first view needs; resolves when they're in. */
    async preload(levels: number, progress: (done: number, total: number) => void): Promise<void> {
      const list: Node[] = [];
      for (let l = 0; l <= levels; l++) for (const t of index.levels[l] ?? []) list.push(node(l, ...(t.split('_').map(Number) as [number, number])));
      list.forEach(request);
      await new Promise<void>((resolve) => {
        const check = () => {
          const done = list.filter((n) => n.texture).length;
          progress(done, list.length);
          if (list.every((n) => n.texture || !n.loading)) resolve();
          else setTimeout(check, 50);
        };
        check();
      });
    },
    /** Rebuilds the terrain under an area whose heights changed (a city's sharper terrain arriving). */
    invalidate(x0: number, z0: number, x1: number, z1: number): void {
      for (const [k, p] of patches) {
        const [x, z, s] = k.split('|')[0].split(',').map(Number);
        if (x < x1 && x + s > x0 && z < z1 && z + s > z0) {
          p.mesh.geometry.dispose();
          (p.mesh.material as ShaderMaterial).dispose();
          patches.delete(k);
        }
      }
    },
    /** Drops all but the coarse levels, to be fetched (from the browser's cache) and built again when next drawn. */
    release(): void {
      for (const p of patches.values()) {
        p.mesh.geometry.dispose();
        (p.mesh.material as ShaderMaterial).dispose();
      }
      patches.clear();
      for (const n of nodes.values()) {
        if (n.level > 2 && n.texture) drop(n);
      }
    },
    get loading() {
      return active > 0 || queue.length > 0;
    },
  };

  function evict(): void {
    if (patches.size > MAX_PATCHES) {
      for (const [k, p] of [...patches].sort((a, b) => a[1].used - b[1].used)) {
        if (patches.size <= MAX_PATCHES || p.used === frame) break;
        p.mesh.geometry.dispose();
        (p.mesh.material as ShaderMaterial).dispose();
        patches.delete(k);
      }
    }
    const loaded = [...nodes.values()].filter((n) => n.texture && n.level > 2); // the coarse levels always stay
    if (loaded.length <= MAX_TEXTURES) return;
    loaded.sort((a, b) => a.used - b.used);
    for (const n of loaded.slice(0, loaded.length - MAX_TEXTURES)) {
      if (n.used === frame) continue;
      const k = key(n.level, n.i, n.j);
      for (const [pk, p] of patches) {
        if (pk.endsWith(`|${k}`)) {
          p.mesh.geometry.dispose();
          (p.mesh.material as ShaderMaterial).dispose();
          patches.delete(pk);
        }
      }
      drop(n);
    }
  }

  /** Frees a tile's texture, and its picture at once rather than when the browser next tidies up. */
  function drop(n: Node): void {
    (n.texture!.image as ImageBitmap).close();
    n.texture!.dispose();
    n.texture = null;
  }
}
