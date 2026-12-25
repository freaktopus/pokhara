import { HIGH, LOW, WIDE, type Flight, type Kite } from './rules';

/** Moves `from` towards `to` at `rate` a second, however long the frame (stage.ts has it too, with three.js). */
const ease = (from: number, to: number, rate: number, dt: number) => to + (from - to) * Math.exp(-rate * dt);

// The kites over the real city: a canvas on the engine's picture, drawn through the same lens (camera.rs `VIEW`), so
// paper and lines hang in the sky the player stands under.

const LENS = Math.tan((55 / 2) * (Math.PI / 180));
const FAR = 50; // metres to the sheet of sky the kites fly in; rules.ts measures on it
const [BACK, ASIDE, UP] = [4.2, 0.756, 2.43]; // the eye from the player's feet: their hands then lie on rules.ts HANDS
const TILT = (11 * Math.PI) / 180;
const [SIZE, MINE] = [5.4, 6.8]; // across the kites, metres on that sheet
const BENDS = 14; // straight pieces in a line

type Paper = readonly [ground: string, figure: string, shape: 'moon' | 'halves' | 'band' | 'eyes'];
const PAPERS: readonly Paper[] = [
  ['#d8362f', '#f6ead2', 'moon'], // the player's: red and white, easy to find
  ['#f3b524', '#1f6b4f', 'halves'],
  ['#2f63b8', '#f4e9d4', 'band'],
  ['#efe4cd', '#b52a5c', 'eyes'],
  ['#2c8f6b', '#f3c343', 'moon'],
  ['#7b3f98', '#f2a03d', 'halves'],
];
const S = 256;

/** A kite of lokta paper on two bamboo sticks, seen against the light. */
function paper([ground, figure, shape]: Paper, light: number): HTMLCanvasElement {
  const c = document.createElement('canvas');
  c.width = c.height = S;
  const g = c.getContext('2d')!;
  const m = S / 2, top = 14, wing = 112, low = 214;
  const sail = () => {
    g.beginPath();
    g.moveTo(m, top);
    g.quadraticCurveTo(m + 46, 50, S - 10, wing); // the bow pulls the upper edges in
    g.lineTo(m, low);
    g.lineTo(10, wing);
    g.quadraticCurveTo(m - 46, 50, m, top);
    g.closePath();
  };
  // The little tail fin.
  g.fillStyle = figure;
  g.beginPath();
  g.moveTo(m, low - 14);
  g.lineTo(m + 27, S - 8);
  g.lineTo(m - 27, S - 8);
  g.fill();
  g.save();
  sail();
  g.clip();
  g.fillStyle = ground;
  g.fillRect(0, 0, S, S);
  g.fillStyle = figure;
  if (shape === 'halves') g.fillRect(m, 0, m, S);
  else if (shape === 'band') {
    g.beginPath();
    g.moveTo(0, wing + 26), g.lineTo(m, wing - 34), g.lineTo(S, wing + 26), g.lineTo(S, wing + 74), g.lineTo(m, wing + 14), g.lineTo(0, wing + 74);
    g.fill();
  } else {
    g.beginPath();
    if (shape === 'moon') g.arc(m, wing, 40, 0, 7);
    else for (const x of [-52, 52]) g.moveTo(m + x + 20, wing), g.arc(m + x, wing, 20, 0, 7);
    g.fill();
  }
  // Long fibres in the paper, and light through it, strongest low where nothing lies behind.
  g.globalAlpha = 0.1;
  for (let i = 0; i < 150; i++) {
    const a = i * 2.399, r = 13 * Math.sqrt(i), x = m + r * Math.cos(a), y = m - 10 + r * Math.sin(a), b = i * 1.7;
    g.strokeStyle = i % 3 ? '#fff8e6' : '#3a2412';
    g.beginPath();
    g.moveTo(x, y);
    g.quadraticCurveTo(x + 9 * Math.cos(b), y + 9 * Math.sin(b), x + 20 * Math.cos(b + 0.5), y + 20 * Math.sin(b + 0.5));
    g.stroke();
  }
  g.globalAlpha = 1;
  const glow = g.createLinearGradient(20, 20, S - 40, S - 30);
  glow.addColorStop(0, 'rgba(255, 244, 214, 0.34)');
  glow.addColorStop(0.55, 'rgba(255, 244, 214, 0)');
  glow.addColorStop(1, 'rgba(40, 16, 20, 0.3)');
  g.fillStyle = glow;
  g.fillRect(0, 0, S, S);
  g.restore();
  // The sticks show through as shadows, the hem is folded over its thread.
  g.lineCap = 'round';
  g.strokeStyle = 'rgba(58, 34, 16, 0.62)';
  g.lineWidth = 4;
  g.beginPath();
  g.moveTo(m, top), g.lineTo(m, S - 12);
  g.moveTo(11, wing), g.quadraticCurveTo(m, 6, S - 11, wing);
  g.stroke();
  g.strokeStyle = 'rgba(40, 22, 14, 0.35)';
  g.lineWidth = 2;
  sail();
  g.stroke();
  g.globalCompositeOperation = 'source-atop';
  g.fillStyle = `rgba(14, 18, 40, ${(1 - light).toFixed(2)})`;
  g.fillRect(0, 0, S, S);
  return c;
}

