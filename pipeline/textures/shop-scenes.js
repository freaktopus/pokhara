// The insides of Lakeside's shops, for build-shops.ts, which runs this in Chrome: goods from Poly Haven models (CC0) and
// from shapes made here (jackets, shawls, packets, books; every label is invented). A shop has three pictures, each a
// wall seen straight on: its back wall, a side wall, and what stands and hangs just inside the opening. A wall lies in
// x (0 to its width) and y (0 the floor), its goods toward +z.
import * as THREE from 'three';

const { PI, sin, cos, abs, sqrt, min, max, floor, sign } = Math;
const H = 2.4;

let seed = 1;
const rnd = () => (seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) / 2 ** 32;
const between = (a, b) => a + (b - a) * rnd();
const pick = (list) => list[floor(rnd() * list.length)];

const BRIGHT = ['#c02a2c', '#e0ad1f', '#2b659c', '#2c7a49', '#d0632b', '#5e3473', '#ece6d6', '#c0527a', '#3b93a1', '#8f2028'];
const DOWN = ['#d3202b', '#1f5fae', '#f08a1c', '#23262c', '#2f8f4e', '#e8c21c', '#7b2d8b', '#14a0b5', '#d94f7f', '#3c4a5e', '#b8d432'];
const WOOL = ['#a3182c', '#1d4f73', '#c98a1b', '#6a2348', '#2f6b52', '#d9c9a8', '#c2502f', '#5b6ea8', '#d77f8f', '#3a2f4f', '#e3dccb', '#8c1d3f'];

const paint = (color, roughness = 0.8, map = null, metalness = 0) => new THREE.MeshStandardMaterial({ color, roughness, map, metalness, side: THREE.DoubleSide });
function put(g, geometry, material, x = 0, y = 0, z = 0, rx = 0, ry = 0, rz = 0) {
  const m = new THREE.Mesh(geometry, material);
  m.position.set(x, y, z);
  m.rotation.set(rx, ry, rz);
  g.add(m);
  return m;
}
const box = (g, w, h, d, material, x, y, z, ...turn) => put(g, new THREE.BoxGeometry(w, h, d), material, x, y, z, ...turn);
const can = (g, r, h, material, x, y, z, top = r) => put(g, new THREE.CylinderGeometry(top, r, h, 24), material, x, y + h / 2, z);
function canvas(w, h, draw) {
  const c = document.createElement('canvas');
  [c.width, c.height] = [w, h];
  draw(c.getContext('2d'), w, h);
  const t = new THREE.CanvasTexture(c);
  t.colorSpace = THREE.SRGBColorSpace;
  t.anisotropy = 8;
  return t;
}
/** A closed skin round an axis: `f(v, a)` gives the point `v` of the way along it, at angle `a`. */
function loft(rows, round, f) {
  const [pos, idx] = [[], []];
  for (let j = 0; j <= rows; j++) for (let i = 0; i <= round; i++) pos.push(...f(j / rows, (i / round) * 2 * PI - PI / 2));
  for (let j = 0; j < rows; j++)
    for (let i = 0; i < round; i++) {
      const a = j * (round + 1) + i;
      idx.push(a, a + 1, a + round + 1, a + 1, a + round + 2, a + round + 1);
    }
  const g = new THREE.BufferGeometry();
  g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3));
  g.setIndex(idx);
  g.computeVertexNormals();
  return g;
}
/** The value at `v` on the line through `points` ([at, value], rising). */
const along = (v, points) => {
  const k = max(1, points.findIndex(([at]) => at >= v));
  const [[a, p], [b, q]] = [points[k - 1], points[k]];
  return p + (q - p) * min(1, max(0, (v - a) / (b - a)));
};
const square = (v, p) => sign(v) * abs(v) ** p;

/** A printed packet or carton: a loud ground, a second colour, and lines too small to read. */
const label = (base = pick(BRIGHT)) =>
  canvas(64, 80, (k, w, h) => {
    const other = pick(BRIGHT.filter((c) => c !== base));
    k.fillStyle = base;
    k.fillRect(0, 0, w, h);
    k.fillStyle = other;
    k.beginPath();
    const s = rnd();
    if (s < 0.45) k.ellipse(w / 2, h * 0.36, w * 0.42, h * 0.17, -0.2, 0, 7);
    else if (s < 0.75) [[0, between(0.3, 0.6)], [1, between(0.15, 0.4)], [1, 0.7], [0, 0.85]].forEach(([x, y]) => k.lineTo(x * w, y * h));
    else k.rect(0, h * 0.24, w, h * 0.24);
    k.fill();
    k.fillStyle = other === '#f4f0e4' || other === '#f2b705' ? '#222' : '#fff';
    for (let j = 0; j < 2; j++) k.fillRect(w * 0.2, h * (0.3 + j * 0.08), w * between(0.35, 0.6), h * 0.045);
    k.fillStyle = 'rgba(255,255,255,0.75)';
    for (let j = 0; j < 3; j++) k.fillRect(w * 0.12, h * (0.74 + j * 0.06), w * between(0.3, 0.7), 2);
  });
/** Cloth: a ground, borders at both ends and small motifs, or the zigzag of Dhaka weave. */
const cloth = (base, dhaka = false) =>
  canvas(128, 256, (k, w, h) => {
    k.fillStyle = dhaka ? '#f0e8dc' : base;
    k.fillRect(0, 0, w, h);
    const second = pick(WOOL.filter((c) => c !== base));
    if (dhaka) {
      for (let y = 0; y < h; y += 16)
        for (let x = 0; x < w; x += 16) {
          k.fillStyle = pick(['#b3141f', '#1a1a1a', '#e2701c', '#b3141f', '#f0e8dc', '#1d5c3a']);
          k.beginPath();
          [[8, 0], [16, 8], [8, 16], [0, 8]].forEach(([a, b]) => k.lineTo(x + a, y + b));
          k.fill();
        }
    } else {
      k.fillStyle = second;
      for (const y of [0, h - 44]) {
        k.fillRect(0, y + 6, w, 4);
        k.fillRect(0, y + 34, w, 4);
        for (let x = 8; x < w; x += 16) k.fillRect(x, y + 14, 8, 14);
      }
      k.globalAlpha = 0.55;
      if (rnd() < 0.6) for (let y = 56; y < h - 50; y += 18) for (let x = (y / 18) % 2 ? 6 : 14; x < w; x += 16) k.fillRect(x, y, 4, 6);
      else for (let y = 52; y < h - 48; y += 14) k.fillRect(0, y, w, between(2, 6));
    }
  });
/** A travel poster: sky, snow peaks, hills and the lake. */
const poster = () =>
  canvas(128, 176, (k, w, h) => {
    const sky = k.createLinearGradient(0, 0, 0, h * 0.7);
    sky.addColorStop(0, pick(['#2a6fb8', '#4d8fd0', '#c9643f']));
    sky.addColorStop(1, '#f3d9b8');
    k.fillStyle = sky;
    k.fillRect(0, 0, w, h);
    const ridge = (color, y, rough) => {
      k.fillStyle = color;
      k.beginPath();
      k.moveTo(0, h);
      for (let x = 0; x <= w; x += 8) k.lineTo(x, y - rough * (rnd() + 0.8 * sin((x / w) * PI)));
      k.lineTo(w, h);
      k.fill();
    };
    ridge('#f6f7fa', h * 0.5, 34);
    ridge('#4f6b4a', h * 0.62, 10);
    k.fillStyle = '#2f7f97';
    k.fillRect(0, h * 0.7, w, h * 0.14);
    k.fillStyle = pick(BRIGHT);
    k.fillRect(0, h * 0.84, w, h * 0.16);
    k.fillStyle = '#fff';
    k.fillRect(w * 0.12, h * 0.875, w * 0.7, 7);
    k.fillRect(w * 0.12, h * 0.94, w * 0.45, 4);
  });
