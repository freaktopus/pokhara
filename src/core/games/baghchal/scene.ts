import * as THREE from 'three';
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js';
import { random } from '../../audio';
import { carved, createStage, ease, type Stage } from '../stage';
import { GOATS, HAND, TO_WIN, has, trapped, type Move, type Position, type Side } from './rules';

// The board under the pipal tree: a slab of dark stone with its lines let in in brass, cast tigers, soapstone goats, and
// sunlight through the leaves. It only shows; game.ts decides.

export interface BoardScene {
  readonly stage: Stage;
  /** Puts every piece where the position has it, at once. `near` sits on the player's side. */
  set(at: Readonly<Position>, near: Side): void;
  /** Plays a move out; resolves when the piece is down. */
  move(m: Move, after: Readonly<Position>): Promise<void>;
  /** The board point under a canvas position, or -1. */
  point(x: number, y: number): number;
  /** Where a board point is on the canvas, in CSS pixels. */
  where(p: number): readonly [number, number];
  /** Lifts the piece on `p` (or none, -1) and lights the points it can go to. */
  pick(p: number, to: readonly number[]): void;
  /** The held piece follows the finger. */
  drag(x: number, y: number): void;
  /** The ring round a point, for a mouse or the keyboard; -1 hides it. */
  cursor(p: number): void;
  /** Embers under goats a tiger could take. */
  warn(points: readonly number[]): void;
  /** The old man's finger: points out a move. */
  show(m: Move | null): void;
  end(winner: Side | 'draw'): void;
  onLand(fn: (what: 'goat' | 'tiger' | 'take' | 'plate', x: number) => void): void;
  /** Runs after the window's shape changes, and once now. */
  onLayout(fn: () => void): void;
  frame(dt: number, now: number): void;
  dispose(): void;
}

interface Piece {
  mesh: THREE.Mesh;
  side: Side;
  p: number; // where it stands: a point, HAND, or -1 when taken
  yaw: number;
  lift: number;
  /** Set down hard, a piece rocks on its foot before it is still: how far, since when, and across which way. */
  rock: number;
  since: number;
  across: number;
}

const TOP = 0; // the board's face is y = 0
const GROUND = TOP - 0.42;
const SCALE = { goat: 1.02, tiger: 1.04 };
const PLATE = 0.86; // the brass plate's radius
const spot = (p: number, out = new THREE.Vector3()) => out.set((p % 5) - 2, TOP, Math.floor(p / 5) - 2);