/** Line colours from whole (ivory) to about to part (coral). */
const WORN = Array.from({ length: 9 }, (_, i) => `rgb(${247 - i}, ${240 - i * 14}, ${226 - i * 15})`);

interface Falling {
  img: HTMLCanvasElement;
  size: number;
  x: number;
  y: number;
  vx: number;
  age: number;
  turn: number;
}

/** Another player's kite. */
export interface Friend extends Kite {
  id: number;
  name: string;
  /** When it was last heard of, seconds. */
  seen: number;
  lean: number;
}

export interface Sky {
  readonly canvas: HTMLCanvasElement;
  /** The place on the sheet of sky under a point of the screen. */
  at(px: number, py: number, out: { x: number; y: number }): void;
  /** Where a point of the sheet shows; the result is reused. */
  place(x: number, y: number): readonly [number, number];
  /** A line parted: whose kite now falls, by its place in the flight or a friend's. */
  part(who: number | Friend, k: Kite): void;
  /** `mix`: how far between the last tick and this one. `worn`: how worn the friends have made the player's line. */
  draw(f: Flight, before: Float64Array, mix: number, dt: number, now: number, friends: readonly Friend[], worn: number): void;
  /** The engine's camera for this frame. */
  readonly view: Float32Array;
  dispose(): void;
}