/** A painted scroll in its brocade: rings of petals round a centre. */
const scroll = () =>
  canvas(160, 224, (k, w, h) => {
    k.fillStyle = pick(['#6d0f1d', '#1c2f5e', '#7a4a12']);
    k.fillRect(0, 0, w, h);
    k.fillStyle = '#d9a93a';
    k.fillRect(20, 26, w - 40, h - 62);
    k.fillStyle = pick(['#123a63', '#0f4a3a', '#5a1220']);
    k.fillRect(25, 31, w - 50, h - 72);
    ['#d9a93a', '#b3202a', '#efe3c2', '#1f7a5a', '#d9a93a', '#26508c', '#efe3c2'].forEach((c, j) => {
      k.fillStyle = c;
      for (let a = 0; a < 16; a++) {
        k.beginPath();
        k.ellipse(w / 2 + cos((a * PI) / 8) * (50 - j * 7), h / 2 - 5 + sin((a * PI) / 8) * (50 - j * 7), 9 - j, 6 - j * 0.6, (a * PI) / 8, 0, 7);
        k.fill();
      }
    });
  });
/** A menu or price board in chalk or print, its words too small to read. */
const menu = (ground = '#1d2420', ink = '#e8e4d8') =>
  canvas(192, 128, (k, w, h) => {
    k.fillStyle = ground;
    k.fillRect(0, 0, w, h);
    k.fillStyle = ink;
    k.fillRect(w * 0.3, 8, w * 0.4, 9);
    for (const x of [12, w / 2 + 6]) for (let y = 28; y < h - 8; y += 11) {
      k.fillRect(x, y, between(26, 54), 4);
      k.fillRect(x + 66, y, 12, 4);
    }
  });

const pillow = (w, h, t) => {
  const g = new THREE.PlaneGeometry(w, h, 12, 14);
  const p = g.attributes.position;
  for (let i = 0; i < p.count; i++) {
    const [x, y] = [p.getX(i) / (w / 2), p.getY(i) / (h / 2)];
    const b = sqrt(max(0, (1 - x * x) * (1 - y ** 4)));
    p.setZ(i, b * (t + 0.005 * sin(x * 9 + y * 6) + 0.004 * sin(y * 17 - x * 5)));
  }
  g.computeVertexNormals();
  return g;
};
const lathe = (points) => new THREE.LatheGeometry(points.map(([x, y]) => new THREE.Vector2(x, y)), 20);
const BOTTLE = lathe([[0, 0], [0.032, 0], [0.034, 0.012], [0.034, 0.15], [0.028, 0.19], [0.012, 0.222], [0.012, 0.232], [0, 0.232]]);
const JAR = lathe([[0, 0], [0.07, 0], [0.075, 0.02], [0.075, 0.17], [0.058, 0.2], [0, 0.2]]);

function bottle(g, x, y, z, glass, k = 1) {
  const b = new THREE.Group();
  put(b, BOTTLE, paint(glass, 0.25));
  can(b, 0.0346, 0.06, paint('#fff', 0.5, label()), 0, 0.055, 0);
  can(b, 0.0145, 0.022, paint(pick(BRIGHT), 0.4), 0, 0.222, 0);
  b.position.set(x, y, z);
  b.scale.setScalar(k);
  g.add(b);
}
function jar(g, x, y, z) {
  const sweets = canvas(64, 64, (k) => {
    k.fillStyle = '#e9dcc0';
    k.fillRect(0, 0, 64, 64);
    const c = [pick(BRIGHT), pick(BRIGHT)];
    for (let i = 0; i < 150; i++) {
      k.fillStyle = pick(c);
      k.beginPath();
      k.arc(rnd() * 64, rnd() * 64, 3.4, 0, 7);
      k.fill();
    }
  });
  put(g, JAR, paint('#fff', 0.18, sweets), x, y, z);
  can(g, 0.062, 0.035, paint(pick(['#c8161d', '#1c8a45', '#1f6fb5']), 0.4), x, y + 0.2, z);
}
/** Packets clipped to a hanging string, `n` of them down from `y`. */
function strip(g, x, y, z, n, w = 0.15) {
  const map = label();
  box(g, 0.006, n * 0.17, 0.004, paint('#ddd'), x, y - (n * 0.17) / 2, z);
  for (let i = 0; i < n; i++) put(g, pillow(w, 0.19, 0.03), paint('#fff', 0.35, map), x + between(-0.008, 0.008), y - 0.1 - i * 0.165, z + 0.01 + i * 0.002, between(-0.1, 0.1), between(-0.25, 0.25), between(-0.06, 0.06));
}
/** Runs of one product after another along a shelf, from `x0` to `x1`, no taller than `room`. */
function goods(g, x0, x1, y, room, depth, palette) {
  let x = x0 + 0.01;
  while (x < x1 - 0.07) {
    const s = rnd();
    const z = depth * 0.62;
    if (s < 0.5) {
      const [w, h] = [between(0.055, 0.15), min(room * 0.86, between(0.07, 0.26))];
      const m = paint('#fff', 0.55, label(palette && pick(palette)));
      for (let n = floor(between(2, 6)); n && x + w < x1; n--, x += w + 0.006) for (let j = 0; j < min(3, floor(room / (h + 0.004))); j++) if (j === 0 || rnd() < 0.8) box(g, w, h, 0.12, m, x + w / 2, y + h * (j + 0.5) + 0.002 * j, z + between(-0.012, 0.012), 0, between(-0.05, 0.05));
    } else if (s < 0.72 && room > 0.2) {
      const glass = pick(['#3a1a0e', '#c8791c', '#2f7a3c', '#dfe9ee', '#e0b325', '#b3202a']);
      const k = min(1.15, (room * 0.92) / 0.25);
      for (let n = floor(between(3, 8)); n && x + 0.075 < x1; n--, x += 0.075) bottle(g, x + 0.037, y, z, glass, k);
    } else if (s < 0.86) {
      const m = paint('#fff', 0.35, label(palette && pick(palette)), 0.1);
      for (let n = floor(between(3, 7)); n && x + 0.08 < x1; n--, x += 0.08) for (let j = 0; j < min(2, floor(room / 0.115)); j++) can(g, 0.037, 0.11, m, x + 0.04, y + j * 0.112, z);
    } else {
      const m = paint('#fff', 0.35, label());
      for (let n = floor(between(2, 5)); n && x + 0.14 < x1; n--, x += 0.135) put(g, pillow(0.15, min(0.2, room * 0.9), 0.04), m, x + 0.07, y + min(0.1, room * 0.45), z, -0.12, between(-0.15, 0.15));
    }
    x += between(0, 0.02);
  }
}
/** A backing and boards `depth` deep at each of `heights`, with `fill(y, room)` called for every shelf. */
function shelves(g, x0, x1, heights, depth, board, back, fill) {
  const top = heights.at(-1);
  if (back) box(g, x1 - x0, top - heights[0], 0.01, back, (x0 + x1) / 2, (top + heights[0]) / 2, 0.006);
  for (let x = x0; x < x1 + 0.01; x += (x1 - x0) / max(1, Math.round((x1 - x0) / 0.95))) box(g, 0.03, top - heights[0], depth, board, x, (top + heights[0]) / 2, depth / 2);
  heights.forEach((y, k) => {
    box(g, x1 - x0, 0.022, depth, board, (x0 + x1) / 2, y - 0.011, depth / 2);
    if (k < heights.length - 1) fill(y, heights[k + 1] - y - 0.03);
  });
}

