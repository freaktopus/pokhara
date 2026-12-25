// Renders Poly Haven models (CC0) to flat pictures with clear backgrounds, in Chrome with three.js, for the
// foliage and shop builders. Everything is orthographic and lit softly from above, as open shade is.
import { createReadStream, existsSync } from 'node:fs';
import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import { join, normalize } from 'node:path';
import { chromium, type Page } from '@playwright/test';
import sharp from 'sharp';
import { CACHE, model } from './polyhaven.ts';

const THREE = new URL('../../node_modules/three/', import.meta.url).pathname;
const CHROME = [process.env.CHROME, '/usr/bin/google-chrome-stable', '/opt/google/chrome/chrome'].find((p) => p && existsSync(p));

/** One model put in the picture: turned (degrees), scaled and moved in metres; `name` keeps only the nodes matching. */
export interface Thing {
  id: string;
  at?: [number, number, number];
  turn?: [number, number, number];
  scale?: number;
  /** The point of the model that goes to `at` and that it turns about (its own metres). */
  pivot?: [number, number, number];
  /** Leave out what lies below this height of the model, such as its trunk. */
  cut?: number;
  /** Keep only what grows within this many metres of the pivot, ragged at its edge: a bough out of a crown. */
  ball?: number;
  /** Leave out the materials whose name matches this, such as bark. */
  bare?: string;
  /** Keep only top-level parts whose name matches this pattern. */
  only?: string;
  /** Multiplies its colour. */
  tint?: [number, number, number];
}
export interface View {
  things: Thing[];
  /** What the picture spans, in metres: left, right, bottom, top, looking down -z (or straight down with `top`). */
  box?: [number, number, number, number];
  /** Keep only what lies between these depths, in metres (z, nearest first). */
  slab?: [number, number];
  width: number;
  height: number;
  /** Light from straight above against light from all round (0..1). */
  contrast?: number;
  above?: boolean;
}

export interface Studio {
  shoot(view: View): Promise<Buffer>;
  close(): Promise<void>;
}