export async function createBoardScene(host: HTMLElement): Promise<BoardScene> {
  const stage = createStage(host);
  const { scene, camera, soft } = stage;
  const rng = random(25);
  const calm = matchMedia('(prefers-reduced-motion: reduce)').matches;
  const [tigerShape, goatShape] = await Promise.all([stage.mesh('tiger'), stage.mesh('goat'), stage.light('shade', 0.42)]);

  // The slab, and the chautari's cut granite under it.
  const face = stage.surface('board');
  const side = stage.surface('slab', 1);
  side.map!.repeat.set(2, 0.2);
  side.color.set(0x8a8a88);
  const slab = new THREE.Mesh(bevelled(5.5, 0.42, 0.045), [side, face]);
  slab.position.y = GROUND;
  slab.castShadow = slab.receiveShadow = true;
  const paving = stage.surface('paving');
  paving.color.set(0xd8c4a6);
  Object.assign(paving, { vertexColors: true, transparent: true });
  const floor = new THREE.Mesh(melting(22, 17), paving);
  floor.position.set(0, GROUND, -1.4);
  floor.receiveShadow = true;
  floor.renderOrder = -1;
  scene.add(slab, floor);

  // Sun through the pipal: pools of light, crossed by the shadows of the tree's own leaves, swaying.
  const sun = new THREE.SpotLight(0xffd7a0, 4200, 0, 0.44, 0.3, 2);
  sun.position.set(-6.5, 14, 2.5);
  sun.target.position.set(0, 0, 0.3);
  if (!soft) {
    sun.map = canopy(rng);
    sun.castShadow = true;
    sun.shadow.mapSize.set(2048, 2048);
    sun.shadow.camera.near = 8;
    sun.shadow.camera.far = 24;
    sun.shadow.bias = -0.0004;
    sun.shadow.normalBias = 0.012;
    sun.shadow.radius = 2.5;
  }
  const fill = new THREE.DirectionalLight(0xbcd2e6, 0.3);
  fill.position.set(5, 6, -6);
  scene.add(sun, sun.target, fill);

  const brass = { color: 0xd89a45, metalness: 1, roughness: 0.27, clearcoat: 0.25, clearcoatRoughness: 0.4, envMapIntensity: 2.8 };
  const tigerSkin = carved(brass, 0x2a1408);
  const caughtSkin = carved({ ...brass, color: 0x7a5a3a, roughness: 0.6, clearcoat: 0, envMapIntensity: 0.8 }, 0x1a0e07);
  // Soapstone: no two goats were cut from the same piece.
  const goatSkins = [0xc7a57a, 0xb8946b, 0xd2b48b, 0xa98a68].map((color) =>
    carved({ color, metalness: 0, roughness: 0.4, clearcoat: 0.22, clearcoatRoughness: 0.45, sheen: 0.35, sheenColor: new THREE.Color(0xffd9a8), sheenRoughness: 0.5 }, 0x4e3620),
  );

  const pieces: Piece[] = [];
  const add = (which: Side) => {
    const mesh = new THREE.Mesh(which === 'tiger' ? tigerShape : goatShape, which === 'tiger' ? tigerSkin : goatSkins[(pieces.length * 7) % 4]);
    mesh.scale.setScalar(SCALE[which]);
    mesh.castShadow = true;
    mesh.receiveShadow = true;
    scene.add(mesh);
    pieces.push({ mesh, side: which, p: HAND, yaw: 0, lift: 0, rock: 0, since: 0, across: 0 });
  };
  for (let k = 0; k < 4; k++) add('tiger');
  for (let k = 0; k < GOATS; k++) add('goat');
  const goats = pieces.slice(4);

  // A brass plate for the goats the tigers take: five fill it, and that ends the game.
  const plate = new THREE.Mesh(thali(), new THREE.MeshPhysicalMaterial({ color: 0xc98f42, metalness: 1, roughness: 0.3, envMapIntensity: 2.4 }));
  plate.castShadow = plate.receiveShadow = true;
  scene.add(plate);

  const glow = new THREE.MeshStandardMaterial({ color: 0x3a2508, emissive: 0xffc061, emissiveIntensity: 1.5, transparent: true, opacity: 0.95, roughness: 0.5 });
  const marks = new THREE.InstancedMesh(new THREE.TorusGeometry(0.135, 0.02, 10, 40).rotateX(Math.PI / 2), glow, 25);
  marks.count = 0;
  marks.frustumCulled = false;
  const ring = new THREE.Mesh(new THREE.TorusGeometry(0.37, 0.018, 10, 64).rotateX(Math.PI / 2), new THREE.MeshStandardMaterial({ color: 0xf3d9a4, metalness: 0.6, roughness: 0.3, emissive: 0xc88a30, emissiveIntensity: 0.8 }));
  ring.visible = false;
  const ember = new THREE.MeshStandardMaterial({ color: 0x2a0a04, emissive: 0xff5a2a, emissiveIntensity: 1.5, transparent: true, opacity: 0.95 });
  const embers = new THREE.InstancedMesh(new THREE.TorusGeometry(0.31, 0.024, 10, 48).rotateX(Math.PI / 2), ember, 25);
  embers.count = 0;
  embers.frustumCulled = false;
  const trail = new THREE.Mesh(new THREE.BufferGeometry(), glow.clone());
  trail.visible = false;
  const puffs = Array.from({ length: 3 }, () => puff());
  scene.add(marks, embers, ring, trail, ...puffs);
  const tea = glassOfTea();
  scene.add(tea);
  const falling = litter(stage, rng);

  // Where things stand round the board: the herd beside it in a wide window, in front of it in a tall one.
  let wide = true;
  const plateAt = new THREE.Vector3();
  const handSpot = (i: number, out = new THREE.Vector3()) =>
    wide ? out.set(4.5 - (i % 3) * 0.56, GROUND, -3.25 + Math.floor(i / 3) * 0.6) : out.set(((i % 10) - 4.5) * 0.57, GROUND, 3.35 + Math.floor(i / 10) * 0.62);
  const plateSpot = (i: number, out = new THREE.Vector3()) => out.set(plateAt.x + Math.sin(i * 1.2566) * 0.47, GROUND + 0.05, plateAt.z - Math.cos(i * 1.2566) * 0.47);
  let near: Side = 'goat';
  const face0 = () => (near === 'goat' ? Math.PI / 2 : -Math.PI / 2); // from the goats' side towards the board

  // Small animations: each runs `fn(0…1)` over `dur` seconds.
  const running = new Set<{ t: number; dur: number; fn: (k: number) => void; done: () => void }>();
  const run = (dur: number, fn: (k: number) => void) => new Promise<void>((done) => running.add({ t: 0, dur: calm ? Math.min(dur, 0.12) : dur, fn, done }));
  let landed: (what: 'goat' | 'tiger' | 'take' | 'plate', x: number) => void = () => {};
  let held: Piece | null = null, dragging = false, shake = 0;
  const dragAt = new THREE.Vector3();
  const pieceAt = (p: number) => pieces.find((x) => x.p === p);
  const taken = () => goats.filter((g) => g.p === -1).length;

  /** Set down with its weight: it rocks, and dust jumps from under it. */
  function settle(piece: Piece, hard: number, across: number): void {
    piece.rock = calm ? 0 : hard;
    piece.since = 0;
    piece.across = across;
    const dust = puffs.find((d) => !d.visible);
    if (!dust || calm || soft) return;
    dust.visible = true;
    dust.position.set(piece.mesh.position.x, piece.mesh.position.y + 0.012, piece.mesh.position.z);
    void run(0.55, (k) => {
      dust.scale.setScalar(0.62 + (0.35 + hard * 4) * (1 - (1 - k) ** 3));
      dust.material.opacity = Math.min(0.5, hard * 5) * (1 - k) ** 2;
    }).then(() => (dust.visible = false));
  }
  /** An arc from where the piece is to `to`, turning to face `yaw`. */
  function hop(piece: Piece, to: THREE.Vector3, high: number, dur: number, yaw = piece.yaw): Promise<void> {
    const from = piece.mesh.position.clone(), y0 = piece.yaw;
    let turn = (yaw - y0) % (2 * Math.PI);
    if (turn > Math.PI) turn -= 2 * Math.PI;
    if (turn < -Math.PI) turn += 2 * Math.PI;
    piece.yaw = yaw;
    piece.lift = piece.rock = 0;
    return run(dur, (k) => {
      // Up quickly, then it falls as things fall.
      const s = k * k * (3 - 2 * k), up = 1 - (2 * k ** 0.86 - 1) ** 2;
      piece.mesh.position.lerpVectors(from, to, s);
      piece.mesh.position.y += high * up;
      piece.mesh.rotation.set(0, y0 + turn * Math.min(1, s * 1.3), high > 0.3 ? 0.36 * Math.cos(Math.PI * k) * Math.sin(Math.PI * k) * 2 : 0);
    });
  }
  function dress(at: Readonly<Position>): void {
    for (const t of pieces.slice(0, 4)) t.mesh.material = trapped(at, t.p) ? caughtSkin : tigerSkin;
  }

  const ray = new THREE.Raycaster(), eye = new THREE.Vector2(), hit = new THREE.Vector3(), plane = new THREE.Plane(new THREE.Vector3(0, 1, 0), 0);
  const aim = (x: number, y: number) => ray.setFromCamera(eye.set((x / stage.width) * 2 - 1, 1 - (y / stage.height) * 2), camera);

  // The board fills the picture, whatever the window's shape, and leaves the words their place: the left foot of a wide
  // window, the foot of a tall one.
  const m4 = new THREE.Matrix4(), v = new THREE.Vector3(), look = new THREE.Vector3(), home = new THREE.Vector3(), off = new THREE.Vector3();
  let position: Readonly<Position> | null = null;
  const layouts: (() => void)[] = [];
  stage.onSize((w, h) => {
    const was = wide;
    wide = w / h >= 1.45;
    camera.fov = 26;
    const tan = Math.tan((camera.fov * Math.PI) / 360), pitch = wide ? 0.9 : 1.02, sin = Math.sin(pitch), cos = Math.cos(pitch);
    const foot = wide ? 0.04 : Math.min(0.42, 178 / h), top = wide ? 0.05 : Math.min(0.16, 58 / h);
    const back = wide ? -2.2 : -4.2, front = wide ? 2.8 : 4.2, tallAt = wide ? 1.0 : 0.2;
    let dist = 10, z = 0;
    for (; dist < 60; dist += 0.2) {
      // The front edge just above the words; then does the back fit, and the width?
      const low = (1 - 2 * foot) * tan;
      z = (front * (sin + low * cos) + 0.42 * (cos - low * sin) - low * dist) / (sin + low * cos);
      const up = tallAt * cos - (back - z) * sin, deep = dist - tallAt * sin - (back - z) * cos;
      const nearest = dist + 0.42 * sin - (front - z) * cos;
      if (up / deep <= (1 - 2 * top) * tan && (wide ? 4.55 : 2.98) <= nearest * tan * (w / h)) break;
    }
    look.set(wide ? 0.3 : 0, 0, z);
    home.set(look.x, sin * dist, z + cos * dist);
    camera.position.copy(home);
    camera.lookAt(look);
    plateAt.set(wide ? -4.0 : 1.75, GROUND, wide ? -2.35 : -3.95);
    plate.position.copy(plateAt);
    floor.position.z = wide ? -1.4 : 0.6;
    tea.position.set(wide ? -3.55 : -1.9, GROUND, wide ? -3.75 : -3.75);
    camera.updateMatrixWorld();
    if (was !== wide && position) place(position);
    for (const fn of layouts) fn();
  });

  /** Every piece to where the position has it. */
  function place(at: Readonly<Position>): void {
    let t = 0, g = 0;
    const put = (piece: Piece, to: THREE.Vector3, p: number, yaw: number) => {
      Object.assign(piece, { p, yaw, lift: 0, rock: 0 });
      piece.mesh.position.copy(to);
      piece.mesh.rotation.set(0, yaw, 0);
    };
    for (let p = 0; p < 25; p++) {
      if (has(at.tigers, p)) {
        spot(p, v);
        put(pieces[t++], v, p, Math.atan2(v.z, -v.x));
      } else if (has(at.goats, p)) put(goats[g++], spot(p, v), p, face0() + (rng() - 0.5) * 0.9);
    }
    for (let i = 0; i < at.taken; i++) put(goats[g++], plateSpot(i, v), -1, rng() * 6.28);
    for (let i = 0; i < at.hand; i++) {
      handSpot(i, v);
      v.x += (rng() - 0.5) * 0.09;
      v.z += (rng() - 0.5) * 0.09;
      put(goats[g++], v, HAND, (wide ? Math.PI : face0()) + (rng() - 0.5) * 0.8);
    }
    dress(at);
  }

  await stage.ready();
  let arrive = calm || soft ? 1 : 0;
  return {
    stage,
    set(at, nearSide) {
      near = nearSide;
      position = at;
      running.clear();
      held = null;
      marks.count = embers.count = 0;
      trail.visible = false;
      for (const d of puffs) d.visible = false;
      place(at);
    },
    async move(m, after) {
      marks.count = embers.count = 0;
      trail.visible = false;
      held = null;
      dragging = false;
      position = after;
      const to = spot(m.to);
      if (m.from === HAND) {
        // The next goat from the end of the rows.
        const piece = goats.filter((g) => g.p === HAND).pop()!;
        piece.p = m.to;
        const far = piece.mesh.position.distanceTo(to);
        await hop(piece, to, 0.75 + far * 0.05, 0.34 + far * 0.022, face0() + (rng() - 0.5) * 0.9);
        settle(piece, 0.07, rng() * 6.28);
        landed('goat', to.x);
      } else {
        const piece = pieceAt(m.from)!;
        const from = spot(m.from), yaw = Math.atan2(-(to.z - from.z), to.x - from.x);
        piece.p = m.to;
        if (m.over < 0) {
          await hop(piece, to, piece.side === 'tiger' ? 0.26 : 0.2, 0.32, yaw);
          settle(piece, piece.side === 'tiger' ? 0.05 : 0.06, yaw);
          landed(piece.side, to.x);
        } else {
          const prey = pieceAt(m.over)!, slot = taken();
          prey.p = -1;
          // He turns and gathers himself, then goes over in one bound.
          const y0 = piece.yaw;
          let turn = (yaw - y0) % (2 * Math.PI);
          turn += turn > Math.PI ? -2 * Math.PI : turn < -Math.PI ? 2 * Math.PI : 0;
          await run(0.17, (k) => {
            piece.mesh.rotation.set(0, y0 + turn * k, 0.12 * Math.sin((k * Math.PI) / 2));
            piece.mesh.scale.set(SCALE.tiger * (1 + 0.04 * k), SCALE.tiger * (1 - 0.09 * k), SCALE.tiger * (1 + 0.04 * k));
          });
          piece.yaw = yaw;
          piece.mesh.scale.setScalar(SCALE.tiger);
          await hop(piece, to, 1.2, 0.42, yaw);
          settle(piece, 0.1, yaw);
          landed('take', to.x);
          shake = calm ? 0 : 1;
          for (const x of pieces) if (x !== piece && x.p >= 0 && x.p < HAND) (x.rock = calm ? 0 : 0.05 / Math.max(1, x.mesh.position.distanceTo(to))), (x.since = 0);
          const start = prey.mesh.position.clone(), end = plateSpot(slot), spin = (rng() < 0.5 ? -1 : 1) * Math.PI * 2;
          void run(0.72, (k) => {
            const s = k * k * (3 - 2 * k);
            prey.rock = 0;
            prey.mesh.position.lerpVectors(start, end, s);
            prey.mesh.position.y += 1.5 * 4 * k * (1 - k);
            prey.mesh.rotation.set(spin * s, prey.yaw, Math.sin(Math.PI * k) * 0.8);
          }).then(() => {
            prey.mesh.rotation.set(0, prey.yaw, 0);
            settle(prey, 0.09, prey.yaw);
            landed('plate', end.x);
          });
        }
      }
      dress(after);
    },
    point(x, y) {
      aim(x, y);
      // A piece is taller than its point: whichever stands in the way of the ray is meant.
      let best = -1, reach = 0.3;
      for (const { p } of pieces) {
        if (p < 0 || p >= HAND) continue;
        for (const h of [0.15, 0.4, 0.6]) {
          const d = ray.ray.distanceToPoint(v.set(spot(p, hit).x, h, hit.z));
          if (d < reach) (best = p), (reach = d);
        }
      }
      if (best >= 0) return best;
      if (!ray.ray.intersectPlane(plane, hit)) return -1;
      const i = Math.round(hit.x) + 2, j = Math.round(hit.z) + 2;
      return i < 0 || j < 0 || i > 4 || j > 4 || Math.hypot(hit.x - (i - 2), hit.z - (j - 2)) > 0.48 ? -1 : j * 5 + i;
    },
    where(p) {
      spot(p, v).setY(0.12).project(camera);
      return [((v.x + 1) / 2) * stage.width, ((1 - v.y) / 2) * stage.height];
    },
    pick(p, to) {
      held = p < 0 ? null : (pieceAt(p) ?? null);
      dragging = false;
      marks.count = to.length;
      to.forEach((t, i) => marks.setMatrixAt(i, m4.setPosition(spot(t, v).setY(0.035))));
      marks.instanceMatrix.needsUpdate = true;
    },
    drag(x, y) {
      aim(x, y);
      if (held && ray.ray.intersectPlane(plane, hit)) {
        dragging = true;
        dragAt.set(Math.max(-2.6, Math.min(2.6, hit.x)), 0, Math.max(-2.6, Math.min(2.6, hit.z)));
      }
    },
    cursor(p) {
      ring.visible = p >= 0;
      if (p >= 0) spot(p, ring.position).setY(0.03);
    },
    warn(points) {
      embers.count = points.length;
      points.forEach((p, i) => embers.setMatrixAt(i, m4.setPosition(spot(p, v).setY(0.02))));
      embers.instanceMatrix.needsUpdate = true;
    },
    show(m) {
      trail.visible = !!m;
      marks.count = m ? 1 : 0;
      if (!m) return;
      marks.setMatrixAt(0, m4.setPosition(spot(m.to, v).setY(0.035)));
      marks.instanceMatrix.needsUpdate = true;
      const next = goats.filter((g) => g.p === HAND).pop();
      const a = m.from === HAND && next ? next.mesh.position.clone() : spot(m.from), b = spot(m.to);
      const mid = a.clone().lerp(b, 0.5).setY(m.from === HAND ? 1.7 : 1.05);
      trail.geometry.dispose();
      trail.geometry = new THREE.TubeGeometry(new THREE.QuadraticBezierCurve3(a.setY(a.y + 0.85), mid, b.setY(0.06)), 40, 0.024, 8);
    },
    end(winner) {
      const live = pieces.filter((x) => x.p >= 0 && x.p < HAND);
      if (winner === 'draw') return;
      live.filter((x) => x.side === winner).forEach((x, i) => void run(0.09 * i + 0.01, () => {}).then(() => hop(x, x.mesh.position.clone(), 0.5, 0.42, x.yaw + Math.PI * 2)).then(() => (settle(x, 0.06, rng() * 6), landed(x.side, x.mesh.position.x))));
      if (winner === 'goat') {
        for (const x of live.filter((x) => x.side === 'tiger')) void run(0.9, (k) => (x.mesh.rotation.z = -0.13 * k * k));
      }
    },
    onLand(fn) {
      landed = fn;
    },
    onLayout(fn) {
      layouts.push(fn);
      fn();
    },
    frame(dt, now) {
      for (const a of running) {
        a.t += dt;
        a.fn(Math.min(1, a.t / a.dur));
        if (a.t >= a.dur) {
          running.delete(a);
          a.done();
        }
      }
      for (const x of pieces) {
        const at = x.mesh.position;
        if (x.rock) {
          x.since += dt;
          const a = x.rock * Math.exp(-8 * x.since) * Math.cos(x.since * 38);
          x.mesh.rotation.set(Math.sin(x.across) * a, x.yaw, Math.cos(x.across) * a);
          if (x.since > 0.6) x.mesh.rotation.set(0, x.yaw, (x.rock = 0));
        }
        if (x.p < 0 || x.p >= HAND) continue;
        const up = x === held ? 0.3 : 0;
        if (!up && x.lift < 0.001) continue;
        x.lift = ease(x.lift, up, up ? 16 : 24, dt);
        spot(x.p, v);
        if (x === held && dragging) v.copy(dragAt);
        at.set(ease(at.x, v.x, 26, dt), x.lift + (x === held ? 0.015 * Math.sin(now * 3) : 0), ease(at.z, v.z, 26, dt));
        if (x !== held && x.lift < 0.004) at.y = x.lift = 0;
      }
      glow.emissiveIntensity = 1.6 + 0.5 * Math.sin(now * 3.2);
      ember.emissiveIntensity = 1.4 + 0.5 * Math.sin(now * 4.1);
      // A breeze in the tree: the light swings a little, the pieces' own shadows stay put.
      if (!calm && !soft) sun.target.position.set(Math.sin(now * 0.31) * 0.2 + Math.sin(now * 0.83) * 0.07, 0, 0.3 + Math.cos(now * 0.27) * 0.15);
      if (!calm) falling(dt, now);
      if (arrive < 1 || shake > 0.01) {
        arrive = Math.min(1, arrive + dt / 1.5);
        shake = ease(shake, 0, 9, dt);
        const a = (1 - arrive) ** 3;
        // You sit down: from standing by the tree to over the board.
        camera.position.set(home.x + a * 1.6 + Math.sin(now * 71) * 0.045 * shake, home.y - a * 3.4 - 0.1 * shake, home.z + a * 5 + Math.cos(now * 57) * 0.03 * shake);
        camera.lookAt(off.set(look.x, look.y + a * 0.6, look.z - a * 1.4));
      }
      stage.render(dt);
    },
    dispose() {
      running.clear();
      trail.geometry.dispose();
      stage.dispose();
      for (const m of [tigerSkin, caughtSkin, ...goatSkins]) m.dispose();
    },
  };
}