/** A padded jacket hanging from (x, y): `yoke` colours its shoulders. */
function jacket(g, x, y, z, color, yoke = color, turn = 0, size = 1) {
  const j = new THREE.Group();
  const [m, top, dark] = [paint(color, 0.45), paint(yoke, 0.45), paint('#17181c', 0.6)];
  const puff = (v, n) => 1 + 0.15 * (abs(sin(PI * v * n)) ** 0.6 - 0.6);
  const body = (grow) => (v, a) => {
    const w = along(v, [[0, 0.075], [0.07, 0.19], [0.3, 0.225], [1, 0.235]]) * puff(v, 8) * grow;
    const d = along(v, [[0, 0.05], [0.1, 0.075], [0.35, 0.115], [1, 0.1]]) * puff(v, 8) * grow;
    return [w * square(cos(a), 0.8), -v * 0.66, d * square(sin(a), 0.8)];
  };
  put(j, loft(64, 32, body(1)), m);
  put(j, loft(24, 32, (v, a) => body(1.02)(v * 0.36, a)), top);
  for (const s of [-1, 1])
    put(j, loft(54, 16, (v, a) => {
      const r = along(v, [[0, 0.06], [0.12, 0.08], [0.9, 0.056], [1, 0.045]]) * puff(v, 9);
      return [s * along(v, [[0, 0.17], [0.35, 0.275], [1, 0.3]]) + r * cos(a), -0.05 - v * 0.57, along(v, [[0, 0], [1, 0.07]]) + r * sin(a)];
    }), yoke !== color && rnd() < 0.5 ? top : m);
  put(j, loft(8, 24, (v, a) => [0.082 * cos(a) * (1 - v * 0.1), v * 0.075 - 0.02, 0.062 * sin(a)]), top);
  put(j, loft(20, 6, (v, a) => [0.008 * cos(a), 0.05 - v * 0.7, along(v, [[0, 0.06], [0.2, 0.1], [0.45, 0.125], [1, 0.105]]) + 0.006 * sin(a)]), dark);
  for (const s of [-1, 1]) box(j, 0.012, 0.13, 0.01, dark, s * 0.13, -0.47, 0.098, 0, 0, s * 0.25);
  box(j, 0.05, 0.014, 0.006, paint('#eee'), 0.09, -0.16, 0.105);
  j.position.set(x, y, z);
  j.rotation.set(0, turn, between(-0.03, 0.03));
  j.scale.setScalar(size);
  g.add(j);
}
/** A trekking pack hanging from (x, y). */
function pack(g, x, y, z, color) {
  const p = new THREE.Group();
  const [m, dark] = [paint(color, 0.75), paint('#1d1f25', 0.85)];
  put(p, loft(24, 32, (v, a) => [0.165 * along(v, [[0, 0.55], [0.12, 1], [0.85, 1.04], [1, 0.75]]) * square(cos(a), 0.55), -0.1 - 0.6 * v, 0.12 * along(v, [[0, 0.5], [0.15, 1], [0.8, 1.15], [1, 0.7]]) * square(sin(a), 0.6)]), m);
  put(p, new THREE.SphereGeometry(1, 24, 14), dark, 0, -0.1, 0.02).scale.set(0.165, 0.085, 0.14);
  put(p, new THREE.SphereGeometry(1, 24, 14), paint(color, 0.7), 0, -0.45, 0.12).scale.set(0.12, 0.17, 0.05);
  for (const s of [-1, 1]) {
    box(p, 0.02, 0.52, 0.012, dark, s * 0.075, -0.36, 0.145);
    put(p, new THREE.SphereGeometry(1, 16, 12), dark, s * 0.17, -0.55, 0.02).scale.set(0.045, 0.12, 0.08);
  }
  p.position.set(x, y, z);
  p.rotation.y = between(-0.25, 0.25);
  g.add(p);
}
/** A length of cloth hanging in folds from (x, y), its middle. */
function shawl(g, x, y, z, w, h, map, folds = 4) {
  const p = new THREE.PlaneGeometry(w, h, 60, 40);
  const at = p.attributes.position;
  const phase = rnd() * 7;
  for (let i = 0; i < at.count; i++) {
    const [u, v] = [at.getX(i) / w + 0.5, 0.5 - at.getY(i) / h];
    const wave = sin(u * folds * 2 * PI + phase + sin(v * 3 + phase) * 0.6) + 0.35 * sin(u * folds * 4.7 * PI + phase * 2);
    at.setZ(i, 0.022 * wave * (0.45 + 0.75 * v));
    at.setX(i, at.getX(i) * (1 - 0.06 * sin(v * PI)));
  }
  p.computeVertexNormals();
  put(g, p, paint('#fff', 0.95, map), x, y - h / 2, z);
  for (let k = 0; k < w / 0.012; k++) box(g, 0.003, 0.05, 0.003, paint('#e8dcc4'), x - w / 2 + k * 0.012, y - h - 0.02, z, 0, 0, between(-0.15, 0.15));
}
/** A pile of folded shawls, `n` high, their round folds to the front. */
function pile(g, x, y, z, w, n, palette) {
  for (let k = 0; k < n; k++) {
    const m = paint(pick(palette), 0.95);
    const s = between(0.94, 1);
    put(g, new THREE.CylinderGeometry(0.018, 0.018, w * s, 10), m, x, y + 0.019 + k * 0.036, z + 0.13, 0, 0, PI / 2);
    box(g, w * s, 0.035, 0.26, m, x, y + 0.019 + k * 0.036, z);
  }
}
/** Books standing along a shelf. */
function books(g, x0, x1, y, room, z = 0.13) {
  let x = x0 + 0.01;
  while (x < x1 - 0.03) {
    const [w, h] = [between(0.012, 0.042), min(room * 0.96, between(0.17, 0.26))];
    const c = pick([...BRIGHT, ...WOOL, '#f3efe2', '#1c1c20', '#dcd3bd', '#304a7a']);
    const spine = canvas(16, 96, (k) => {
      k.fillStyle = c;
      k.fillRect(0, 0, 16, 96);
      k.fillStyle = pick(['#fff', '#f2d27a', '#111']);
      k.fillRect(5, between(10, 26), 6, between(24, 52));
      k.fillRect(2, 84, 12, 3);
    });
    box(g, w, h, 0.17, paint('#fff', 0.6, spine), x + w / 2, y + h / 2, z + between(-0.01, 0.008), 0, 0, rnd() < 0.07 ? 0.14 : 0);
    x += w + 0.001;
  }
}

