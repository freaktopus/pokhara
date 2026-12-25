import * as THREE from 'three';
import { HDRLoader } from 'three/addons/loaders/HDRLoader.js';

// The place games' own small 3D stage (docs/specs/place-games.md): one renderer over the resting city, its light taken
// from photographed surroundings (public/games/*.hdr), and the shapes and surfaces built by pipeline/games.

const BASE = `${import.meta.env.BASE_URL}games/`;

export interface Stage {
  readonly renderer: THREE.WebGLRenderer;
  readonly canvas: HTMLCanvasElement;
  readonly scene: THREE.Scene;
  readonly camera: THREE.PerspectiveCamera;
  /** Canvas size in CSS pixels. */
  readonly width: number;
  readonly height: number;
  /** A CPU renderer: no shadows, no reflections worth the wait. */
  readonly soft: boolean;
  /** Runs after the size changes, and once now. */
  onSize(fn: (width: number, height: number) => void): void;
  /** A photographed surface: colour, normal and arm maps, repeated `repeat` times. */
  surface(name: string, repeat?: number): THREE.MeshStandardMaterial;
  /** A sculpted piece from pipeline/games/build-pieces.ts. */
  mesh(name: string): Promise<THREE.BufferGeometry>;
  /** Lights the scene from a probe. */
  light(name: string, intensity: number): Promise<void>;
  /** Resolves when every surface asked for has loaded (or failed: the game still plays). */
  ready(): Promise<void>;
  render(dt: number): void;
  dispose(): void;
}

let shared: THREE.WebGLRenderer | null = null; // one GL context for the whole visit

