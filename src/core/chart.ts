// How the city is drawn as a chart: paper, relief lit from the north-west, contours, the lake with its shorelines, roads
// by rank, and the small signs of places. The radar and the full map (map.ts) share all of it. Colours come from
// daylight on paper, and nothing is told apart by colour alone (docs/design/in-the-ride.md).

/** What the chart draws, in the ground's metres: rings and lines as [x, z, x, z, …]. */
export interface MapData {
  buildings: Float32Array[];
  roads: { kind: number; line: Float32Array }[];
  water: Float32Array[];
  /** The height grid, for relief and contours; without it the paper is flat. */
  ground?: { metres: Float32Array; columns: number; rows: number; size: [number, number] };
}

export const PAPER = '#f1e9d8';
export const INK = '#2b2230';
export const QUIET = '#6d5a5f'; // 5.3:1 on the paper
export const WATER = '#8cc3cb';
export const WATER_INK = '#154e5b'; // 4.7:1 on the water
export const ROUTE = '#b3264e'; // 5.3:1 on the paper, and thick, and edged in white
export const YOU = '#e2552f';
export const FRIEND = '#286b39'; // 5.3:1 on the paper
const HOUSE = '#cdbba5';
const CONTOUR = 'rgba(139, 94, 60, 0.38)';
const SHORE = '#3b8291';
/** Per rank: fill, edge, width in metres, least width in px. */
const ROAD: Record<number, [string, string, number, number]> = { 1: ['#ffcf73', '#8a5a1e', 11, 3.4], 2: ['#ffffff', '#8f7a68', 8, 2.2], 3: ['#ffffff', '#b9a792', 5, 0.9] };

export const NAME = "'Yatra One', 'Noto Sans Devanagari', 'Nirmala UI', 'Kohinoor Devanagari', system-ui, sans-serif";

/** The bounding box of points [x, z, …]. */
function box(p: Float32Array): [number, number, number, number] {
  let [x0, z0, x1, z1] = [Infinity, Infinity, -Infinity, -Infinity];
  for (let k = 0; k < p.length; k += 2) {
    x0 = Math.min(x0, p[k]);
    x1 = Math.max(x1, p[k]);
    z0 = Math.min(z0, p[k + 1]);
    z1 = Math.max(z1, p[k + 1]);
  }
  return [x0, z0, x1, z1];
}

export interface Boxes {
  buildings: number[];
  roads: number[];
  water: number[];
  lines: Float32Array[];
}

export function boxesOf(d: MapData): Boxes {
  const lines = d.roads.map((r) => r.line);
  return { buildings: d.buildings.flatMap(box), roads: lines.flatMap(box), water: d.water.flatMap(box), lines };
}

type Ground = NonNullable<MapData['ground']>;

/** The colour of the paper at `h` metres under light `lit` (-1 in full shade … 1 facing the sun; 0 flat): warm where
 *  the light falls, cool where it doesn't, and flat land left clean for the names. */
export function tint(h: number, lit: number): [number, number, number] {
  const t = Math.min(1, Math.max(0, (h - 780) / 520)); // from the valley floor to the ridges
  const base = [241 - 34 * t, 233 - 14 * t, 216 - 46 * t]; // paper into the green of the hills
  const [to, k] = lit > 0 ? [[255, 243, 205], Math.min(1, lit) * 0.6] : [[92, 84, 124], Math.min(1, -lit) * 0.62];
  return base.map((c, i) => Math.round(c + (to[i] - c) * k)) as [number, number, number];
}

/** The relief as a picture, one pixel to a grid square, to be stretched over the ground. */
function reliefOf({ metres, columns, rows, size }: Ground): HTMLCanvasElement {
  const canvas = document.createElement('canvas');
  canvas.width = columns;
  canvas.height = rows;
  // Kept off the graphics card: stretched from there beside the 3D city, it took Chrome's GPU process down (Intel Iris Xe).
  const ctx = canvas.getContext('2d', { willReadFrequently: true })!;
  const image = ctx.createImageData(columns, rows);
  const dx = size[0] / (columns - 1), dz = size[1] / (rows - 1);
  for (let r = 0; r < rows; r++) {
    for (let c = 0; c < columns; c++) {
      const h = (y: number, x: number) => metres[Math.min(rows - 1, Math.max(0, y)) * columns + Math.min(columns - 1, Math.max(0, x))];
      const gx = (h(r, c + 1) - h(r, c - 1)) / (2 * dx), gz = (h(r + 1, c) - h(r - 1, c)) / (2 * dz);
      // The sun low in the north-west, as relief is drawn: from there the hills stand up, not down.
      const lit = (gx + gz) * 0.7071 * 2.3;
      const flat = Math.min(1, Math.hypot(gx, gz) / 0.05); // the grid's own ripple on the valley floor stays paper
      const k = (r * columns + c) * 4;
      [image.data[k], image.data[k + 1], image.data[k + 2]] = tint(h(r, c), lit * flat);
      image.data[k + 3] = 255;
    }
  }
  ctx.putImageData(image, 0, 0);
  return canvas;
}