/** A square block with softened top edges; material 0 is its sides, 1 its face, whose texture spans it once. */
function bevelled(size: number, high: number, bevel: number): THREE.BufferGeometry {
  const s = size / 2, i = s - bevel, rings: [number, number][] = [[s, 0], [s, high - bevel], [s - bevel * 0.29, high - bevel * 0.29], [i, high]];
  const pos: number[] = [], uv: number[] = [], index: number[] = [];
  const corner = (r: number, k: number): [number, number] => [[-r, r], [r, r], [r, -r], [-r, -r]][k] as [number, number];
  for (let e = 0; e < 4; e++) {
    for (let r = 0; r < rings.length; r++) {
      for (const k of [e, (e + 1) % 4]) {
        const [x, z] = corner(rings[r][0], k);
        pos.push(x, rings[r][1], z);
        uv.push(k === e ? 0 : 1, rings[r][1] / high);
      }
      if (r) {
        const a = pos.length / 3 - 4;
        index.push(a, a + 1, a + 2, a + 1, a + 3, a + 2);
      }
    }
  }
  const edge = index.length, top = pos.length / 3;
  for (let k = 0; k < 4; k++) {
    const [x, z] = corner(i, k);
    pos.push(x, high, z);
    uv.push(x / size + 0.5, 0.5 - z / size);
  }
  index.push(top, top + 1, top + 2, top, top + 2, top + 3);
  const g = new THREE.BufferGeometry();
  g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3));
  g.setAttribute('uv', new THREE.Float32BufferAttribute(uv, 2));
  g.setIndex(index);
  g.computeVertexNormals();
  g.addGroup(0, edge, 0);
  g.addGroup(edge, 6, 1);
  return g;
}