export function createStage(host: HTMLElement): Stage {
  const renderer = (shared ??= new THREE.WebGLRenderer({ antialias: true, alpha: true, powerPreference: 'high-performance' }));
  const gl = renderer.getContext();
  const info = gl.getExtension('WEBGL_debug_renderer_info');
  const soft = /swiftshader|llvmpipe|softpipe|software/i.test(info ? String(gl.getParameter(info.UNMASKED_RENDERER_WEBGL)) : '');
  renderer.toneMapping = THREE.AgXToneMapping;
  renderer.toneMappingExposure = 1.25;
  renderer.shadowMap.enabled = !soft;
  renderer.shadowMap.type = THREE.PCFShadowMap;
  renderer.setClearColor(0, 0);
  const canvas = renderer.domElement;
  canvas.className = 'pg-canvas';
  canvas.setAttribute('aria-hidden', 'true');
  host.prepend(canvas);
  const scene = new THREE.Scene();
  const camera = new THREE.PerspectiveCamera(30, 1, 0.1, 100);
  const manager = new THREE.LoadingManager();
  const loader = new THREE.TextureLoader(manager);
  const loads: Promise<unknown>[] = [];
  const sizers: ((w: number, h: number) => void)[] = [];
  let width = 1, height = 1, ratio = soft ? 0.75 : Math.min(devicePixelRatio || 1, 2);
  const resize = () => {
    width = host.clientWidth || 1;
    height = host.clientHeight || 1;
    renderer.setPixelRatio(ratio);
    renderer.setSize(width, height, false);
    camera.aspect = width / height;
    for (const fn of sizers) fn(width, height);
    camera.updateProjectionMatrix();
  };
  const watch = new ResizeObserver(resize);
  watch.observe(host);
  resize();
  // A phone that can't hold 40 frames a second gives up sharpness before smoothness, once.
  let slow = 0, seen = 0;

  const texture = (file: string, repeat: number, color = false) => {
    let t!: THREE.Texture;
    loads.push(new Promise<void>((done) => (t = loader.load(BASE + file, () => done(), undefined, () => done()))));
    t.wrapS = t.wrapT = THREE.RepeatWrapping;
    t.repeat.set(repeat, repeat);
    t.anisotropy = soft ? 1 : Math.min(8, renderer.capabilities.getMaxAnisotropy());
    if (color) t.colorSpace = THREE.SRGBColorSpace;
    return t;
  };

  return {
    renderer, canvas, scene, camera, soft,
    get width() {
      return width;
    },
    get height() {
      return height;
    },
    onSize(fn) {
      sizers.push(fn);
      fn(width, height);
      camera.updateProjectionMatrix();
    },
    surface(name, repeat = 1) {
      const arm = texture(`${name}-arm.webp`, repeat);
      return new THREE.MeshStandardMaterial({ map: texture(`${name}-color.webp`, repeat, true), normalMap: texture(`${name}-normal.webp`, repeat), aoMap: arm, roughnessMap: arm, metalnessMap: arm, metalness: 1, roughness: 1 });
    },
    mesh: async (name) => {
      const res = await fetch(`${BASE}${name}.mesh`);
      if (!res.ok) throw new Error(`${name}: HTTP ${res.status}`);
      const data = await res.arrayBuffer();
      const [count, triangles] = new Uint32Array(data, 0, 2);
      const g = new THREE.BufferGeometry();
      const v = new THREE.InterleavedBuffer(new Int16Array(data, 8, count * 5), 5);
      const bytes = new Int8Array(data, 8, count * 10);
      const normal = new Int8Array(count * 4), patina = new Uint8Array(count);
      for (let i = 0; i < count; i++) {
        normal.set(bytes.subarray(i * 10 + 6, i * 10 + 9), i * 4);
        patina[i] = bytes[i * 10 + 9];
      }
      // Positions as floats: a normalised int16 can't reach past 1.
      const position = new Float32Array(count * 3);
      for (let i = 0; i < count * 3; i++) position[i] = v.array[Math.floor(i / 3) * 5 + (i % 3)] / 16384;
      g.setAttribute('position', new THREE.BufferAttribute(position, 3));
      g.setAttribute('normal', new THREE.BufferAttribute(normal, 4, true));
      g.setAttribute('patina', new THREE.BufferAttribute(patina, 1, true));
      g.setIndex(new THREE.BufferAttribute(new Uint16Array(data, 8 + count * 10, triangles * 3), 1));
      g.computeBoundingSphere();
      return g;
    },
    async light(name, intensity) {
      const t = await new HDRLoader().loadAsync(`${BASE}${name}.hdr`).catch(() => null);
      if (!t) {
        scene.add(new THREE.HemisphereLight(0xdfe8f0, 0x6b5b48, 1.6 * intensity));
        return;
      }
      t.mapping = THREE.EquirectangularReflectionMapping;
      const gen = new THREE.PMREMGenerator(renderer);
      scene.environment = gen.fromEquirectangular(t).texture;
      scene.environmentIntensity = intensity;
      gen.dispose();
      t.dispose();
    },
    ready: async () => void (await Promise.all(loads)),
    render(dt) {
      if (!soft && ratio > 1 && ++seen > 60) {
        slow = slow * 0.97 + dt * 0.03;
        if (slow > 0.026 && seen > 240) {
          ratio = 1;
          resize();
        }
      }
      renderer.render(scene, camera);
    },
    dispose() {
      watch.disconnect();
      canvas.remove();
      const seenThings = new Set<{ dispose(): void }>();
      scene.traverse((o) => {
        const m = o as THREE.Mesh;
        if (m.geometry) seenThings.add(m.geometry);
        for (const mat of m.material ? [m.material].flat() : []) {
          seenThings.add(mat);
          for (const v of Object.values(mat)) if (v instanceof THREE.Texture) seenThings.add(v);
        }
        if (o instanceof THREE.Light && 'shadow' in o) (o as THREE.DirectionalLight).dispose();
      });
      for (const x of seenThings) x.dispose();
      scene.environment?.dispose();
      renderer.renderLists.dispose();
    },
  };
}

/** A cast or carved material: `deep` gathers in its grooves (the mesh's `patina`), dull. */
export function carved(look: THREE.MeshPhysicalMaterialParameters, deep: number, deepRough = 0.85): THREE.MeshPhysicalMaterial {
  const m = new THREE.MeshPhysicalMaterial(look);
  const uniforms = { deep: { value: new THREE.Color(deep) }, deepRough: { value: deepRough } };
  m.onBeforeCompile = (s) => {
    Object.assign(s.uniforms, uniforms);
    s.vertexShader = s.vertexShader.replace('#include <common>', '#include <common>\nattribute float patina; varying float vPatina;').replace('#include <begin_vertex>', '#include <begin_vertex>\nvPatina = patina;');
    s.fragmentShader = s.fragmentShader
      .replace('#include <common>', '#include <common>\nvarying float vPatina; uniform vec3 deep; uniform float deepRough;')
      .replace('#include <color_fragment>', '#include <color_fragment>\nfloat pat = smoothstep(0.12, 0.8, vPatina); diffuseColor.rgb = mix(diffuseColor.rgb, deep, pat);')
      .replace('#include <roughnessmap_fragment>', '#include <roughnessmap_fragment>\nroughnessFactor = mix(roughnessFactor, deepRough, pat);');
  };
  return m;
}

/** Moves `from` towards `to` at `rate` a second, however long the frame. */
export const ease = (from: number, to: number, rate: number, dt: number) => to + (from - to) * Math.exp(-rate * dt);