/** The lines of equal height every `step` metres, as segments [x, z, x, z] (marching squares). */
export function contours({ metres, columns, rows, size }: Ground, step: number): number[] {
  const out: number[] = [];
  const dx = size[0] / (columns - 1), dz = size[1] / (rows - 1);
  for (let r = 0; r + 1 < rows; r++) {
    for (let c = 0; c + 1 < columns; c++) {
      const k = r * columns + c;
      const h = [metres[k], metres[k + 1], metres[k + columns + 1], metres[k + columns]]; // round the square
      const lo = Math.min(...h), hi = Math.max(...h);
      for (let at = Math.ceil(lo / step) * step; at < hi; at += step) {
        const cross: number[] = [];
        for (let e = 0; e < 4; e++) {
          const a = h[e], b = h[(e + 1) % 4];
          if (a < at === b < at) continue;
          const t = (at - a) / (b - a);
          const [x, z] = [[c + t, r], [c + 1, r + t], [c + 1 - t, r + 1], [c, r + 1 - t]][e];
          cross.push(x * dx, z * dz);
        }
        for (let e = 0; e + 3 < cross.length; e += 4) out.push(cross[e], cross[e + 1], cross[e + 2], cross[e + 3]);
      }
    }
  }
  return out;
}

export interface Chart {
  boxes: Boxes;
  /** Draws every layer touching the area [x0, z0]–[x1, z1] onto `ctx`, already scaled to `metre` pixels a metre;
   *  `u` is the screen's pixel ratio. */
  paint(ctx: CanvasRenderingContext2D, area: readonly [number, number, number, number], metre: number, u: number): void;
}

export function createChart(d: MapData): Chart {
  const boxes = boxesOf(d);
  let relief: HTMLCanvasElement | null = null;
  let height: Path2D | null = null;
  return {
    boxes,
    paint(ctx, area, metre, u) {
      const hits = (b: number[], k: number) => b[k * 4] <= area[2] && b[k * 4 + 2] >= area[0] && b[k * 4 + 1] <= area[3] && b[k * 4 + 3] >= area[1];
      // One path per feature: a single path of every house takes Chrome seconds to fill, one by one takes ~30 ms.
      const trace = (p: Float32Array, close: boolean) => {
        ctx.beginPath();
        ctx.moveTo(p[0], p[1]);
        for (let k = 2; k < p.length; k += 2) ctx.lineTo(p[k], p[k + 1]);
        if (close) ctx.closePath();
      };
      ctx.fillStyle = PAPER;
      ctx.fillRect(area[0], area[1], area[2] - area[0], area[3] - area[1]);
      ctx.lineCap = ctx.lineJoin = 'round';
      if (d.ground) {
        const [w, h] = d.ground.size;
        relief ??= reliefOf(d.ground);
        ctx.imageSmoothingQuality = 'high';
        ctx.drawImage(relief, 0, 0, w, h);
        if (!height) {
          height = new Path2D();
          const lines = contours(d.ground, 100);
          for (let k = 0; k < lines.length; k += 4) {
            height.moveTo(lines[k], lines[k + 1]);
            height.lineTo(lines[k + 2], lines[k + 3]);
          }
        }
        ctx.strokeStyle = CONTOUR;
        ctx.lineWidth = u / metre;
        ctx.stroke(height);
      }
      // The lake: paler lines inside its shore, as an engraver ruled them.
      d.water.forEach((w, k) => {
        if (!hits(boxes.water, k)) return;
        trace(w, true);
        ctx.fillStyle = WATER;
        ctx.fill();
        ctx.save();
        ctx.clip();
        for (const [px, alpha] of [[15, 0.2], [9, 0.3], [4, 0.45]] as const) {
          ctx.strokeStyle = `rgba(255, 255, 255, ${alpha})`;
          ctx.lineWidth = (px * 2 * u) / metre;
          ctx.stroke();
          ctx.strokeStyle = WATER;
          ctx.lineWidth = ((px - 1.3) * 2 * u) / metre;
          ctx.stroke();
        }
        ctx.restore();
        ctx.strokeStyle = SHORE;
        ctx.lineWidth = (1.4 * u) / metre;
        ctx.stroke();
      });
      ctx.fillStyle = HOUSE;
      d.buildings.forEach((b, k) => hits(boxes.buildings, k) && (trace(b, true), ctx.fill()));
      // Every edge of a rank before its fills, so crossings open into each other.
      for (const kind of [3, 2, 1]) {
        const [fill, edge, width, least] = ROAD[kind];
        const wide = Math.max(width, (least * u) / metre);
        for (const casing of [true, false]) {
          if (casing && kind === 3 && metre < 0.25 * u) continue; // lanes far off are one pale line
          ctx.strokeStyle = casing ? edge : fill;
          ctx.lineWidth = casing ? wide + (1.6 * u) / metre : wide;
          d.roads.forEach((r, k) => (ROAD[r.kind] ? r.kind : 3) === kind && hits(boxes.roads, k) && (trace(r.line, false), ctx.stroke()));
        }
      }
    },
  };
}

