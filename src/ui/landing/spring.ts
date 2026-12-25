/** A slightly bouncy spring: first reaches its target in about 170 ms and settles by about 400 ms (spec R12). */
export interface Spring {
  x: number;
  v: number;
  target: number;
}

const STIFFNESS = 280;
const DAMPING = 20; // damping ratio ≈ 0.6, so about 10% overshoot: the "pop" of a miniature rising

/**
 * Advances the spring by dt seconds. Changing `target` mid-flight is safe: motion continues from where it is,
 * so an interrupted grow shrinks back without jumping. Returns true while still moving.
 */
export function stepSpring(s: Spring, dt: number, instant = false): boolean {
  if (instant) {
    s.x = s.target;
    s.v = 0;
    return false;
  }
  // Fixed 4 ms substeps keep it stable on slow machines with long frames.
  for (let t = dt; t > 0; t -= 0.004) {
    const h = Math.min(t, 0.004);
    s.v += (STIFFNESS * (s.target - s.x) - DAMPING * s.v) * h;
    s.x += s.v * h;
  }
  if (Math.abs(s.target - s.x) < 1e-3 && Math.abs(s.v) < 1e-2) {
    s.x = s.target;
    s.v = 0;
    return false;
  }
  return true;
}