const HTML = `<!doctype html><script type="importmap">{"imports":{"three":"/three/build/three.module.js","three/addons/":"/three/examples/jsm/"}}</script><script type="module">
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
const loader = new GLTFLoader();
const cache = new Map();
const load = (id) => cache.get(id) ?? (cache.set(id, loader.loadAsync('/models/' + id + '/' + id + '.gltf').then((g) => g.scene)), cache.get(id));
const renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true, preserveDrawingBuffer: true });
renderer.localClippingEnabled = true;
renderer.setClearColor(0, 0);
renderer.toneMapping = THREE.NoToneMapping;
window.sizes = async (id) => { const s = await load(id); const b = new THREE.Box3().setFromObject(s); return { min: b.min.toArray(), max: b.max.toArray(), parts: s.children.map((c) => { const q = new THREE.Box3().setFromObject(c); return [c.name, q.min.toArray().map((v) => +v.toFixed(2)), q.max.toArray().map((v) => +v.toFixed(2))]; }) }; };
window.shoot = async (v) => {
  const scene = new THREE.Scene();
  const k = v.contrast ?? 0.5;
  scene.add(new THREE.HemisphereLight(0xffffff, 0x8a8a80, Math.PI * (1 - k * 0.5)));
  const sun = new THREE.DirectionalLight(0xffffff, Math.PI * k);
  sun.position.set(0.35, 1, 0.6);
  scene.add(sun);
  for (const t of v.things) {
    const src = (await load(t.id)).clone(true);
    const mats = [];
    if (t.only) for (const c of [...src.children]) if (!new RegExp(t.only).test(c.name)) src.remove(c);
    src.traverse((o) => {
      if (!o.isMesh) return;
      if (t.bare && new RegExp(t.bare).test(o.material.name)) return void (o.visible = false);
      o.material = o.material.clone();
      o.material.side = THREE.DoubleSide;
      o.material.metalness = Math.min(o.material.metalness, 0.2);
      o.material.envMap = null;
      if (o.material.map) o.material.map.anisotropy = 8;
      if (t.tint) o.material.color.multiply(new THREE.Color().setRGB(...t.tint));
      // The leaves are cut out roughly; their photograph is black beyond the true edge.
      o.material.onBeforeCompile = (sh) => { sh.fragmentShader = sh.fragmentShader.replace('#include <map_fragment>', '#include <map_fragment>\\n if (max(max(sampledDiffuseColor.r, sampledDiffuseColor.g), sampledDiffuseColor.b) < 0.012) discard;'); };
      mats.push(o.material);
      if (t.ball) {
        const g = o.geometry, at = g.attributes.position, p = new THREE.Vector3(), q = new THREE.Vector3(), c = new THREE.Vector3(...t.pivot), keep = [];
        const ix = g.index ? g.index.array : Uint32Array.from({ length: at.count }, (_, i) => i);
        src.updateMatrixWorld(true);
        for (let i = 0; i < ix.length; i += 3) {
          p.set(0, 0, 0);
          for (let j = 0; j < 3; j++) p.add(q.fromBufferAttribute(at, ix[i + j]));
          p.divideScalar(3).applyMatrix4(o.matrixWorld).sub(c);
          const rag = 0.72 + 0.28 * Math.sin(p.x * 11 + 3 * Math.sin(p.y * 9)) * Math.sin(p.z * 10 + p.y * 7);
          if (p.length() < t.ball * rag) keep.push(ix[i], ix[i + 1], ix[i + 2]);
        }
        o.geometry = new THREE.BufferGeometry().setIndex(keep);
        for (const [name, a] of Object.entries(g.attributes)) o.geometry.setAttribute(name, a);
      }
      if (v.slab) o.material.clippingPlanes = [new THREE.Plane(new THREE.Vector3(0, 0, -1), v.slab[0]), new THREE.Plane(new THREE.Vector3(0, 0, 1), -v.slab[1])];
    });
    const g = new THREE.Group();
    src.position.sub(new THREE.Vector3(...(t.pivot ?? [0, 0, 0])));
    g.add(src);
    const r = (t.turn ?? [0, 0, 0]).map((d) => (d * Math.PI) / 180);
    g.rotation.set(...r);
    g.scale.setScalar(t.scale ?? 1);
    g.position.set(...(t.at ?? [0, 0, 0]));
    scene.add(g);
    g.updateMatrixWorld(true);
    if (t.cut !== undefined) for (const m of mats) m.clippingPlanes = [...(m.clippingPlanes ?? []), new THREE.Plane(new THREE.Vector3(0, 1, 0), (t.pivot?.[1] ?? 0) - t.cut).applyMatrix4(g.matrixWorld)];
  }
  let box = v.box;
  if (!box) {
    const b = new THREE.Box3().setFromObject(scene);
    const [w, h] = v.above ? [b.max.x - b.min.x, b.max.z - b.min.z] : [b.max.x - b.min.x, b.max.y - b.min.y];
    const [cx, cy] = [(b.max.x + b.min.x) / 2, v.above ? -(b.max.z + b.min.z) / 2 : (b.max.y + b.min.y) / 2];
    const s = Math.max(w / v.width, h / v.height) * 0.51;
    box = [cx - s * v.width, cx + s * v.width, cy - s * v.height, cy + s * v.height];
  }
  const cam = new THREE.OrthographicCamera(box[0], box[1], box[3], box[2], 0.01, 200);
  if (v.above) { cam.position.set(0, 100, 0); cam.up.set(0, 0, -1); cam.lookAt(0, 0, 0); } else cam.position.set(0, 0, 100);
  const S = 3;
  renderer.setSize(v.width * S, v.height * S, false);
  renderer.render(scene, cam);
  return renderer.domElement.toDataURL('image/png');
};
[window.load, window.THREE] = [load, THREE];
window.ready = true;
</script>`;

export async function studio(): Promise<Studio & { page: Page }> {
  const browser = await chromium.launch({ ...(CHROME ? { executablePath: CHROME } : {}), args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist'] });
  const page = await browser.newPage();
  page.on('console', (m) => m.type() === 'error' && console.error(m.text()));
  page.on('pageerror', (e) => console.error(e.message));
  const server = createServer((req, res) => {
    const path = decodeURIComponent(new URL(req.url ?? '/', 'http://studio').pathname);
    if (path === '/') return void res.setHeader('content-type', 'text/html').end(HTML);
    const file = normalize(path.startsWith('/three/') ? join(THREE, path.slice(7)) : join(CACHE, path.slice(8)));
    if (!(file.startsWith(THREE) || file.startsWith(CACHE)) || !existsSync(file)) return void res.writeHead(404).end();
    if (path.endsWith('.js')) res.setHeader('content-type', 'text/javascript');
    createReadStream(file).pipe(res);
  });
  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done));
  await page.goto(`http://127.0.0.1:${(server.address() as AddressInfo).port}/`);
  await page.waitForFunction(() => (window as unknown as { ready?: boolean }).ready);
  return {
    page,
    async shoot(view) {
      for (const t of view.things) await model(t.id);
      const url = await page.evaluate((v) => (window as unknown as { shoot(v: View): Promise<string> }).shoot(v), view);
      return sharp(Buffer.from(url.slice(url.indexOf(',') + 1), 'base64')).resize(view.width, view.height, { kernel: 'lanczos3' }).ensureAlpha().png().toBuffer();
    },
    async close() {
      server.close();
      await browser.close();
    },
  };
}
