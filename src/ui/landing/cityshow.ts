import {
  AdditiveBlending,
  BufferAttribute,
  CanvasTexture,
  Color,
  CylinderGeometry,
  DoubleSide,
  ExtrudeGeometry,
  Group,
  LatheGeometry,
  Mesh,
  MeshBasicMaterial,
  RingGeometry,
  ShaderMaterial,
  Shape,
  SphereGeometry,
  Sprite,
  SpriteMaterial,
  Vector2,
  Vector3,
  type BufferGeometry,
  type Scene,
} from 'three';
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js';
import { project } from './projection';
import { SUN } from './style';
import { mulberry32 } from './world';

/** A famous place in a city view: where it is (map km), and whether it's a peak (its beam is shorter). */
export interface Place {
  x: number;
  z: number;
  name: string;
  peak?: boolean;
}

const STEP = 6; // seconds each place is in the spotlight
const SCALE = 3; // aircraft at three times life size, so they read from the city view's height
// The cities' airports and their runway headings (degrees from north): one plane takes off from each.
const AIRPORTS: Record<string, { at: [number, number]; heading: number }> = {
  kathmandu: { at: [85.3591, 27.6966], heading: 20 },
  pokhara: { at: [84.0304, 28.1933], heading: 120 },
};

/** Paints baked sunlight into a geometry's vertex colours. */
function paint(geo: BufferGeometry, hex: number): BufferGeometry {
  const g = geo.index ? geo.toNonIndexed() : geo;
  g.computeVertexNormals();
  const n = g.getAttribute('normal');
  const colors = new Float32Array(n.count * 3);
  const c = new Color();
  for (let i = 0; i < n.count; i++) {
    const light = 0.6 + 0.5 * Math.max(0, n.getX(i) * SUN.x + n.getY(i) * SUN.y + n.getZ(i) * SUN.z);
    c.setHex(hex).multiplyScalar(light).toArray(colors, i * 3);
  }
  g.setAttribute('color', new BufferAttribute(colors, 3));
  g.deleteAttribute('uv');
  return g;
}

/** A twin-engine airliner, nose along +x, about 38 m long (in km), before scaling. */
function airliner(): BufferGeometry {
  const L = 0.038;
  // Fuselage: a turned profile, round nose, straight cabin, tail cone sweeping up.
  const profile = [
    [0, 0], [0.0012, 0.0006], [0.0019, 0.0022], [0.002, 0.0045], [0.002, 0.026], [0.0016, 0.032], [0.0009, 0.0365], [0.0003, 0.038],
  ].map(([r, y]) => new Vector2(r, y));
  const body = new LatheGeometry(profile, 14).rotateZ(-Math.PI / 2).translate(L / 2, 0, 0);
  const plate = (points: [number, number][], depth: number) => {
    const s = new Shape(points.map(([a, b]) => new Vector2(a, b)));
    return new ExtrudeGeometry(s, { depth, bevelEnabled: false });
  };
  // Swept wings (in plan: x along the body, y out to the tip), laid flat.
  const wing = plate([[0.006, 0], [-0.004, 0], [-0.011, 0.017], [-0.0085, 0.017]], 0.0005);
  const wings = [wing.clone().rotateX(Math.PI / 2).translate(0, -0.0008, 0.0018), wing.clone().rotateX(-Math.PI / 2).translate(0, -0.0003, -0.0018)];
  const tailplane = plate([[-0.012, 0], [-0.017, 0], [-0.019, 0.006], [-0.0175, 0.006]], 0.0003);
  const tails = [tailplane.clone().rotateX(Math.PI / 2).translate(0, 0.0006, 0.0008), tailplane.clone().rotateX(-Math.PI / 2).translate(0, 0.0009, -0.0008)];
  const fin = plate([[-0.011, 0], [-0.017, 0], [-0.0195, 0.0075], [-0.0165, 0.0075]], 0.0004).translate(0, 0.0012, -0.0002);
  const engine = new CylinderGeometry(0.0011, 0.0011, 0.004, 10).rotateZ(Math.PI / 2);
  const engines = [engine.clone().translate(0.0005, -0.0022, 0.0062), engine.clone().translate(0.0005, -0.0022, -0.0062)];
  return mergeGeometries([
    paint(body, 0xf2f2f0),
    ...wings.map((w) => paint(w, 0xd5d9de)),
    ...tails.map((t) => paint(t, 0xd5d9de)),
    paint(fin, 0x1d3f8f),
    ...engines.map((e) => paint(e, 0xb9bec4)),
  ])!.scale(SCALE, SCALE, SCALE);
}