export function createSky(host: HTMLElement, at: readonly [number, number, number], facing: number, night: number, calm: boolean): Sky {
  const canvas = document.createElement('canvas');
  canvas.className = 'pg-canvas';
  canvas.setAttribute('aria-hidden', 'true');
  host.prepend(canvas);
  const g = canvas.getContext('2d')!;
  let w = 1, h = 1, focal = 1, pan = 0, pans = 0.2;
  const resize = () => {
    const r = Math.min(devicePixelRatio || 1, 2);
    [w, h] = [host.clientWidth || 1, host.clientHeight || 1];
    canvas.width = w * r;
    canvas.height = h * r;
    g.setTransform(r, 0, 0, r, 0, 0);
    focal = h / 2 / LENS;
    pans = Math.max(0.2, Math.min(0.95, 1.15 - (w / h) * 0.55)); // a narrow window turns with the kite
  };
  const watch = new ResizeObserver(resize);
  watch.observe(host);
  resize();
  const papers = PAPERS.map((p) => paper(p, 1 - night * 0.55));
  const wears = [0, 1, 2, 3, 4]; // the paper each kite is made of, the player's first
  const lean = new Float64Array(5); // each kite's turn, eased
  const falls: Falling[] = [];
  const view = new Float32Array(6);
  const [fx, fz] = [Math.sin(facing), -Math.cos(facing)];
  view[0] = at[0] - fx * BACK - fz * ASIDE;
  view[1] = at[1] + UP;
  view[2] = at[2] - fz * BACK + fx * ASIDE;
  const [ct, st] = [Math.cos(TILT), Math.sin(TILT)];
  let cp = 1, sp = 0;
  const spot: [number, number] = [0, 0];
  const place = (x: number, y: number) => {
    const ax = x * cp - FAR * sp, az = x * sp + FAR * cp;
    const depth = y * st + az * ct;
    spot[0] = w / 2 + (focal * ax) / depth;
    spot[1] = h / 2 - (focal * (y * ct - az * st)) / depth;
    return spot;
  };

  /** A line from a hand to its kite, faint where it starts among the houses. */
  function thread(k: Kite, x: number, y: number, now: number, wide: number, wear = k.wear, rubs = k.rubs): void {
    const [x0, y0] = place(k.hx, k.hy), [x1, y1] = place(x, y);
    const sag = Math.hypot(x1 - x0, y1 - y0) * 0.035, shake = rubs && !calm ? 1 + wear * 2.5 : 0;
    g.strokeStyle = WORN[Math.min(8, Math.round(wear * 8))];
    for (let part = 0; part < 3; part++) {
      const [from, to] = part === 0 ? [0, 2] : part === 1 ? [2, 5] : [5, BENDS];
      g.globalAlpha = [0.12, 0.45, 0.92][part];
      g.lineWidth = wide * (part === 2 ? 1 : 0.8);
      g.beginPath();
      for (let i = from; i <= to; i++) {
        const t = i / BENDS, bow = 4 * t * (1 - t);
        const px = x0 + (x1 - x0) * t + bow * shake * Math.sin(now * 90 + i * 2.1), py = y0 + (y1 - y0) * t + bow * sag;
        if (i === from) g.moveTo(px, py);
        else g.lineTo(px, py);
      }
      g.stroke();
    }
    g.globalAlpha = 1;
  }
  /** Where the player's line rubs on another: a glint, longer as that one wears. */
  function glint(me: Kite, k: Kite, now: number, wide: number): void {
    if (!k.rubs) return;
    const dx = me.x - me.hx, dy = me.y - me.hy, ex = k.x - k.hx, ey = k.y - k.hy, q = dx * ey - dy * ex;
    if (!q) return;
    const t = ((k.hx - me.hx) * ey - (k.hy - me.hy) * ex) / q;
    const [px, py] = place(me.hx + dx * t, me.hy + dy * t), r = (h / 90) * (0.8 + k.wear * 2);
    g.strokeStyle = '#fff6dc';
    g.lineWidth = wide;
    g.beginPath();
    for (let i = 0; i < 6; i++) {
      const a = i * 1.047 + (calm ? 0 : now * 7), l = r * (i % 2 ? 0.6 : 1);
      g.moveTo(px + 0.3 * l * Math.cos(a), py + 0.3 * l * Math.sin(a));
      g.lineTo(px + l * Math.cos(a), py + l * Math.sin(a));
    }
    g.stroke();
  }
  /** Another player's kite wears the same paper to everyone. */
  const theirs = (k: Friend) => papers[1 + (k.id % (papers.length - 1))];
  function sheet(img: HTMLCanvasElement, x: number, y: number, size: number, turn: number, flat: number): void {
    const [px, py] = place(x, y), s = (size * focal) / FAR;
    g.save();
    g.translate(px, py);
    g.rotate(turn);
    g.scale(1, flat);
    g.drawImage(img, -s / 2, -s * 0.44, s, s);
    g.restore();
  }

  return {
    canvas,
    view,
    place,
    at(px, py, out) {
      const x = (px - w / 2) / focal, y = -(py - h / 2) / focal;
      const up = y * ct + st, ahead = ct - y * st; // out of the tilt, then out of the pan
      const ax = x * cp + ahead * sp, az = ahead * cp - x * sp;
      const k = FAR / Math.max(az, 0.05);
      out.x = Math.max(-WIDE, Math.min(WIDE, ax * k));
      out.y = Math.max(LOW, Math.min(HIGH, up * k));
    },
    part(who, k) {
      if (typeof who === 'object') return void falls.push({ img: theirs(who), size: MINE, x: k.x, y: k.y, vx: k.vx * 0.3, age: 0, turn: who.lean });
      const slot = who + 1;
      falls.push({ img: papers[wears[slot]], size: slot ? SIZE : MINE, x: k.x, y: k.y, vx: k.vx * 0.3, age: 0, turn: lean[slot] });
      // The neighbours bring another kite; the player has a stack of the same.
      if (slot) wears[slot] = 1 + (wears[slot] % (papers.length - 1));
    },
    draw(f, before, mix, dt, now, friends, worn) {
      const mx = before[0] + (f.me.x - before[0]) * mix;
      if (f.me.out === 0) pan = ease(pan, Math.atan((mx * pans) / FAR), 3, dt);
      [cp, sp] = [Math.cos(pan), Math.sin(pan)];
      const way = facing + pan;
      view[3] = view[0] + Math.sin(way) * ct * 100;
      view[4] = view[1] + st * 100;
      view[5] = view[2] - Math.cos(way) * ct * 100;
      g.clearRect(0, 0, w, h);
      g.lineCap = g.lineJoin = 'round';
      const wide = Math.max(1.1, h / 560);
      for (let i = falls.length - 1; i >= 0; i--) {
        const k = falls[i];
        k.age += dt;
        k.vx = ease(k.vx, f.wind * 3 + 2.5, 1, dt);
        k.x += (k.vx + 5 * Math.cos(k.age * 2.3)) * dt;
        k.y -= (3.2 + 1.6 * Math.sin(k.age * 4.6)) * dt;
        if (k.y < -2 || k.age > 11) {
          falls.splice(i, 1);
          continue;
        }
        g.globalAlpha = Math.min(1, (k.y + 2) / 5);
        sheet(k.img, k.x, k.y, k.size * (1 - k.age * 0.03), k.turn + 0.9 * Math.sin(k.age * 2.3), 0.55 + 0.4 * Math.cos(k.age * 3.1));
        g.globalAlpha = 1;
      }
      for (const k of friends) thread(k, k.x, k.y, now, wide * 1.5);
      for (const k of friends) {
        k.lean = ease(k.lean, Math.max(-1.25, Math.min(1.25, k.vx * 0.055)), 9, dt);
        sheet(theirs(k), k.x, k.y, MINE, k.lean + (calm ? 0 : 0.035 * Math.sin(now * 13 + k.id)), 1);
        const [px, py] = place(k.x, k.y), above = py - (MINE * focal) / FAR / 2 - 6;
        g.font = `600 ${Math.max(14, h / 42)}px system-ui, sans-serif`;
        g.textAlign = 'center';
        g.lineWidth = 3;
        g.strokeStyle = 'rgba(20, 17, 23, 0.7)';
        g.strokeText(k.name, px, above);
        g.fillStyle = '#f4ebe4';
        g.fillText(k.name, px, above);
      }
      for (let pass = 0; pass < 2; pass++)
        for (let slot = 4; slot >= 0; slot--) {
          const k = slot ? f.them[slot - 1] : f.me;
          if (k.out > 0) continue;
          const x = before[slot * 2] + (k.x - before[slot * 2]) * mix, y = before[slot * 2 + 1] + (k.y - before[slot * 2 + 1]) * mix;
          if (pass === 0) slot ? thread(k, x, y, now, wide) : thread(k, x, y, now, wide * 1.5, Math.max(k.wear, worn), friends.some((q) => q.rubs));
          else {
            lean[slot] = ease(lean[slot], Math.max(-1.25, Math.min(1.25, k.vx * 0.055)), 9, dt);
            const flutter = calm ? 0 : 0.035 * Math.sin(now * 13 + slot * 2);
            sheet(papers[wears[slot]], x, y, slot ? SIZE : MINE, lean[slot] + flutter, 1 - Math.min(0.28, Math.abs(k.vy) * 0.012) + flutter);
          }
        }
      for (const k of f.them) glint(f.me, k, now, wide);
      for (const k of friends) glint(f.me, k, now, wide);
    },
    dispose() {
      watch.disconnect();
      canvas.remove();
    },
  };
}