/** The chautari's stone round the board, melting away at its edges into the resting city. */
function melting(w: number, d: number): THREE.BufferGeometry {
  const g = new THREE.PlaneGeometry(w, d, 22, 17).rotateX(-Math.PI / 2), p = g.attributes.position, c = new Float32Array(p.count * 4).fill(1);
  for (let i = 0; i < p.count; i++) c[i * 4 + 3] = THREE.MathUtils.smoothstep(Math.min(w / 2 - Math.abs(p.getX(i)), d / 2 - Math.abs(p.getZ(i))), 0, 2.6);
  g.setAttribute('color', new THREE.BufferAttribute(c, 4));
  return g;
}

const lathe = (pts: [number, number][], n = 48) => new THREE.LatheGeometry(pts.map(([x, y]) => new THREE.Vector2(x, y)), n);

/** The plate: spun brass, its rings left by the lathe. */
function thali(): THREE.BufferGeometry {
  const pts: [number, number][] = [];
  for (let k = 0; k <= 60; k++) {
    const r = (k / 60) * 0.74;
    pts.push([r, 0.035 + 0.012 * (r / 0.74) ** 2 + 0.0022 * Math.sin(r * 118)]);
  }
  for (const [r, y] of [[0.78, 0.062], [0.82, 0.1], [0.845, 0.13], [PLATE, 0.138], [PLATE, 0.128], [0.84, 0.1], [0.8, 0.04], [0.74, 0], [0, 0]] as [number, number][]) pts.push([r, y]);
  return lathe(pts.reverse(), 96); // from the foot out and up, so its faces look outwards
}

