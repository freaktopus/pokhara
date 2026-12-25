import type { Province } from './data';
import { contains, countryBounds, type ProvinceShape } from './geo';
import type { MapView } from './view';

const SVG_NS = 'http://www.w3.org/2000/svg';
const PAD = 40; // km of margin around the country

/** Flat map for the stars to stand over, for when WebGL won't start (R22). */
export function createMap2D(stage: HTMLElement, provinces: readonly Province[], shapes: readonly ProvinceShape[]): MapView {
  const [minX, minZ, maxX, maxZ] = countryBounds(shapes);
  const vb = { x: minX - PAD, y: minZ - PAD, w: maxX - minX + PAD * 2, h: maxZ - minZ + PAD * 2 };
  const svg = document.createElementNS(SVG_NS, 'svg');
  svg.setAttribute('class', 'map2d');
  svg.setAttribute('aria-hidden', 'true');

  const f = (n: number) => n.toFixed(1);
  const fills: SVGPathElement[] = [];
  provinces.forEach((_, i) => {
    const fill = document.createElementNS(SVG_NS, 'path');
    fill.setAttribute('d', shapes[i].rings.map((r) => {
      let d = `M${f(r[0])} ${f(r[1])}`;
      for (let k = 2; k < r.length; k += 2) d += `L${f(r[k])} ${f(r[k + 1])}`;
      return `${d}Z`;
    }).join(''));
    fill.setAttribute('class', 'map2d-province');
    svg.append(fill);
    fills.push(fill);
  });
  stage.prepend(svg);

  let scale = 1, offX = 0, offY = 0;
  return {
    kind: '2d',
    toScreen(x, z, out) {
      out.x = (x - vb.x) * scale + offX;
      out.y = (z - vb.y) * scale + offY;
      return true;
    },
    pick(px, py) {
      const x = (px - offX) / scale + vb.x;
      const z = (py - offY) / scale + vb.y;
      for (let i = 0; i < shapes.length; i++) if (contains(shapes[i], x, z)) return i;
      return -1;
    },
    draw(hover) {
      fills.forEach((fill, i) => fill.classList.toggle('is-hot', hover[i] > 0.5));
      return false;
    },
    flyTo: () => Promise.resolve(),
    home: () => Promise.resolve(),
    frameArea: () => Promise.resolve(),
    loadCity: () => Promise.resolve(),
    distance: () => 1000,
    resize(w, h, inset = { left: 0, right: 0, top: 0, bottom: 0 }) {
      scale = Math.min((w - inset.left - inset.right) / vb.w, (h - inset.top - inset.bottom) / vb.h);
      offX = inset.left + (w - inset.left - inset.right - vb.w * scale) / 2;
      offY = inset.top + (h - inset.top - inset.bottom - vb.h * scale) / 2;
      svg.setAttribute('viewBox', `${vb.x - offX / scale} ${vb.y - offY / scale} ${w / scale} ${h / scale}`);
    },
    stats: () => ({ calls: 0, triangles: 0 }),
  };
}