/** A Poly Haven model standing on (x, y, z), scaled to `h` tall or `w` wide, turned `turn` degrees about its foot. */
async function stand(g, id, x, y, z, { h, w, turn = 0, tilt = 0, tint, light = 1, only } = {}) {
  const src = (await window.load(id)).clone(true);
  if (only) for (const c of [...src.children]) if (!new RegExp(only).test(c.name)) src.remove(c);
  src.traverse((o) => {
    if (!o.isMesh) return;
    o.material = o.material.clone();
    o.material.side = THREE.DoubleSide;
    // No room to mirror here: metal keeps most of its own colour.
    o.material.metalness = min(o.material.metalness, 0.25);
    o.material.metalnessMap = null;
    if (tint) o.material.color.set(tint);
    o.material.color.multiplyScalar(light);
  });
  const spun = new THREE.Group();
  spun.add(src);
  spun.rotation.y = (turn * PI) / 180;
  spun.updateMatrixWorld(true);
  const b = new THREE.Box3().setFromObject(spun);
  const k = h ? h / (b.max.y - b.min.y) : w / (b.max.x - b.min.x);
  spun.position.set(-(b.min.x + b.max.x) / 2, -b.min.y, -(b.min.z + b.max.z) / 2);
  const out = new THREE.Group();
  out.add(spun);
  out.scale.setScalar(k);
  out.rotation.x = (tilt * PI) / 180;
  out.position.set(x, y, z);
  g.add(out);
  return out;
}
/** A crate of fruit tilted to the street. */
async function crate(g, x, y, z, fruit, size, w = 0.5, id = 'plastic_crate_02', tint) {
  const c = new THREE.Group();
  await stand(c, id, 0, 0, 0, { w, tint });
  const deep = w * 0.62;
  for (let row = 0; row < floor(deep / size); row++)
    for (let k = 0; k < floor((w * 0.9) / size); k++) {
      const f = await stand(c, fruit, 0, 0, 0, { w: size * between(0.95, 1.1), turn: rnd() * 360 });
      f.position.set((k + 0.5) * size - w * 0.45 + between(-0.01, 0.01), w * 0.42 + between(0, 0.03), (row + 0.5) * size - deep / 2);
      f.rotation.set(between(-0.6, 0.6), 0, between(-0.6, 0.6));
    }
  c.position.set(x, y, z);
  c.rotation.x = 0.62;
  g.add(c);
}
/** A painted wall, `low` its glossy lower half, with a skirting. */
function wall(g, w, color, low) {
  const worn = canvas(256, 256, (k) => {
    k.fillStyle = '#fff';
    k.fillRect(0, 0, 256, 256);
    for (let i = 0; i < 260; i++) {
      k.fillStyle = `rgba(${pick(['60,50,40', '255,255,255'])},${between(0.01, 0.05)})`;
      k.beginPath();
      k.ellipse(rnd() * 256, rnd() * 256, between(4, 50), between(4, 34), rnd() * 3, 0, 7);
      k.fill();
    }
  });
  box(g, w, H, 0.02, paint(color, 0.9, worn), w / 2, H / 2, -0.01);
  if (low) {
    box(g, w, 1.1, 0.004, paint(low, 0.35, worn), w / 2, 0.55, 0.002);
    box(g, w, 0.02, 0.012, paint('#3a2a20', 0.5), w / 2, 1.1, 0.006);
  }
  box(g, w, 0.09, 0.015, paint('#4a3a30', 0.6), w / 2, 0.045, 0.008);
}
const flat = (g, map, x, y, w, h, frame) => {
  if (frame) box(g, w + 0.04, h + 0.04, 0.02, paint(frame, 0.5), x, y, 0.012);
  box(g, w, h, 0.004, paint('#fff', 0.6, map), x, y, 0.025);
};
const rail = (g, x0, x1, y, z) => put(g, new THREE.CylinderGeometry(0.012, 0.012, x1 - x0, 10), paint('#b9bcc2', 0.3), (x0 + x1) / 2, y, z, 0, 0, PI / 2);
/** Steamer pans on a gas ring, a cook's table under them. */
async function steamer(g, x, z) {
  const tin = paint('#cfd2d6', 0.3, null, 0.2);
  box(g, 0.95, 0.03, 0.55, tin, x, 0.8, z);
  box(g, 0.95, 0.62, 0.02, paint('#b9bdc2', 0.4), x, 0.46, z + 0.26);
  for (const s of [-1, 1]) box(g, 0.03, 0.8, 0.5, paint('#8a8d92', 0.5), x + s * 0.45, 0.4, z);
  can(g, 0.2, 0.07, paint('#2a2a2c', 0.6), x - 0.18, 0.815, z);
  for (let k = 0; k < 4; k++) {
    can(g, 0.205, 0.105, tin, x - 0.18, 0.885 + k * 0.112, z);
    can(g, 0.212, 0.012, tin, x - 0.18, 0.985 + k * 0.112, z);
  }
  put(g, new THREE.SphereGeometry(0.205, 24, 10, 0, 7, 0, PI / 2), tin, x - 0.18, 1.335, z).scale.y = 0.35;
  can(g, 0.02, 0.04, paint('#222'), x - 0.18, 1.4, z);
  await stand(g, 'brass_pot_02', x + 0.24, 0.815, z, { w: 0.36, tint: '#c9ccd0' });
  await stand(g, 'small_lpg_tank', x + 0.7, 0, z - 0.05, { h: 0.62 });
}
/** Plastic buckets inside each other, their handles up. */
function buckets(g, x, y, z, n, color, r = 0.15) {
  for (let k = 0; k < n; k++) {
    can(g, r * 0.74, r * 1.6, paint(color, 0.35), x, y + k * r * 0.4, z, r);
    can(g, r * 1.05, r * 0.13, paint(color, 0.35), x, y + k * r * 0.4 + r * 1.5, z);
  }
}