/** Dust jumping from under a piece: a soft ring lying on the stone. */
function puff(): THREE.Mesh<THREE.PlaneGeometry, THREE.MeshBasicMaterial> {
  const n = 128, c = document.createElement('canvas');
  c.width = c.height = n;
  const g = c.getContext('2d')!, shade = g.createRadialGradient(n / 2, n / 2, n * 0.2, n / 2, n / 2, n * 0.5);
  shade.addColorStop(0, 'rgba(214,196,168,0)');
  shade.addColorStop(0.45, 'rgba(214,196,168,.8)');
  shade.addColorStop(1, 'rgba(214,196,168,0)');
  g.fillStyle = shade;
  g.fillRect(0, 0, n, n);
  const m = new THREE.Mesh(new THREE.PlaneGeometry(1, 1).rotateX(-Math.PI / 2), new THREE.MeshBasicMaterial({ map: new THREE.CanvasTexture(c), transparent: true, depthWrite: false }));
  m.visible = false;
  return m;
}

/** A pipal leaf's outline: a broad heart drawn out into a long tip for the rain, `s` long, its stalk at the origin. */
function leafPath(c: { moveTo(x: number, y: number): void; bezierCurveTo(a: number, b: number, c: number, d: number, e: number, f: number): void }, s: number): void {
  c.moveTo(0, 0);
  c.bezierCurveTo(0.1 * s, -0.08 * s, 0.37 * s, -0.06 * s, 0.39 * s, 0.19 * s);
  c.bezierCurveTo(0.4 * s, 0.4 * s, 0.13 * s, 0.52 * s, 0.05 * s, 0.68 * s);
  c.bezierCurveTo(0.03 * s, 0.77 * s, 0.018 * s, 0.9 * s, 0, 1.08 * s);
  c.bezierCurveTo(-0.018 * s, 0.9 * s, -0.03 * s, 0.77 * s, -0.05 * s, 0.68 * s);
  c.bezierCurveTo(-0.13 * s, 0.52 * s, -0.4 * s, 0.4 * s, -0.39 * s, 0.19 * s);
  c.bezierCurveTo(-0.37 * s, -0.06 * s, -0.1 * s, -0.08 * s, 0, 0);
}

