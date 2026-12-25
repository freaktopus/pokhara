import { CanvasTexture, CylinderGeometry, DoubleSide, Mesh, MeshBasicMaterial, PerspectiveCamera, PlaneGeometry, Scene, ShaderMaterial, SRGBColorSpace, Vector3, WebGLRenderer } from 'three';

// Nepal's flag: two stacked pennants. Outline in flag units (fly length 1, pole at x = 0), roughly per the
// constitution's construction, simplified: lower pennant tip, the notch, upper pennant tip, top of the hoist.
const OUTLINE: [number, number][] = [[0, 0], [1, 0], [0.36, 0.6], [0.88, 0.6], [0, 1.22]];
const H = 1.22;

/** The flag painted into a canvas: crimson field, blue border, white moon above and sun below. */
function paint(): CanvasTexture {
  const w = 256, h = Math.round(w * H);
  const canvas = document.createElement('canvas');
  canvas.width = w;
  canvas.height = h;
  const ctx = canvas.getContext('2d')!;
  const at = ([x, y]: [number, number]) => [x * w * 0.94 + w * 0.03, h - (y / H) * h * 0.94 - h * 0.03] as const;
  ctx.beginPath();
  OUTLINE.forEach((p, i) => (i ? ctx.lineTo(...at(p)) : ctx.moveTo(...at(p))));
  ctx.closePath();
  ctx.fillStyle = '#dc143c';
  ctx.fill();
  ctx.lineJoin = 'miter';
  ctx.lineWidth = w * 0.06;
  ctx.strokeStyle = '#003893';
  ctx.stroke();
  ctx.fillStyle = '#fff';
  // The moon: a crescent with rays, in the upper pennant.
  const [mx, my] = at([0.26, 0.86]);
  const r = w * 0.085;
  for (let k = 0; k < 8; k++) {
    const a = Math.PI * (0.05 + (0.9 * k) / 7);
    ctx.beginPath();
    ctx.arc(mx + Math.cos(a) * r * 1.15, my + Math.sin(a) * r * 0.55 + r * 0.1, r * 0.22, 0, Math.PI * 2);
    ctx.fill();
  }
  ctx.beginPath();
  ctx.arc(mx, my, r, 0, Math.PI);
  ctx.arc(mx, my - r * 0.35, r * 1.05, Math.PI, 0, true);
  ctx.fill();
  // The sun: a disc with twelve rays, in the lower pennant.
  const [sx, sy] = at([0.26, 0.24]);
  ctx.beginPath();
  for (let k = 0; k < 24; k++) {
    const a = (k / 24) * Math.PI * 2, rr = k % 2 ? w * 0.07 : w * 0.115;
    const px = sx + Math.cos(a) * rr, py = sy + Math.sin(a) * rr;
    if (k) ctx.lineTo(px, py);
    else ctx.moveTo(px, py);
  }
  ctx.closePath();
  ctx.fill();
  const t = new CanvasTexture(canvas);
  t.colorSpace = SRGBColorSpace;
  return t;
}

/**
 * A waving 3D Nepal flag on a pole, drawn in its own small canvas that the page pins to a point on the map (the
 * Lipulekh–Limpiyadhura tip). Animating it there redraws a few thousand pixels, not the whole map.
 */
export function createFlag(container: HTMLElement, still: boolean) {
  const canvas = document.createElement('canvas');
  canvas.className = 'flag';
  canvas.setAttribute('aria-hidden', 'true');
  container.append(canvas);
  const W = 88, Hpx = 112;
  canvas.style.width = `${W}px`;
  canvas.style.height = `${Hpx}px`;
  let renderer: WebGLRenderer;
  try {
    renderer = new WebGLRenderer({ canvas, alpha: true, antialias: true });
  } catch {
    canvas.remove();
    return { place() {}, show() {} }; // no WebGL: the map has its own fallback; the flag is just left out
  }
  renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
  renderer.setSize(W, Hpx, false);
  const scene = new Scene();
  const camera = new PerspectiveCamera(30, W / Hpx, 0.1, 50);
  camera.position.set(1.1, 1.8, 6.6);
  camera.lookAt(0.42, 1.5, 0);
  camera.updateMatrixWorld();
  // Where the pole's foot lands in this canvas, so the page can stand it on the map point.
  const foot = new Vector3(0, 0, 0).project(camera);
  const footX = ((foot.x + 1) / 2) * W, footY = ((1 - foot.y) / 2) * Hpx;

  const pole = new Mesh(new CylinderGeometry(0.025, 0.035, 3, 8).translate(0, 1.5, 0), new MeshBasicMaterial({ color: 0xd8d4cc }));
  const cloth = new PlaneGeometry(1, H, 28, 20).translate(0.5, H / 2, 0);
  const material = new ShaderMaterial({
    uniforms: { uMap: { value: paint() }, uTime: { value: 0 } },
    vertexShader: /* glsl */ `
      uniform float uTime;
      varying vec2 vUv;
      varying float vShade;
      void main() {
        vUv = uv;
        vec3 p = position;
        // Waves run out from the pole and grow toward the free edge.
        float phase = p.x * 5.5 - uTime * 4.2 + p.y * 0.8;
        float amp = 0.11 * p.x;
        p.z += sin(phase) * amp;
        p.y += sin(phase * 0.5) * 0.02 * p.x;
        vShade = 0.78 + 0.22 * cos(phase); // the folds catch the light
        gl_Position = projectionMatrix * modelViewMatrix * vec4(p, 1.0);
      }`,
    fragmentShader: /* glsl */ `
      uniform sampler2D uMap;
      varying vec2 vUv;
      varying float vShade;
      void main() {
        vec4 c = texture2D(uMap, vUv);
        if (c.a < 0.5) discard;
        gl_FragColor = vec4(c.rgb * vShade, 1.0);
        #include <colorspace_fragment>
      }`,
    side: DoubleSide,
  });
  const flag = new Mesh(cloth, material);
  flag.position.set(0.03, 1.65, 0);
  scene.add(pole, flag);

  let visible = false, raf = 0, last = 0;
  const frame = (now: number) => {
    raf = 0;
    if (!visible) return;
    if (now - last > 40) {
      // About 25 frames a second is plenty for cloth, and keeps the cost tiny.
      material.uniforms.uTime.value = now / 1000;
      renderer.render(scene, camera);
      last = now;
    }
    if (!still) raf = requestAnimationFrame(frame);
  };
  return {
    /** Moves the pole's foot to a stage point (CSS px). */
    place(x: number, y: number) {
      canvas.style.transform = `translate(${(x - footX).toFixed(1)}px, ${(y - footY).toFixed(1)}px)`;
    },
    show(on: boolean) {
      if (on === visible) return;
      visible = on;
      canvas.classList.toggle('is-off', !on);
      if (on && !raf) {
        last = 0;
        raf = requestAnimationFrame(frame);
      }
    },
  };
}