/** The shops in the engine's order (textures.rs, `Shop`): back wall, side wall, and the goods at the opening. */
const SHOPS = {
  grocery: [
    (g, w) => {
      wall(g, w, '#cfe0cf');
      shelves(g, 0.02, w - 0.02, [0.32, 0.66, 0.98, 1.29, 1.6, 1.9, 2.2], 0.3, paint('#8a5a34', 0.7), paint('#d8cdb6'), (y, room) => goods(g, 0.04, w - 0.04, y, room, 0.3));
      for (let x = 0.22; x < w; x += 0.42) put(g, pillow(0.4, 0.34, 0.12), paint('#fff', 0.85, label(pick(['#f4f0e4', '#e9dcb8']))), x, 0.16, 0.14, -0.2);
    },
    (g, w) => {
      wall(g, w, '#cfe0cf');
      shelves(g, 0.02, w - 0.02, [0.06, 0.42, 0.78, 1.12, 1.45, 1.78, 2.12], 0.3, paint('#9a9da2', 0.5), paint('#d8d8d0'), (y, room) => goods(g, 0.04, w - 0.04, y, room, 0.3));
    },
    async (g, w) => {
      rail(g, 0, w, 2.36, 0);
      for (let x = 0.09; x < w; x += 0.165) strip(g, x, 2.35, 0, x > 0.95 && x < 1.75 ? 2 : floor(between(4, 6)));
      box(g, 1.0, 0.86, 0.4, paint('#7d5233', 0.6), 0.5, 0.43, -0.1);
      box(g, 1.06, 0.035, 0.48, paint('#c9b48e', 0.4), 0.52, 0.88, -0.08);
      for (let k = 0; k < 6; k++) jar(g, 0.1 + k * 0.165, 0.9, -0.02);
      for (let k = 0; k < 4; k++) put(g, pillow(0.24, 0.34, 0.05), paint('#fff', 0.4, label()), 0.14 + k * 0.24, 0.5, 0.13);
      await crate(g, 1.95, 0.5, 0.05, 'food_apple_01', 0.078);
      await crate(g, 2.5, 0.5, 0.05, 'food_lime_01', 0.066, 0.5, 'plastic_crate_03');
      await crate(g, 1.95, 0.02, 0.2, 'yellow_onion', 0.075, 0.5, 'plastic_crate_03', '#6f8fbf');
      await crate(g, 2.5, 0.02, 0.2, 'food_pomegranate_01', 0.095);
      for (let k = 0; k < 4; k++) await stand(g, 'bananas', 1.95 + k * 0.23, 1.2, 0, { h: 0.27, only: '05|bunch|_f$', turn: k * 70 });
    },
  ],
  cafe: [
    async (g, w) => {
      wall(g, w, '#c98f4e');
      box(g, w, 1.02, 0.5, paint('#6b4326', 0.55), w / 2, 0.51, 0.25);
      for (let x = 0.1; x < w; x += 0.14) box(g, 0.012, 0.96, 0.01, paint('#3f2614'), x, 0.5, 0.503);
      box(g, w, 0.045, 0.6, paint('#2b1b12', 0.3), w / 2, 1.04, 0.28);
      shelves(g, 0.15, 1.5, [1.42, 1.72, 2.02], 0.18, paint('#4a2f1c', 0.6), null, (y) => {
        for (let x = 0.24; x < 1.45; x += 0.105) rnd() < 0.5 ? can(g, 0.036, 0.085, paint(pick(['#f5efe4', '#d9542b', '#2f6f7a', '#f0c25a']), 0.3), x, y, 0.1, 0.042) : bottle(g, x, y, 0.1, pick(['#3a1a0e', '#7a2a12', '#d9e4e0', '#2f5a34']), 0.95);
      });
      flat(g, menu(), 2.12, 1.76, 1.0, 0.62, '#5a3a20');
      box(g, 0.62, 0.42, 0.36, paint('#c4c7cb', 0.3), 0.55, 1.28, 0.28);
      box(g, 0.56, 0.1, 0.3, paint('#1b1c1f', 0.4), 0.55, 1.36, 0.33);
      for (let k = 0; k < 5; k++) can(g, 0.035, 0.07, paint('#f7f3ea', 0.3), 1.02 + k * 0.085, 1.065, 0.36, 0.042);
      await stand(g, 'tea_set_01', 1.75, 1.065, 0.32, { w: 0.6 });
      await stand(g, 'potted_plant_04', 2.55, 1.065, 0.32, { h: 0.34 });
    },
    async (g, w) => {
      wall(g, w, '#d8a868', '#6b4326');
      [[0.5, 0.5, 0.62], [1.25, 0.62, 0.46], [2.05, 0.5, 0.62]].forEach(([x, a, b]) => flat(g, poster(), x, 1.72, a, b, '#3a2416'));
      box(g, w, 0.09, 0.45, paint('#5a3a22', 0.6), w / 2, 0.44, 0.24);
      box(g, w, 0.42, 0.06, paint('#a3392b', 0.9), w / 2, 0.72, 0.05);
      for (const x of [0.45, 1.3, 2.15]) await stand(g, 'throw_pillows_01', x, 0.48, 0.24, { w: 0.62 });
    },
    async (g, w) => {
      for (const [x, y] of [[0.5, 1.95], [1.4, 2.02], [2.3, 1.95]]) {
        box(g, 0.008, 0.5, 0.008, paint('#111'), x, y + 0.36, 0);
        await stand(g, 'modern_ceiling_lamp_01', x, y - 0.12, 0, { h: 0.55, tint: '#ffd58a' });
      }
      for (const x of [0.62, 2.2]) {
        await stand(g, 'round_wooden_table_01', x, 0, 0, { h: 0.74, light: 3 });
        can(g, 0.036, 0.08, paint('#f7f3ea', 0.3), x - 0.12, 0.745, 0.1, 0.042);
        can(g, 0.036, 0.08, paint('#d9542b', 0.3), x + 0.16, 0.745, 0.05, 0.042);
        await stand(g, 'food_lime_01', x + 0.02, 0.745, 0.12, { w: 0.05 });
      }
      await stand(g, 'dining_chair_02', 1.22, 0, -0.1, { h: 0.95, turn: -62, tint: '#c98a5a', light: 6 });
      await stand(g, 'dining_chair_02', 2.68, 0, -0.1, { h: 0.95, turn: -62, tint: '#c98a5a', light: 6 });
      await stand(g, 'potted_plant_04', 0.12, 0, 0.1, { h: 0.6 });
    },
  ],
  eatery: [
    async (g, w) => {
      wall(g, w, '#e9ddb5', '#2f7f63');
      flat(g, menu('#b3121b', '#ffe9a8'), 0.72, 1.76, 1.05, 0.7, '#ddd');
      flat(g, poster(), 1.62, 1.78, 0.4, 0.56, '#ddd');
      can(g, 0.12, 0.02, paint('#222'), 1.62, 2.2, 0.03).rotation.x = PI / 2;
      can(g, 0.105, 0.03, paint('#f4f2ea', 0.4), 1.62, 2.2, 0.03).rotation.x = PI / 2;
      box(g, 0.008, 0.08, 0.004, paint('#111'), 1.62, 2.25, 0.05);
      box(g, 0.05, 0.008, 0.004, paint('#111'), 1.64, 2.215, 0.05);
      shawl(g, 2.3, 2.12, 0.06, 0.78, 2.0, cloth('#a3182c', true), 5);
      rail(g, 1.88, 2.72, 2.13, 0.06);
      box(g, 1.5, 0.85, 0.42, paint('#8c6a44', 0.6), 0.8, 0.43, 0.24);
      box(g, 1.56, 0.03, 0.48, paint('#d9d4c4', 0.35), 0.8, 0.865, 0.25);
      for (let k = 0; k < 5; k++) jar(g, 0.18 + k * 0.17, 0.88, 0.28);
      for (let k = 0; k < 6; k++) can(g, 0.034, 0.12, paint('#d5d8dc', 0.25), 1.05 + k * 0.08, 0.88, 0.3, 0.04);
    },
    async (g, w) => {
      wall(g, w, '#e9ddb5', '#2f7f63');
      flat(g, poster(), 0.55, 1.7, 0.42, 0.58);
      flat(g, menu('#f4f0e4', '#a3141b'), 1.5, 1.72, 0.7, 0.48, '#999');
      for (const x of [0.45, 1.3, 2.15]) {
        box(g, 0.66, 0.035, 0.5, paint('#fff', 0.35, cloth('#c2502f', x > 1 && x < 2)), x, 0.73, 0.3);
        for (const s of [-1, 1]) box(g, 0.035, 0.72, 0.4, paint('#777a80', 0.4), x + s * 0.28, 0.36, 0.3);
        bottle(g, x - 0.1, 0.75, 0.3, '#b3202a', 0.9);
        bottle(g, x, 0.75, 0.3, '#2f7a3c', 0.9);
        await stand(g, 'plastic_monobloc_chair_01', x, 0, 0.62, { h: 0.82, turn: 180, tint: pick(['#c8202a', '#1f5fae', '#2f8f4e']) });
      }
    },
    async (g, w) => {
      await steamer(g, 0.6, 0);
      for (let x = 0.12; x < 1.1; x += 0.165) strip(g, x, 2.38, 0, floor(between(2, 4)));
      await stand(g, 'plastic_monobloc_chair_01', 2.45, 0, 0.05, { h: 0.84, turn: -35, tint: '#c8202a' });
      await stand(g, 'plastic_monobloc_chair_01', 1.86, 0, -0.1, { h: 0.84, turn: 50, tint: '#1f5fae' });
    },
  ],
  trek: [
    (g, w) => {
      wall(g, w, '#d9d3c4');
      rail(g, 0, w, 2.34, 0.16);
      for (let x = 0.27; x < w; x += 0.45) jacket(g, x, 2.28, 0.16, pick(DOWN), rnd() < 0.5 ? pick(DOWN) : undefined);
      rail(g, 0, w, 1.46, 0.2);
      for (let x = 0.1; x < w; x += 0.115) jacket(g, x, 1.41, 0.2, pick(DOWN), undefined, between(1.15, 1.45), 0.95);
      shelves(g, 0.02, w - 0.02, [0.04, 0.36, 0.66], 0.34, paint('#8a6a48', 0.7), paint('#cbbfa6'), (y, room) => {
        for (let x = 0.12; x < w - 0.1; x += 0.2) put(g, new THREE.CapsuleGeometry(0.085, 0.14, 6, 18), paint(pick(DOWN), 0.55), x, y + 0.09, 0.2, PI / 2, 0, between(-0.1, 0.1));
        if (room > 0.24) for (let x = 0.2; x < w - 0.1; x += 0.31) if (rnd() < 0.6) put(g, new THREE.CapsuleGeometry(0.055, 0.12, 6, 14), paint(pick(DOWN), 0.55), x, y + 0.21, 0.2, 0, 0, PI / 2);
      });
    },
    (g, w) => {
      wall(g, w, '#d9d3c4');
      rail(g, 0, w, 2.3, 0.14);
      for (let x = 0.24; x < w; x += 0.4) pack(g, x, 2.26, 0.14, pick(DOWN));
      shelves(g, 0.02, w - 0.02, [0.04, 0.34, 0.62, 0.9, 1.18, 1.46], 0.32, paint('#8a6a48', 0.7), paint('#cbbfa6'), (y, room) => {
        for (let x = 0.05; x < w - 0.3; x += 0.33) for (let k = 0; k < 2; k++) box(g, 0.31, room * 0.44, 0.24, paint('#fff', 0.7, label(pick(['#e8641b', '#c9a877', '#23262c', '#1f5fae', '#f4f0e4']))), x + 0.17, y + room * (0.23 + k * 0.45), 0.17);
      });
    },
    async (g, w) => {
      rail(g, 0, w, 2.36, 0);
      [0.24, 0.62, 2.18, 2.56].forEach((x, k) => jacket(g, x, 2.3, between(-0.05, 0.05), DOWN[[0, 2, 1, 5][k]], k % 2 ? '#23262c' : undefined));
      [0.24, 2.56].forEach((x) => jacket(g, x, 1.56, 0, pick(DOWN), undefined));
      pack(g, 2.18, 1.56, 0, '#e8641b');
      await stand(g, 'life_jacket', 0.64, 0.92, 0, { h: 0.62 });
      for (let k = 0; k < 3; k++) box(g, 0.34, 0.13, 0.24, paint('#fff', 0.7, label()), 0.25 + between(-0.02, 0.02), 0.07 + k * 0.133, 0);
      for (let k = 0; k < 3; k++) put(g, new THREE.CapsuleGeometry(0.1, 0.18, 6, 18), paint(DOWN[k * 2], 0.55), 2.28 + k * 0.21, 0.1, 0.05, PI / 2);
      put(g, new THREE.CapsuleGeometry(0.1, 0.18, 6, 18), paint(DOWN[7], 0.55), 2.38, 0.28, 0.05, PI / 2);
    },
  ],
  pashmina: [
    (g, w) => {
      wall(g, w, '#7a4a30');
      shelves(g, 0.02, w - 0.02, [0.1, 0.44, 0.78, 1.12, 1.46, 1.8], 0.3, paint('#5a3420', 0.6), paint('#8a5a3a'), (y, room) => {
        for (let x = 0.21; x < w - 0.1; x += 0.345) {
          const c = pick(WOOL);
          pile(g, x, y, 0.13, 0.3, floor(between(5, room / 0.037)), [c, c, pick(WOOL)]);
        }
      });
      for (let x = 0.32; x < w; x += 0.72) flat(g, scroll(), x, 2.1, 0.4, 0.5);
    },
    (g, w) => {
      wall(g, w, '#7a4a30');
      rail(g, 0, w, 2.3, 0.1);
      for (let x = 0.2, k = 0; x < w; x += 0.37, k++) shawl(g, x, 2.3, 0.1, 0.36, 1.75, cloth(pick(WOOL), k % 4 === 2), 3);
      for (let x = 0.25; x < w; x += 0.4) pile(g, x, 0, 0.16, 0.34, floor(between(4, 9)), WOOL);
    },
    async (g, w) => {
      rail(g, 0, w, 2.36, 0);
      [0.2, 0.56, 2.24, 2.6].forEach((x, k) => shawl(g, x, 2.35, between(-0.03, 0.03), 0.35, k % 2 ? 1.25 : 1.6, cloth(WOOL[[0, 2, 1, 7][k]], k === 1), 3));
      box(g, 0.95, 0.03, 0.42, paint('#6b4326', 0.5), 2.28, 0.62, 0.05);
      box(g, 0.95, 0.55, 0.02, paint('#fff', 0.9, cloth('#a3182c', true)), 2.28, 0.33, 0.26);
      await stand(g, 'brass_vase_01', 1.92, 0.635, 0.1, { h: 0.34 });
      await stand(g, 'brass_pot_01', 2.14, 0.635, 0.1, { w: 0.2 });
      await stand(g, 'carved_wooden_elephant', 2.38, 0.635, 0.1, { h: 0.22, turn: 200 });
      await stand(g, 'brass_vase_03', 2.58, 0.635, 0.1, { h: 0.3 });
      await stand(g, 'brass_goblets', 2.7, 0.635, 0.16, { h: 0.18 });
      for (let k = 0; k < 2; k++) pile(g, 0.24 + k * 0.36, 0, 0, 0.32, 9 - k * 3, WOOL);
    },
  ],
  counter: [
    (g, w) => {
      wall(g, w, '#eef1ee');
      shelves(g, 0.02, w - 0.02, [0.95, 1.18, 1.41, 1.64, 1.87, 2.1, 2.34], 0.24, paint('#f4f6f5', 0.4), paint('#dfe7e4'), (y, room) => goods(g, 0.04, w - 0.04, y, room, 0.24, ['#f4f0e4', '#f4f0e4', '#1f6fb5', '#1c8a45', '#2aa7b8', '#f4f0e4', '#d8232a']));
      box(g, w, 0.9, 0.34, paint('#dfe3e2', 0.4), w / 2, 0.45, 0.17);
      for (let x = 0.35; x < w; x += 0.7) box(g, 0.012, 0.8, 0.01, paint('#9aa3a3'), x, 0.46, 0.345);
    },
    async (g, w) => {
      wall(g, w, '#eef1ee');
      [[0.42, 0.52, 0.72], [1.08, 0.52, 0.72], [1.74, 0.52, 0.72]].forEach(([x, a, b]) => flat(g, poster(), x, 1.58, a, b));
      flat(g, menu('#1446a0', '#ffffff'), 2.28, 1.68, 0.46, 0.6, '#ccc');
      for (const x of [0.45, 1.05, 1.65]) await stand(g, 'plastic_monobloc_chair_01', x, 0, 0.36, { h: 0.84, tint: '#e9ecec' });
      await stand(g, 'potted_plant_04', 2.3, 0, 0.3, { h: 0.7 });
    },
    async (g, w) => {
      const [white, glass] = [paint('#e8ecec', 0.35), paint('#b8d4d4', 0.12)];
      box(g, 1.75, 0.34, 0.42, white, 0.9, 0.17, 0);
      box(g, 1.75, 0.03, 0.44, glass, 0.9, 0.95, 0);
      for (const x of [0.04, 0.9, 1.76]) box(g, 0.025, 0.6, 0.42, white, x, 0.64, 0);
      box(g, 1.72, 0.015, 0.36, glass, 0.9, 0.64, -0.02);
      box(g, 1.72, 0.6, 0.01, paint('#cfe0df', 0.3), 0.9, 0.64, -0.2);
      goods(g, 0.06, 1.74, 0.345, 0.26, 0.1);
      goods(g, 0.06, 1.74, 0.65, 0.24, 0.1);
      await stand(g, 'classic_laptop', 1.35, 0.965, 0, { w: 0.34, turn: 160 });
      for (let k = 0; k < 4; k++) box(g, 0.1, 0.15, 0.03, paint('#fff', 0.5, label()), 0.2 + k * 0.13, 1.04, 0.05, -0.2);
      flat(g, menu('#0f8a4a', '#ffffff'), 0.52, 2.05, 0.7, 0.42, '#ddd');
    },
  ],
  hardware: [
    async (g, w) => {
      wall(g, w, '#b9b2a2');
      box(g, w - 0.1, 1.1, 0.015, paint('#c9a878', 0.8), w / 2, 1.8, 0.01);
      let x = 0.18;
      for (const [id, h] of [['cross_pein_hammer', 0.34], ['pipe_wrench', 0.36], ['handsaw_wood', 0.42], ['cross_pein_hammer', 0.3], ['pipe_wrench', 0.4], ['handsaw_wood', 0.42], ['cross_pein_hammer', 0.36]]) {
        const tool = await stand(g, id, 0, 0, 0, { h: 1 });
        const size = new THREE.Box3().setFromObject(tool).getSize(new THREE.Vector3());
        tool.scale.multiplyScalar(h / max(size.x, size.y, size.z));
        const [flat, up] = size.y >= max(size.x, size.z) ? [0, 0] : size.z > size.x ? [PI / 2, 0] : [0, PI / 2];
        tool.rotation.set(flat, 0, up);
        const b = new THREE.Box3().setFromObject(tool);
        tool.position.set(x - (b.min.x + b.max.x) / 2, 2.05 - (b.min.y + b.max.y) / 2, 0.06);
        x += 0.36;
      }
      for (let k = 0; k < 7; k++) put(g, new THREE.TorusGeometry(0.115, 0.032, 10, 32), paint(pick(['#1c8a45', '#e8641b', '#1f5fae', '#23262c', '#d8232a']), 0.45), 0.24 + k * 0.38, 1.5, 0.05);
      shelves(g, 0.02, w - 0.02, [0.04, 0.4, 0.76, 1.12], 0.34, paint('#7c8086', 0.5), paint('#a8a294'), (y, room) => {
        for (let a = 0.12; a < w - 0.1; a += 0.21) {
          const m = paint('#fff', 0.35, label());
          for (let k = 0; k < floor(room / 0.15); k++) can(g, 0.085, 0.145, m, a, y + k * 0.15, 0.2);
        }
      });
    },
    async (g, w) => {
      wall(g, w, '#b9b2a2');
      shelves(g, 0.02, 1.6, [0.06, 0.42, 0.78, 1.14, 1.5, 1.86, 2.2], 0.3, paint('#7c8086', 0.5), paint('#a8a294'), (y, room) => {
        for (let x = 0.04; x < 1.4; x += 0.27) box(g, 0.25, room * between(0.55, 0.9), 0.24, paint('#fff', 0.8, label(pick(['#c9a877', '#b08d5c', '#c9a877', '#d8232a', '#1f6fb5']))), x + 0.13, y + room * 0.4, 0.16);
      });
      for (let k = 0; k < 9; k++) put(g, new THREE.CylinderGeometry(0.03, 0.03, 2.3, 12), paint(k % 3 ? '#e9e7e0' : '#6f7276', 0.4), 1.75 + k * 0.07, 1.15, 0.1 + (k % 2) * 0.05, 0.03, 0, 0.02);
      await stand(g, 'plastic_broom', 2.45, 0, 0.2, { h: 1.5 });
    },
    async (g, w) => {
      rail(g, 0, w, 2.36, 0);
      [['#d8232a', 0.2], ['#1f6fb5', 0.54], ['#1c8a45', 0.88], ['#f2b705', 1.95], ['#e0457b', 2.29], ['#2aa7b8', 2.62]].forEach(([c, x]) => {
        box(g, 0.004, 0.16, 0.004, paint('#999'), x, 2.29, 0);
        buckets(g, x, 1.96, 0, 1, c);
      });
      const hose = await stand(g, 'garden_hose_wall_mounted_01', 2.52, 1.3, 0, { h: 0.5 });
      hose.position.y = 1.32;
      buckets(g, 0.24, 0, 0, 5, '#1f6fb5', 0.19);
      buckets(g, 0.66, 0, 0, 4, '#d8232a', 0.17);
      await stand(g, 'metal_jerrycan', 1.0, 0, 0, { h: 0.44 });
      for (let k = 0; k < 3; k++) (await stand(g, 'cement_bag', 2.36, k * 0.15, 0, { w: 0.68, turn: 0 })).rotation.x = 0;
      await stand(g, 'metal_toolbox', 2.36, 0.62, 0, { w: 0.46 });
    },
  ],
  books: [
    (g, w) => {
      wall(g, w, '#c9b28c');
      shelves(g, 0.02, w - 0.02, [0.06, 0.36, 0.66, 0.96, 1.26, 1.56, 1.86, 2.16], 0.24, paint('#8a5a34', 0.6), paint('#6b4326'), (y, room) => books(g, 0.04, w - 0.04, y, room));
      for (let x = 0.3; x < w; x += 0.5) box(g, 0.4, 0.2, 0.1, paint('#fff', 0.6, poster()), x, 2.29, 0.12);
    },
    (g, w) => {
      wall(g, w, '#c9b28c');
      shelves(g, 0.02, w - 0.02, [0.06, 0.36, 0.66, 0.96, 1.26, 1.56, 1.86], 0.24, paint('#8a5a34', 0.6), paint('#6b4326'), (y, room) => books(g, 0.04, w - 0.04, y, room));
      for (let x = 0.32; x < w; x += 0.52) flat(g, poster(), x, 2.12, 0.42, 0.44, '#3a2416');
    },
    async (g, w) => {
      box(g, 1.05, 0.04, 0.5, paint('#7d5233', 0.5), 0.55, 0.72, 0);
      box(g, 1.05, 0.7, 0.03, paint('#6b4326', 0.6), 0.55, 0.35, 0.2);
      for (let x = 0.14; x < 1; x += 0.2) for (let k = 0, n = floor(between(3, 9)); k < n; k++) box(g, 0.17, 0.028, 0.24, paint(pick([...BRIGHT, ...WOOL]), 0.6), x + between(-0.008, 0.008), 0.755 + k * 0.029, 0.05, 0, between(-0.08, 0.08));
      box(g, 0.05, 1.5, 0.05, paint('#444', 0.5), 2.3, 0.75, -0.05);
      for (let r = 0; r < 5; r++) for (let k = 0; k < 3; k++) box(g, 0.2, 0.15, 0.01, paint('#fff', 0.5, poster()), 2.06 + k * 0.23, 0.62 + r * 0.22, 0.05, -0.12);
      await stand(g, 'postcard_set_01', 0.55, 1.62, 0, { w: 0.95 });
      flat(g, poster(), 2.3, 2.02, 0.4, 0.5, '#ddd');
    },
  ],
};