/** What the sun shines through: gaps in the crown, each throwing a round spot, and leaves hanging across them. */
function canopy(rng: () => number): THREE.Texture {
  const n = 1024, c = document.createElement('canvas');
  c.width = c.height = n;
  const g = c.getContext('2d')!;
  g.fillStyle = 'rgb(44, 50, 40)';
  g.fillRect(0, 0, n, n);
  g.globalCompositeOperation = 'lighter';
  const gap = (x: number, y: number, r: number, bright: number) => {
    const s = g.createRadialGradient(x, y, r * 0.55, x, y, r);
    s.addColorStop(0, `rgba(255, 246, 226, ${bright})`);
    s.addColorStop(1, 'rgba(255, 246, 226, 0)');
    g.fillStyle = s;
    g.fillRect(x - r, y - r, r * 2, r * 2);
  };
  for (let i = 0; i < 9; i++) gap(n * (0.5 + (rng() - 0.5) * 0.24), n * (0.5 + (rng() - 0.5) * 0.24), 90 + rng() * 90, 0.55);
  for (let i = 0; i < 130; i++) {
    const a = rng() * Math.PI * 2, r = (0.12 + 0.4 * Math.sqrt(rng())) * n;
    gap(n / 2 + Math.cos(a) * r, n / 2 + Math.sin(a) * r, 12 + rng() ** 2 * 62, 0.35 + rng() * 0.6);
  }
  g.globalCompositeOperation = 'source-over';
  for (const [count, size, blur, dark] of [[13, 190, 12, 0.7], [17, 120, 6, 0.75], [9, 85, 2.5, 0.8]]) {
    g.filter = `blur(${blur}px)`; // Safari ignores this: its shadows are only crisper
    g.fillStyle = `rgba(40, 46, 34, ${dark})`;
    for (let i = 0; i < count; i++) {
      // Mostly towards the edges, so the middle of the board keeps the sun.
      const a = rng() * Math.PI * 2, r = (0.17 + 0.33 * Math.sqrt(rng())) * n;
      g.save();
      g.translate(n / 2 + Math.cos(a) * r, n / 2 + Math.sin(a) * r);
      for (let k = 0; k < 3; k++) {
        g.save();
        g.rotate(a + (k - 1) * 1.1 + rng() * 0.6);
        g.beginPath();
        leafPath(g, size * (0.7 + rng() * 0.5));
        g.fill();
        g.restore();
      }
      g.restore();
    }
  }
  const t = new THREE.CanvasTexture(c);
  t.colorSpace = THREE.SRGBColorSpace;
  return t;
}