/**
 * One small cumulus cloud: a cluster of soft round blobs, domed on top and flatter underneath, with sunlit tops and
 * greyer bases, faded to nothing well inside the canvas so no edge ever shows.
 */
function puffTexture(): CanvasTexture {
  const size = 256;
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = size;
  const ctx = canvas.getContext('2d')!;
  const rand = mulberry32(9);
  for (let i = 0; i < 46; i++) {
    const a = rand() * Math.PI, d = Math.sqrt(rand());
    // Blobs spread wide and stack up into a dome, kept well clear of the canvas edge.
    const x = size * (0.5 + Math.cos(a) * d * 0.3), y = size * (0.6 - Math.sin(a) * d * 0.22), r = size * (0.05 + rand() * 0.09);
    const g = ctx.createRadialGradient(x, y, 0, x, y, r);
    const lit = Math.round(200 + 55 * (1 - y / size)); // brighter tops, cooler bases
    g.addColorStop(0, `rgba(${lit},${lit},${Math.min(255, lit + 8)},0.55)`);
    g.addColorStop(0.7, `rgba(${lit},${lit},${Math.min(255, lit + 8)},0.2)`);
    g.addColorStop(1, `rgba(${lit},${lit},${lit},0)`);
    ctx.fillStyle = g;
    ctx.beginPath();
    ctx.arc(x, y, r, 0, Math.PI * 2);
    ctx.fill();
  }
  return new CanvasTexture(canvas);
}

/**
 * The live scene over a city while its loading screen is up: a few small clouds drifting in clear weather, an
 * airliner climbing out of the city's airport and another crossing high above, and the city's famous places lit
 * one by one. The place cards themselves are page elements (landing.ts), placed where `focus` says.
 */