const renderer = new THREE.WebGLRenderer({ alpha: true, preserveDrawingBuffer: true });
renderer.shadowMap.enabled = true;
renderer.setClearColor(0, 0);
renderer.toneMapping = THREE.NoToneMapping;
const quad = new THREE.Mesh(new THREE.PlaneGeometry(2, 2), null);
const screen = new THREE.OrthographicCamera(-1, 1, 1, -1, 0, 1);
const add = new THREE.ShaderMaterial({ uniforms: { map: { value: null } }, vertexShader: 'varying vec2 u; void main() { u = uv; gl_Position = vec4(position.xy, 0.0, 1.0); }', fragmentShader: 'uniform sampler2D map; varying vec2 u; void main() { gl_FragColor = texture2D(map, u); }', blending: THREE.CustomBlending, blendSrc: THREE.OneFactor, blendDst: THREE.OneFactor, blendSrcAlpha: THREE.OneFactor, blendDstAlpha: THREE.OneFactor, depthTest: false, depthWrite: false, transparent: true });
const show = new THREE.ShaderMaterial({ uniforms: { map: { value: null }, plane: { value: 0 } }, vertexShader: add.vertexShader, fragmentShader: 'uniform sampler2D map; uniform float plane; varying vec2 u; void main() { vec4 c = texture2D(map, u); vec3 s = mix(c.rgb * 12.92, 1.055 * pow(max(c.rgb, 0.0), vec3(1.0 / 2.4)) - 0.055, step(0.0031308, c.rgb)); gl_FragColor = vec4(plane > 0.5 ? c.aaa : s, 1.0); }' });
const pass = (material, target) => {
  quad.material = material;
  renderer.setRenderTarget(target);
  renderer.render(quad, screen);
};

