// Looking round with the mouse or a finger. A click in the game holds the pointer (Esc gives it back, and pauses);
// where the browser won't hold it, and by touch, dragging looks round.

const MOUSE = 0.0024, TOUCH = 0.0055; // radians a pixel
const LEAP = 300; // pixels at once: a browser's glitch as it takes the pointer, not a hand

export interface Gaze {
  /** Once a frame: `busy` while something over the game needs the pointer. */
  frame(busy: boolean): void;
  stop(): void;
}

/** `turn` hears how far, radians: to the left, and up to see from higher. `pause` when the player's Esc freed the pointer. */
export function createGaze(game: HTMLElement, turn: (left: number, up: number) => void, pause: () => void): Gaze {
  const off = new AbortController();
  const { signal } = off;
  let finger = -1, x = 0, y = 0;
  let wanted = false, busy = false, paused = -Infinity;
  const held = () => document.pointerLockElement === game;
  const hold = () => {
    // Some browsers answer with a promise, some with nothing; refused, dragging still works.
    try {
      void (game.requestPointerLock?.() as Promise<void> | undefined)?.catch?.(() => {});
    } catch {
      // no pointer to hold
    }
  };
  const look = (dx: number, dy: number, k: number) => {
    if ((dx || dy) && Math.abs(dx) < LEAP && Math.abs(dy) < LEAP) turn(-dx * k, dy * k);
  };
  game.addEventListener('pointerdown', (e) => {
    if (busy || finger !== -1) return;
    [finger, x, y] = [e.pointerId, e.clientX, e.clientY];
    if (e.pointerType === 'mouse' && !held()) {
      wanted = true;
      hold();
    }
  }, { signal });
  window.addEventListener('pointermove', (e) => {
    if (busy) return;
    if (held()) look(e.movementX, e.movementY, MOUSE);
    else if (e.pointerId === finger) {
      look(e.clientX - x, e.clientY - y, e.pointerType === 'mouse' ? MOUSE * 1.6 : TOUCH);
      [x, y] = [e.clientX, e.clientY];
    }
  }, { signal });
  for (const up of ['pointerup', 'pointercancel'] as const) window.addEventListener(up, (e) => e.pointerId === finger && (finger = -1), { signal });
  document.addEventListener('pointerlockchange', () => {
    if (held() || !wanted || busy) return;
    wanted = false;
    paused = performance.now();
    pause();
  }, { signal });
  // A browser that also sends the game that Esc would close the menu it just opened.
  window.addEventListener('keydown', (e) => e.code === 'Escape' && performance.now() - paused < 200 && e.stopImmediatePropagation(), { signal, capture: true });
  return {
    frame(now) {
      const free = now || document.activeElement !== game;
      if (free === busy) return;
      busy = free;
      finger = -1;
      if (busy && held()) document.exitPointerLock();
      else if (!busy && wanted) hold();
    },
    stop() {
      wanted = false;
      off.abort();
      if (held()) document.exitPointerLock();
    },
  };
}