export function createCityShow(scene: Scene, heightAt: (x: number, z: number) => number) {
  const group = new Group();
  group.visible = false;
  scene.add(group);
  const rand = mulberry32(31);
  let time = 0;
  let active = false;
  let places: (Place & { y: number })[] = [];
  let centre = { x: 0, y: 0, z: 0 };
  let city = '';

  // Clouds: small cumulus puffs scattered at different heights, drifting slowly with the wind.
  const puff = puffTexture();
  const clouds = Array.from({ length: 9 }, () => {
    const s = new Sprite(new SpriteMaterial({ map: puff, transparent: true, depthWrite: false, opacity: 0 }));
    s.renderOrder = 8;
    group.add(s);
    return { sprite: s, offset: [0, 0, 0], size: 1 };
  });
  const scatter = (c: (typeof clouds)[number], anywhere: boolean) => {
    c.offset = [anywhere ? (rand() - 0.5) * 34 : -17, 1.6 + rand() * 1.8, -14 + rand() * 20];
    c.size = 0.5 + rand() * 0.7; // small fair-weather clouds
  };

  // Aircraft: lit white, with red and green wingtip lights and a white strobe.
  const planeGeo = airliner();
  const plane = () => {
    const body = new Mesh(planeGeo, new MeshBasicMaterial({ vertexColors: true }));
    const light = (hex: number, x: number, z: number) => {
      const m = new Mesh(new SphereGeometry(0.0014 * SCALE, 6, 4), new MeshBasicMaterial({ color: hex }));
      m.position.set(x * SCALE, -0.0005 * SCALE, z * SCALE);
      body.add(m);
      return m;
    };
    light(0xff2a2a, -0.011, -0.0185);
    light(0x2aff6a, -0.011, 0.0185);
    const strobe = light(0xffffff, -0.0195, 0);
    group.add(body);
    return { body, strobe, from: new Vector3(), dir: new Vector3(), speed: 0.1, climb: 0, t: 0, life: 60 };
  };
  const departing = plane(), cruising = plane();
  const route = (p: ReturnType<typeof plane>, start: Vector3, headingDeg: number, speed: number, climb: number, life: number, t = 0) => {
    const h = (headingDeg * Math.PI) / 180;
    p.from.copy(start);
    p.dir.set(Math.sin(h), 0, -Math.cos(h)); // heading from north (−z), clockwise
    p.speed = speed;
    p.climb = climb;
    p.life = life;
    p.t = t;
    p.body.rotation.set(0, Math.atan2(-p.dir.z, p.dir.x), Math.atan2(climb, speed));
  };
  const takeOff = (t = 0) => {
    const a = AIRPORTS[city];
    if (!a) return;
    const [x, z] = project(...a.at);
    route(departing, new Vector3(x, heightAt(x, z) + 0.03, z), a.heading, 0.09, 0.012, 80, t);
  };
  const crossHigh = (t = 0) => {
    const heading = rand() * 360, h = (heading * Math.PI) / 180;
    const start = new Vector3(centre.x - Math.sin(h) * 28 + (rand() - 0.5) * 10, centre.y + 6 + rand() * 2, centre.z + Math.cos(h) * 28 + (rand() - 0.5) * 6);
    route(cruising, start, heading, 0.22, 0, 260, t);
  };

  // The place in the spotlight: a soft beam of light and a ring spreading on the ground.
  const beamMat = new ShaderMaterial({
    uniforms: { uAlpha: { value: 0 } },
    vertexShader: /* glsl */ `
      varying float vH;
      void main() {
        vH = uv.y;
        gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
      }`,
    fragmentShader: /* glsl */ `
      uniform float uAlpha;
      varying float vH;
      void main() { gl_FragColor = vec4(1.0, 0.84, 0.5, uAlpha * (1.0 - vH) * (1.0 - vH)); }`,
    transparent: true,
    depthWrite: false,
    blending: AdditiveBlending,
    side: DoubleSide,
  });
  const beam = new Mesh(new CylinderGeometry(0.035, 0.035, 1, 14, 1, true).translate(0, 0.5, 0), beamMat);
  const ringMat = new MeshBasicMaterial({ color: 0xffd27a, transparent: true, opacity: 0, depthWrite: false, blending: AdditiveBlending, side: DoubleSide });
  const ring = new Mesh(new RingGeometry(0.9, 1, 48).rotateX(-Math.PI / 2), ringMat);
  group.add(beam, ring);
  let current = -1, reveal = 0;
  const top = new Vector3();

  return {
    /** Starts the show over a city; while running, a call with new names (a language change) just relabels. */
    start(id: string, list: Place[], at: { x: number; z: number }) {
      places = list.map((p) => ({ ...p, y: heightAt(p.x, p.z) }));
      if (active) return;
      active = true;
      city = id;
      time = 0;
      current = -1;
      centre = { x: at.x, y: heightAt(at.x, at.z), z: at.z };
      clouds.forEach((c) => scatter(c, true));
      takeOff(rand() * 0.3);
      crossHigh(rand() * 0.5);
      group.visible = true;
    },
    stop() {
      active = false;
      group.visible = false;
    },
    /** The place in the spotlight: its index, the top of its beam (scene coordinates), and how far its card is in. */
    focus(): { index: number; at: Vector3; reveal: number } | null {
      return active && current >= 0 ? { index: current, at: top, reveal } : null;
    },
    get showing() {
      return active && current >= 0 ? places[current]?.name ?? '' : '';
    },
    /** Advances the show. Returns true while it runs (it needs every frame). */
    update(dt: number): boolean {
      if (!active) return false;
      time += dt;
      const fadeIn = Math.min(1, time / 2);
      const wind = 0.05; // km per second, eastward
      for (const c of clouds) {
        c.offset[0] += wind * dt;
        if (c.offset[0] > 17) scatter(c, false);
        c.sprite.position.set(centre.x + c.offset[0], centre.y + c.offset[1], centre.z + c.offset[2]);
        c.sprite.scale.set(c.size, c.size, 1);
        // Fade in and out at the edges of the patch of sky they drift through.
        const edge = Math.min(1, (17 - Math.abs(c.offset[0])) / 4);
        (c.sprite.material as SpriteMaterial).opacity = 0.9 * fadeIn * edge;
      }
      for (const p of [departing, cruising]) {
        p.t += dt;
        if (p.t > p.life) (p === departing ? takeOff : crossHigh)();
        p.body.position.copy(p.from).addScaledVector(p.dir, p.speed * p.t);
        p.body.position.y += p.climb * p.t;
        p.strobe.visible = (time * 1.1 + (p === departing ? 0.5 : 0)) % 1 < 0.1;
      }
      if (places.length) {
        const k = Math.floor(time / STEP) % places.length, t = time % STEP;
        current = k;
        const p = places[k];
        const height = p.peak ? 1.0 : 1.8;
        const rise = Math.min(1, t / 0.7), out = 1 - Math.max(0, (t - (STEP - 0.6)) / 0.6);
        beam.position.set(p.x, p.y, p.z);
        beam.scale.set(1, height * (1 - (1 - rise) ** 3), 1);
        beamMat.uniforms.uAlpha.value = 0.8 * out;
        const r = 0.25 + ((t * 0.8) % 1); // the ring keeps spreading from the place
        ring.position.set(p.x, p.y + 0.02, p.z);
        ring.scale.setScalar(r);
        ringMat.opacity = 0.6 * (1 - r / 1.25) * out;
        top.set(p.x, p.y + height, p.z);
        reveal = Math.min(1, Math.max(0, (t - 0.8) / 0.5)) * out; // the card comes in once the beam is up
      }
      return true;
    },
  };
}