/** Names of the shops, in order. */
window.shops = Object.keys(SHOPS);
/**
 * One wall's picture, `width` × `height` pixels at twice the size asked for, as colour (over black where it is clear)
 * and cover. Lit by many small lamps, each with its shadow: the tube on the ceiling, daylight from the street, a
 * little from everywhere, so that goods sit in their shelves with soft shadows.
 */
window.shop = async (name, part, metres, width, height) => {
  seed = 7919 * (window.shops.indexOf(name) + 1) + 104729 * part;
  const g = new THREE.Group();
  await SHOPS[name][part](g, metres);
  g.traverse((o) => o.isMesh && ([o.castShadow, o.receiveShadow] = [true, true]));
  const scene = new THREE.Scene();
  scene.add(g);
  const lamp = new THREE.DirectionalLight(0xffffff, 1);
  lamp.castShadow = true;
  lamp.shadow.mapSize.set(1024, 1024);
  lamp.shadow.bias = -0.0008;
  lamp.shadow.normalBias = 0.006;
  Object.assign(lamp.shadow.camera, { left: -2, right: 2, top: 2, bottom: -2, near: 0.1, far: 12 });
  lamp.target.position.set(metres / 2, H / 2, 0);
  scene.add(lamp, lamp.target);
  const cam = new THREE.OrthographicCamera(0, metres, H, 0, 0.1, 10);
  cam.position.z = 5;
  const [w, h] = [width * 2, height * 2];
  const one = new THREE.WebGLRenderTarget(w, h, { type: THREE.HalfFloatType, samples: 4 });
  const sum = new THREE.WebGLRenderTarget(w, h, { type: THREE.FloatType });
  renderer.setRenderTarget(sum);
  renderer.clear();
  renderer.autoClear = true;
  const N = 96;
  for (let k = 0; k < N; k++) {
    // Even over the half sphere before the wall (Fibonacci), brighter toward the lamp above and the door in front.
    const [z, a] = [(k + 0.5) / N, k * 2.39996];
    const r = sqrt(1 - z * z);
    const dir = new THREE.Vector3(r * cos(a), r * sin(a), z);
    const lobe = max(0, dir.dot(new THREE.Vector3(0.1, 0.72, 0.68))) ** 10 * 5.2 + max(0, dir.dot(new THREE.Vector3(-0.35, 0.15, 0.92))) ** 4 * 0.7;
    lamp.position.copy(lamp.target.position).addScaledVector(dir, 6);
    lamp.intensity = (0.42 + 0.25 * dir.y + lobe) * ((2 * PI) / N) * 1.0;
    renderer.setRenderTarget(one);
    renderer.render(scene, cam);
    add.uniforms.map.value = one.texture;
    renderer.autoClear = false;
    pass(add, sum);
    renderer.autoClear = true;
  }
  const cover = 1 / N;
  renderer.setSize(w, h, false);
  show.uniforms.map.value = sum.texture;
  const out = [];
  for (const plane of [0, 1]) {
    show.uniforms.plane.value = plane;
    show.fragmentShader = show.fragmentShader.replace(/c\.aaa( \* [\d.]+)?/, `c.aaa * ${cover.toFixed(8)}`);
    show.needsUpdate = true;
    pass(show, null);
    out.push(renderer.domElement.toDataURL('image/png'));
  }
  one.dispose();
  sum.dispose();
  g.traverse((o) => o.isMesh && o.geometry.dispose());
  return out;
};