// ---- The signs ---------------------------------------------------------------------------------------------------

/** What a place is. Each has its own shape, drawn on a 24-unit square from the thing itself. */
export type Sign = 'temple' | 'stupa' | 'view' | 'airport' | 'boat' | 'wing' | 'game' | 'stamp' | 'hidden' | 'area';

const SHAPES: Record<Exclude<Sign, 'hidden' | 'area'>, string> = {
  // Two roofs and a finial, as over Tal Barahi.
  temple: 'M12 1.500V4M12 4L18 9.500H6ZM8.500 9.500V12.500M15.500 9.500V12.500M12 12.500L21.500 18H2.500ZM6.500 18V22M17.500 18V22M10 22V18.500H14V22',
  // The dome, its square eyes and the spire.
  stupa: 'M12 1.500L13.600 8H10.400ZM9.500 8H14.500V11H9.500ZM3.500 19C3.500 8.500 20.500 8.500 20.500 19ZM2 19H22V22H2Z',
  view: 'M1.500 20L8.500 7.500L12 13.500L14.500 10L22.500 20ZM6 12L8.500 13.500L10.800 11.500',
  airport: 'M12 1.500C13.200 1.500 13.500 3.500 13.500 5V9L22 14.500V17L13.500 14.500V19L16.500 21.200V22.800L12 21.500L7.500 22.800V21.200L10.500 19V14.500L2 17V14.500L10.500 9V5C10.500 3.500 10.800 1.500 12 1.500Z',
  // A doonga: long, turned up at both ends, with its one paddle.
  boat: 'M1.500 12C6 15.500 18 15.500 22.500 12C20.500 18.500 17.500 20 12 20S3.500 18.500 1.500 12ZM15.500 3L9 17',
  wing: 'M1.500 9.500C4 3 20 3 22.500 9.500C18 7.500 6 7.500 1.500 9.500ZM3 9.500L11.500 18M21 9.500L12.500 18M8.500 8L11.800 18M15.500 8L12.200 18M12 18V22',
  // The board of bagh-chal.
  game: 'M3 3H21V21H3ZM12 3V21M3 12H21M3 3L21 21M21 3L3 21',
  stamp: 'M4 4H20V20H4ZM8 12.500L11 15.500L16.500 8.500',
};
const paths = new Map<Sign, Path2D>();

/** A sign `size` px across, centred on `x`, `y`: dark lines on a small paper plate. A place still to be found is a dashed ring. */
export function drawSign(ctx: CanvasRenderingContext2D, sign: Sign, x: number, y: number, size: number, lit = false): void {
  if (sign === 'area') return;
  ctx.save();
  ctx.translate(x, y);
  if (sign === 'hidden') {
    ctx.beginPath();
    ctx.arc(0, 0, size * 0.3, 0, Math.PI * 2);
    ctx.fillStyle = lit ? INK : 'rgba(250, 245, 234, 0.85)';
    ctx.fill();
    ctx.setLineDash([size * 0.16, size * 0.12]);
    ctx.strokeStyle = INK;
    ctx.lineWidth = size * 0.07;
    ctx.stroke();
    ctx.restore();
    return;
  }
  // The plate, cut at the pen's angle.
  const h = size * 0.68;
  ctx.beginPath();
  ctx.moveTo(-h, -h);
  ctx.lineTo(h, -h);
  ctx.lineTo(h, h * 0.45);
  ctx.lineTo(h * 0.67, h);
  ctx.lineTo(-h, h);
  ctx.closePath();
  ctx.fillStyle = lit ? INK : '#fffaf0';
  ctx.strokeStyle = INK;
  ctx.lineWidth = size * 0.07;
  ctx.fill();
  ctx.stroke();
  let path = paths.get(sign);
  if (!path) paths.set(sign, (path = new Path2D(SHAPES[sign])));
  const k = size / 24;
  ctx.scale(k, k);
  ctx.translate(-12, -12);
  ctx.lineJoin = ctx.lineCap = 'round';
  ctx.strokeStyle = lit ? '#fffaf0' : sign === 'stamp' ? ROUTE : INK;
  ctx.lineWidth = 1.9;
  if (sign === 'airport' || sign === 'boat') {
    ctx.fillStyle = ctx.strokeStyle;
    ctx.fill(path);
  }
  ctx.stroke(path);
  ctx.restore();
}

/** Text with a paper halo, legible over streets. */
export function halo(ctx: CanvasRenderingContext2D, text: string, x: number, y: number, width: number, colour = INK): void {
  ctx.strokeStyle = 'rgba(248, 242, 228, 0.92)';
  ctx.lineWidth = width;
  ctx.lineJoin = 'round';
  ctx.strokeText(text, x, y);
  ctx.fillStyle = colour;
  ctx.fillText(text, x, y);
}