/** Leaves the tree has dropped, and one that falls now and then: returns what moves it. */
function litter(stage: Stage, rng: () => number): (dt: number, now: number) => void {
  const n = 256, c = document.createElement('canvas');
  c.width = c.height = n;
  const g = c.getContext('2d')!;
  g.fillStyle = '#e9e2d2';
  g.fillRect(0, 0, n, n);
  for (let k = 0; k < 260; k++) {
    g.fillStyle = `rgba(${70 + rng() * 60}, ${50 + rng() * 30}, 20, ${rng() * 0.16})`;
    g.beginPath();
    g.arc(rng() * n, rng() * n, 1 + rng() ** 3 * 16, 0, 7);
    g.fill();
  }
  g.strokeStyle = 'rgba(255, 246, 214, 0.75)';
  g.lineCap = 'round';
  g.lineWidth = 3;
  g.beginPath();
  g.moveTo(n / 2, 0);
  g.lineTo(n / 2, n);
  g.stroke();
  g.lineWidth = 1.2;
  for (let k = 0; k < 9; k++) {
    for (const s of [-1, 1]) {
      g.beginPath();
      g.moveTo(n / 2, n * (0.02 + k * 0.08));
      g.quadraticCurveTo(n / 2 + s * n * 0.2, n * (0.05 + k * 0.09), n / 2 + s * n * 0.42, n * (0.15 + k * 0.095));
      g.stroke();
    }
  }
  const veins = new THREE.CanvasTexture(c);
  veins.colorSpace = THREE.SRGBColorSpace;
  veins.flipY = false;
  const outline = new THREE.Shape();
  leafPath(outline, 1);
  // Round a grid cut to the outline, so that the blade can curl.
  const flat = new THREE.ShapeGeometry(outline, 16);
  const blade = (color: number, curl: number, roll: number) => {
    const leaf = flat.clone(), p = leaf.attributes.position, uv = leaf.attributes.uv, tint = new THREE.Color(color), col = new Float32Array(p.count * 3);
    for (let i = 0; i < p.count; i++) {
      const x = p.getX(i), y = p.getY(i);
      uv.setXY(i, x + 0.5, y / 1.08);
      p.setZ(i, curl * (x * x * 1.5 + (y - 0.35) ** 2 * 0.5) + roll * x * y);
      const edge = 0.72 + 0.28 * (1 - Math.min(1, Math.abs(x) / 0.4));
      col.set([tint.r * edge, tint.g * edge, tint.b * edge], i * 3);
    }
    leaf.setAttribute('color', new THREE.BufferAttribute(col, 3));
    const stalk = new THREE.CylinderGeometry(0.009, 0.013, 0.34, 5).translate(0, -0.17, 0.03), s = new Float32Array(stalk.attributes.position.count * 3);
    for (let i = 0; i < s.length; i += 3) s.set([tint.r * 0.7, tint.g * 0.6, tint.b * 0.5], i);
    stalk.setAttribute('color', new THREE.BufferAttribute(s, 3));
    const whole = mergeGeometries([leaf, stalk])!;
    whole.computeVertexNormals();
    leaf.dispose();
    stalk.dispose();
    return whole.rotateX(-Math.PI / 2);
  };
  const dry = [0x7a4c26, 0x9a6c34, 0x5d6428, 0x8a5a2c, 0xa98440, 0x6a4424, 0x707634];
  const skin = new THREE.MeshStandardMaterial({ map: veins, vertexColors: true, roughness: 0.66, side: THREE.DoubleSide });
  // [x, z, turn, size]: off the board, thicker towards the tree.
  const lie: [number, number, number, number][] = [[-3.35, 0.55, 5.4, 0.62], [3.25, 1.55, 2.7, 0.58], [4.35, 2.2, 0.6, 0.5], [-5.5, -0.8, 3.6, 0.64], [5.9, 0.4, 1.9, 0.62], [-2.9, -4.4, 0.9, 0.6], [0.6, -4.2, 2.3, 0.66], [2.4, -5.1, 4.4, 0.6], [-6.4, -3.6, 1.4, 0.6], [6.6, -3.2, 5.0, 0.64], [-0.9, 5.0, 3.9, 0.55]];
  const still = new THREE.Mesh(
    mergeGeometries(lie.map(([x, z, turn, size], i) => blade(dry[i % dry.length], 0.18 + rng() * 0.35, (rng() - 0.5) * 0.4).scale(size, size, size).rotateY(turn).translate(x, GROUND + 0.012, z)))!,
    skin,
  );
  still.castShadow = still.receiveShadow = true;
  const one = new THREE.Mesh(blade(0x9c7a34, 0.4, 0.25).scale(0.62, 0.62, 0.62), skin);
  one.castShadow = true;
  one.visible = false;
  stage.scene.add(still, one);
  flat.dispose();
  let next = 9, t = 0, x = 0, z = 0;
  return (dt, now) => {
    if ((next -= dt) > 0) return;
    if (t === 0) {
      const side = Math.sin(now * 12.9) > 0 ? 1 : -1;
      x = side * (3.5 + Math.abs(Math.sin(now * 7.7)) * 1.4);
      z = -2.2 + 4 * Math.abs(Math.cos(now * 3.3));
      one.visible = true;
    }
    t += dt;
    // Side to side on the air, slower than it seems it should, then still.
    const high = Math.max(0, 7 - t * 1.15), swing = Math.min(1, high / 1.5), a = t * 2.1;
    one.position.set(x + Math.sin(a) * 0.9 * swing, GROUND + 0.02 + high + Math.abs(Math.cos(a)) * 0.16 * swing, z + Math.sin(a * 0.6) * 0.5 * swing);
    one.rotation.set(Math.cos(a) * 0.55 * swing, t * 0.9 * (high ? 1 : 0) || one.rotation.y, Math.sin(a) * 0.7 * swing);
    if (!high) (next = 28 + 20 * Math.abs(Math.sin(now))), (t = 0);
  };
}

/** The old man's milk tea, in a ribbed glass. */
function glassOfTea(): THREE.Group {
  const glass = new THREE.Mesh(
    lathe([[0, 0.03], [0.17, 0.03], [0.185, 0.1], [0.235, 0.56], [0.25, 0.6], [0.24, 0.6], [0.215, 0.5], [0.17, 0.09], [0, 0.08]]),
    new THREE.MeshPhysicalMaterial({ color: 0xffffff, roughness: 0.04, transparent: true, opacity: 0.28, envMapIntensity: 2.4, clearcoat: 1, side: THREE.DoubleSide, depthWrite: false }),
  );
  const tea = new THREE.Mesh(lathe([[0, 0.085], [0.168, 0.092], [0.207, 0.45], [0.2, 0.455], [0, 0.45]]), new THREE.MeshPhysicalMaterial({ color: 0xa8683a, roughness: 0.25, clearcoat: 0.6 }));
  tea.castShadow = true;
  return new THREE.Group().add(tea, glass);
}
